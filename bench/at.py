"""Average size and quality at one setting, between the measured ones:  python bench/at.py tune today:50 p1_scm1:50 ...
Shows what a student gets, while 'rank' compares at equal quality."""
import math, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import bench
from configs import CONFIGS

which, *wanted = sys.argv[1:]
have = bench.load(); columns = ["kbmin", *bench.METRICS, "ssimu25", "cambi", "cpu_per_min"]
clips = bench.clips(which)
print(f"{'':22}{'clips':>5}" + "".join(f"{c:>9}" for c in columns))
for w in wanted:
    name, q = w.split(":"); q = float(q); found = []
    for c, rows in bench.rows_of(name, CONFIGS[name], clips, have).items():
        rows = sorted(rows, key=lambda r: r["q"])
        if any(r["q"] == q for r in rows):
            found.append({c: next(r for r in rows if r["q"] == q)[c] for c in columns}); continue
        for a, b in zip(rows, rows[1:]):
            if a["q"] <= q <= b["q"]:
                t = (q - a["q"]) / (b["q"] - a["q"])
                mix = {k: a[k] * (1 - t) + b[k] * t for k in columns}
                mix["kbmin"] = math.exp(math.log(a["kbmin"]) * (1 - t) + math.log(b["kbmin"]) * t); found.append(mix)
    if found:
        print(f"{w:22}{len(found):5}" + "".join(f"{sum(f[c] for f in found) / len(found):9.2f}" for c in columns))
