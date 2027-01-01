"""Brightness (Y) and colour (C) of finished lessons, every picture:   python bench/colour.py OLD_FOLDER NEW_FOLDER [LESSON...]
PSNR in dB, higher is better. The other measures hardly look at colour, so this one makes sure it does not suffer."""
import subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np

W, H = 1280, 720; Y = W * H
TEN = {"piano_lesson", "kettlebell"}  # 10 pictures per second instead of 5


def pictures(path, first=""):
    p = subprocess.Popen(["ffmpeg", "-v", "error", "-i", str(path), "-vf", f"{first}scale={W}:{H}:flags=bicubic,format=yuv420p", "-fps_mode", "passthrough", "-f", "rawvideo", "-"], stdout=subprocess.PIPE)
    while len(d := p.stdout.read(Y * 3 // 2)) == Y * 3 // 2:
        yield np.frombuffer(d, np.uint8).astype(np.int16)


def look(name):
    source = next(p for p in Path("samples/real", name).glob("source.*") if p.suffix != ".json")
    streams = [pictures(source, f"fps={10 if name in TEN else 5}:start_time=0,")] + [pictures(Path(f, name, n)) for n in ("small.mp4", "lesson.mp4") for f in (old, new)]
    db = lambda a, b: 10 * np.log10(65025 / max(np.mean((a - b) ** 2), 0.01))
    r = np.array([[v for x in rest for v in (db(x[:Y], s[:Y]), db(x[Y:], s[Y:]))] for s, *rest in zip(*streams)])
    worst = np.sort(r, 0)[:max(1, len(r) // 20)].mean(0)
    return name, len(r), r.mean(0), worst


if __name__ == "__main__":
    old, new = sys.argv[1:3]
    names = sys.argv[3:] or sorted(p.name for p in Path(new).iterdir() if (p / "small.mp4").exists() and Path(old, p.name, "small.mp4").exists())
    print(f"{'old > new, dB':22}{'pictures':>8} | {'small Y':>15}{'small C':>15}{'C worst 5%':>15} | {'lesson Y':>15}{'lesson C':>15}{'C worst 5%':>15}")
    pair = lambda m, i: f"{m[i]:.1f} > {m[i + 2]:.1f}".rjust(15)
    with ThreadPoolExecutor(3) as pool:
        for name, n, mean, worst in pool.map(look, names):
            print(f"{name:22}{n:8} | " + pair(mean, 0) + pair(mean, 1) + pair(worst, 1) + " | " + pair(mean, 4) + pair(mean, 5) + pair(worst, 5), flush=True)
