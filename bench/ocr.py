"""Does small text stay readable? Reads the same pictures from the source and from the compressed video and
compares what was read. target/bench/venv/Scripts/python bench/ocr.py CRF [CRF...] [--clips a,b] [--preset 5]"""
import argparse, difflib, subprocess, sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).parent))
import bench as b


def pictures(path, step, w, h):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-vf", f"select='not(mod(n+7\\,{step}))',scale={w}:{h}", "-fps_mode", "passthrough",
                          "-pix_fmt", "bgr24", "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(-1, h, w, 3)


def main():
    p = argparse.ArgumentParser(); p.add_argument("crf", nargs="+"); p.add_argument("--clips", default="adaptive,log_plots,sem,blender"); p.add_argument("--preset", default="5")
    a = p.parse_args()
    import logging; logging.disable(logging.CRITICAL)
    from rapidocr import RapidOCR
    engine = RapidOCR()
    def read(img):
        r = engine(img); return " ".join(r.txts) if r is not None and r.txts else ""
    print(f"{'clip':12}{'characters':>11}" + "".join(f"{'CRF ' + c:>9}" for c in a.crf) + "   characters read differently, %")
    for c in b.clips(a.clips):
        ref = b.reference(c, c.get("fps", 5)); w, h, n = b.shape(ref); step = max(1, n // 8)
        truth = [read(x) for x in pictures(ref, step, w, h)]; total = sum(map(len, truth)); row = []
        for crf in a.crf:
            out = b.WORK / "enc" / f"ocr_{c['name']}_{crf}.mp4"
            b.ff(["-i", str(ref), "-c:v", "libsvtav1", "-preset", a.preset, "-crf", crf, "-g", "9999", "-an", str(out)])
            got = [read(x) for x in pictures(out, step, w, h)]; out.unlink()
            same = sum(m.size for t, g in zip(truth, got) for m in difflib.SequenceMatcher(None, t, g, autojunk=False).get_matching_blocks())
            row.append(100 * (1 - same / max(1, total)))
        print(f"{c['name']:12}{total:11}" + "".join(f"{x:9.1f}" for x in row), flush=True)


if __name__ == "__main__":
    main()
