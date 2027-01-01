"""How far can a lesson be compressed before a student loses something?   target/bench/venv/Scripts/python bench/limit.py
For each step: size, SSIMULACRA2 (90 perfect, 70 good, 50 medium, 30 low) and how much text a reading program reads differently."""
import difflib, json, logging, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).parent)); logging.disable(logging.CRITICAL)
import bench as b

OPT = "scm=1:enable-variance-boost=1:variance-boost-strength=2:variance-boost-curve=2"
STEPS = [(720, 5, 57), (720, 5, 60), (720, 5, 63), (720, 5, 65), (720, 5, 67), (720, 5, 70), (540, 5, 51), (540, 5, 57), (540, 5, 61), (540, 5, 64),
         (432, 5, 50), (432, 5, 56), (720, 3, 60), (720, 3, 65)]
CLIPS = ["adaptive", "art", "chemistry", "log_plots", "maths_arch", "sem", "blender"]
OUT = b.WORK / "limit"; OUT.mkdir(parents=True, exist_ok=True); LOG = b.WORK / "limit.jsonl"


def pictures(path, step, w, h):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-vf", f"fps=5:start_time=0,select='not(mod(n+7\\,{step}))',scale={w}:{h}:flags=bicubic", "-fps_mode", "passthrough",
                          "-pix_fmt", "bgr24", "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(-1, h, w, 3)


def encode(job):
    c, (height, fps, crf) = job; out = OUT / f"{c['name']}_{height}_{fps}_{crf}.mp4"; ref = b.reference(c, 5)
    if not out.exists():
        b.ff(["-i", str(ref), "-vf", f"fps={fps},scale=-2:{height}:flags=lanczos", "-c:v", "libsvtav1", "-preset", "3", "-g", "9999", "-svtav1-params", f"{OPT}:crf={crf}", "-an", str(out)])
    m = b.measure(out, ref, 5, out.stem, held=fps != 5)
    return c["name"], (height, fps, crf), b.sizes(out) / c["seconds"] * 60 / 1000, m


if __name__ == "__main__":
    from rapidocr import RapidOCR
    engine = RapidOCR(); clips = b.clips(",".join(CLIPS)); got = {}
    read = lambda img: (lambda r: " ".join(r.txts) if r is not None and r.txts else "")(engine(img))
    for c in clips: b.reference(c, 5)
    with ThreadPoolExecutor(5) as pool:
        for name, s, size, m in pool.map(encode, [(c, s) for s in STEPS for c in clips]):
            got[name, s] = [size, m["ssimu2"], m["ssimu25"], None]
    for c in clips:
        if c["name"] in ("art", "chemistry", "maths_arch"): continue  # hardly any text
        ref = b.reference(c, 5); w, h, n = b.shape(ref); step = max(1, n // 8); truth = [read(x) for x in pictures(ref, step, w, h)]; total = sum(map(len, truth))
        for s in STEPS:
            text = [read(x) for x in pictures(OUT / f"{c['name']}_{s[0]}_{s[1]}_{s[2]}.mp4", step, w, h)]
            same = sum(k.size for t, g in zip(truth, text) for k in difflib.SequenceMatcher(None, t, g, autojunk=False).get_matching_blocks())
            got[c["name"], s][3] = 100 * (1 - same / max(1, total))
    LOG.write_text("\n".join(json.dumps([k[0], *k[1], *v]) for k, v in got.items()), "utf-8")
    print("kB/min  SSIMULACRA2/worst  text read differently %\n" + " " * 13 + "".join(f"{c:>19}" for c in CLIPS) + "   mean kB")
    for s in STEPS:
        print("{}p {}fps {:2}".format(*s) + "".join((lambda v: f"{v[0]:5.0f} {v[1]:3.0f}/{v[2]:3.0f} " + (f"{v[3]:4.1f}" if v[3] is not None else "   -"))(got[c, s]).rjust(19) for c in CLIPS) + f"{np.mean([got[c, s][0] for c in CLIPS]):9.0f}")
