"""How much of faint graph paper lines survives?   python bench/faint.py
A real slide and a dark screen get lines of known contrast (in steps of brightness out of 255)."""
import subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np

W = Path("target/bench/faint"); W.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(Path(__file__).parent)); import bench
REF = Path("target/bench/ref")
ff = lambda *a: subprocess.run(["ffmpeg", "-v", "error", "-y", *map(str, a)], capture_output=True).stdout
svt = lambda preset, crf, more="": ["-c:v", "libsvtav1", "-preset", preset, "-crf", crf, "-g", 9999, "-svtav1-params", "scm=1" + more]
VB = ":enable-variance-boost=1:variance-boost-strength="
h264 = lambda crf, more: ["-c:v", "libx264", "-preset", "veryslow", "-refs", 5, "-crf", crf, "-g", 9999, "-x264-params", "chroma-qp-offset=-3:psy=0:" + more]
WAYS = {
    "AV1 before (p5, 50)": ["-c:v", "libsvtav1", "-preset", 5, "-crf", 50, "-g", 150], "AV1 52": svt(2, 52), "AV1 52 boost 1": svt(2, 52, VB + "1"),
    "AV1 54 boost 2": svt(2, 54, VB + "2"), "AV1 60": svt(2, 60), "AV1 60 boost 1": svt(2, 60, VB + "1"), "AV1 60 boost 2": svt(2, 60, VB + "2"),
**{f"AV1 {crf} boost {k} curve {c}": svt(2, crf, f"{VB}{k}:variance-boost-curve={c}") for crf in (53, 60) for k, c in ((1, 1), (1, 2), (2, 1), (2, 2), (3, 2))},
    **{f"AV1 now {crf}": svt(1, crf, f"{VB}2:variance-boost-curve=2") for crf in (57, 60, 61, 62, 63)},
    "H.264 before (32)": ["-c:v", "libx264", "-preset", "slow", "-crf", 32, "-g", 150],
    **{f"H.264 {crf} aq {aq}": h264(crf, f"aq-strength={aq}") for crf in (32, 34, 36) for aq in (0.6, 0.8, 1.0)},
    **{f"H.264 {crf} aq {aq} psy {psy}": h264(crf, f"aq-strength={aq}:psy=1:psy-rd={psy},0") for crf in (32, 34) for aq in (0.8, 1.0) for psy in (0.3, 0.6, 1.0)}, "H.264 now 32": h264(32, "aq-strength=0.8:psy-rd=0.3,0:psy=1"), "H.264 now 34": h264(34, "aq-strength=0.8:psy-rd=0.3,0:psy=1"),
    **{f"H.264 final Main {crf}": [*h264(crf, "aq-strength=0.8:psy-rd=0.3,0:psy=1"), "-profile:v", "main"] for crf in (31, 32, 33, 34)},
    "H.264 34 aq 0.8 mode 3": h264(34, "aq-strength=0.8:aq-mode=3"),
    "H.264 34 aq 0.8 no skip": h264(34, "aq-strength=0.8:no-dct-decimate=1:no-fast-pskip=1"), "H.264 34 aq 0.8 deadzone": h264(34, "aq-strength=0.8:trellis=0:deadzone-intra=6"),
}
if len(sys.argv) > 1:
    WAYS = {k: v for k, v in WAYS.items() if sys.argv[1] in k}


def grey(file):
    return np.frombuffer(ff("-ss", 6, "-i", file, "-frames:v", 1, "-pix_fmt", "gray", "-f", "rawvideo", "-"), np.uint8).reshape(720, 1280).astype(float)


def one(job):
    clip, at, contrast, way = job
    name = f"{clip}_{contrast}"; out = W / f"{name}_{abs(hash(way))}.mkv"
    ff("-i", W / f"{name}.mkv", *WAYS[way], out)
    a, b, c = grey(W / f"{clip}_0.mkv"), grey(W / f"{name}.mkv"), grey(out)
    lines = np.abs(b - a) >= contrast * 0.6; beside = np.roll(lines, 3, 1) & np.roll(lines, 3, 0) & ~lines | (np.roll(lines, 5, 1) & ~lines)
    calm = np.abs(a - np.median(a)) < 3  # only where the slide itself is empty
    was = abs(b[lines & calm].mean() - b[beside & calm].mean()); now = abs(c[lines & calm].mean() - c[beside & calm].mean())
    size = out.stat().st_size / 1000; out.unlink(); return clip, contrast, way, 100 * now / was, size


CLIPS = {"log_plots": 40, "blender": 20}; CONTRAST = (5, 10, 20)
for clip, at in CLIPS.items():
    bench.reference(next(c for c in bench.clips("all") if c["name"] == clip), 5)
    for c in (0, *CONTRAST):
        colour = "black" if clip == "log_plots" else "white"
        grid = f",drawgrid=x=7:y=9:w=48:h=48:t=1:c={colour}@{c / 255:.4f}" if c else ""
        ff("-ss", at, "-i", REF / f"{clip}_5.mkv", "-vf", f"trim=end_frame=1,loop=59:1,setpts=N/5/TB{grid}", "-r", 5, "-c:v", "ffv1", W / f"{clip}_{c}.mkv")
jobs = [(k, a, c, w) for k, a in CLIPS.items() for c in CONTRAST for w in WAYS]
with ThreadPoolExecutor(4) as pool:
    got = {(k, c, w): (s, z) for k, c, w, s, z in pool.map(one, jobs)}
print(f"{'percent of the line contrast that is left (kB)':48}" + "".join(f"{k + ' ' + str(c):>16}" for k in CLIPS for c in CONTRAST))
for w in WAYS:
    print(f"{w:48}" + "".join("{:8.0f}% ({:3.0f})".format(*got[k, c, w]).rjust(16) for k in CLIPS for c in CONTRAST))
