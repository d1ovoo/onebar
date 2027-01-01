"""Turns a pack made by `onebar pack` into one .zim file for Kiwix (phones, computers, Raspberry Pi hotspots).

    pip install libzim==3.13.1
    python3 export/zim.py packs/maths-year-7 maths-year-7.zim --title "Maths Year 7" \\
        --creator "Oak National Academy" --licence "Open Government Licence v3.0"
"""
import argparse
import datetime
import html
import pathlib
import re
import struct
import tempfile
import zlib

from libzim.writer import Compression, Creator, FileProvider, Hint, Item, StringProvider

TYPES = {".html": "text/html", ".css": "text/css", ".js": "text/javascript", ".mp4": "video/mp4",
         ".webp": "image/webp", ".jpg": "image/jpeg"}


def icon(size=48):
    """A white play sign on blue, as PNG."""
    rows = b""
    for y in range(size):
        half = (size * 0.3 - abs(y - size / 2)) * 1.5
        rows += b"\0" + b"".join(
            b"\xff\xff\xff" if 0 < x - size * 0.3 < half else b"\x14\x28\x6e" for x in range(size))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


class Entry(Item):
    def __init__(self, root, file):
        super().__init__()
        self.file, self.path = file, file.relative_to(root).as_posix()
        self.page = file.suffix == ".html"

    def get_path(self):
        return self.path

    def get_title(self):
        if not self.page:
            return ""
        return html.unescape(re.search("<title>(.*?)</title>", self.file.read_text("utf-8")).group(1))

    def get_mimetype(self):
        return TYPES[self.file.suffix]

    def get_contentprovider(self):
        return StringProvider(self.file.read_text("utf-8")) if self.page else FileProvider(self.file)

    def get_hints(self):
        # Videos do not get smaller, and players have to be able to jump inside them.
        return {Hint.FRONT_ARTICLE: self.page, Hint.COMPRESS: self.file.suffix != ".mp4"}


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("pack", type=pathlib.Path)
    p.add_argument("zim", type=pathlib.Path)
    p.add_argument("--title", required=True, help="at most 30 characters")
    p.add_argument("--description", default="School lessons that use very little data", help="at most 80 characters")
    p.add_argument("--creator", required=True, help="who made the lessons")
    p.add_argument("--licence", required=True, help="licence of the lessons, see READ ME FIRST.txt in the pack")
    p.add_argument("--language", default="eng")
    a = p.parse_args()
    if len(a.title) > 30 or len(a.description) > 80:
        p.error("title or description is too long for Kiwix")
    if not (a.pack / "index.html").is_file():
        p.error(f"{a.pack} is not a pack")
    # The old file stays until the new one is complete.
    folder = tempfile.TemporaryDirectory(dir=a.zim.parent, prefix=".onebar-")
    part = pathlib.Path(folder.name) / a.zim.name
    files = sorted(f for f in a.pack.rglob("*") if f.suffix in TYPES)
    with Creator(part).config_indexing(True, a.language).config_compression(Compression.zstd) as zim:
        zim.set_mainpath("index.html")
        zim.add_illustration(48, icon())
        for name, value in {
            "Name": f"onebar_{a.language}_{a.zim.stem}", "Title": a.title, "Description": a.description,
            "Language": a.language, "Creator": a.creator, "Publisher": "onebar", "License": a.licence,
            "Date": datetime.date.today(), "Scraper": "onebar", "Tags": "_category:other;_videos:yes;_ftindex:yes",
        }.items():
            zim.add_metadata(name, value)
        for f in files:
            zim.add_item(Entry(a.pack, f))
    part.replace(a.zim)
    folder.cleanup()
    print(f"{a.zim}: {len(files)} files, {a.zim.stat().st_size / 1e6:.1f} MB")


main()
