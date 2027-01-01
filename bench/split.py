"""Kilobytes per minute of finished lessons, split into pictures, voice and container:  python bench/split.py OLD NEW"""
import json, subprocess, sys
from pathlib import Path

HOLD = {"blockchain_lecture", "piano_lesson", "inkscape_screen", "kettlebell", "active_learner"}


def ask(file, *what):
    return subprocess.run(["ffprobe", "-v", "error", *what, "-of", "csv=p=0", str(file)], capture_output=True, text=True).stdout


def look(file):
    n = {k: sum(int(x.strip(",")) for x in ask(file, "-select_streams", k + ":0", "-show_entries", "packet=size").split()) for k in "va"}
    total = file.stat().st_size
    return [total, n["v"], n["a"], total - n["v"] - n["a"]], float(ask(file, "-show_entries", "format=duration")) / 60


old, new = map(Path, sys.argv[1:3])
for name in ("small.mp4", "lesson.mp4"):
    print(f"\n{name}, kB per minute       old                              new\n{'lesson':22}{'min':>5} {'all':>7}{'pictures':>9}{'voice':>7}{'rest':>6}  {'all':>7}{'pictures':>9}{'voice':>7}{'rest':>6}  change")
    sums = {}
    for d in sorted(p for p in new.iterdir() if (p / name).exists() and (old / p.name / name).exists()):
        (a, m), (b, _) = look(old / d.name / name), look(d / name)
        for g in ("held out" if d.name in HOLD else "tuning lessons", "all"):
            t = sums.setdefault(g, [0, [0] * 4, [0] * 4]); t[0] += m
            t[1] = [x + y for x, y in zip(t[1], a)]; t[2] = [x + y for x, y in zip(t[2], b)]
        sums[d.name] = [m, a, b]
    for g in sorted(sums, key=lambda g: (g in ("held out", "tuning lessons", "all"), g == "all", g)):
        m, a, b = sums[g]; f = lambda v: "{:7.0f}{:9.0f}{:7.0f}{:6.1f}".format(*(x / m / 1000 for x in v))
        print(f"{g:22}{m:5.1f} {f(a)}  {f(b)}  {100 * (b[0] / a[0] - 1):+5.0f}%")
