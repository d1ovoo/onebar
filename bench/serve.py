"""Shows a folder in the browser, only on this computer:   python bench/serve.py FOLDER [PORT]"""
import functools, http.server, os, re, sys


class Handler(http.server.SimpleHTTPRequestHandler):
    """Python's own server cannot send parts of a file, and without them a player cannot jump."""

    def do_GET(self):
        part = re.match(r"bytes=(\d+)-(\d*)$", self.headers.get("Range", "")); path = self.translate_path(self.path)
        if not part or not os.path.isfile(path):
            return super().do_GET()
        size = os.path.getsize(path); first = int(part[1]); last = min(int(part[2] or size - 1), size - 1)
        if first > last:
            return self.send_error(416)
        self.send_response(206); self.send_header("Content-Type", self.guess_type(path)); self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Range", f"bytes {first}-{last}/{size}"); self.send_header("Content-Length", str(last - first + 1)); self.end_headers()
        with open(path, "rb") as f:
            f.seek(first)
            try:
                self.wfile.write(f.read(last - first + 1))
            except ConnectionError:
                pass  # the player has jumped somewhere else

    def log_message(self, *args):
        pass


port = int(sys.argv[2]) if len(sys.argv) > 2 else 8770
print(f"http://127.0.0.1:{port}", flush=True)
http.server.ThreadingHTTPServer(("127.0.0.1", port), functools.partial(Handler, directory=sys.argv[1])).serve_forever()
