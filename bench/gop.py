"""Size of the picture data for different keyframe distances, on whole lessons. Sizes only: at the same CRF the
quality hardly depends on this. python bench/gop.py"""
import sys, json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import bench as b, numpy as np
from keyplan import change_scores, plan

STORE = b.WORK / "gop.json"
have = json.loads(STORE.read_text()) if STORE.exists() else {}
clips = b.clips("full"); refs = {c["name"]: b.reference(c, 5) for c in clips}
scores = {n: change_scores(r) for n, r in refs.items()}


def one(c, name, args):
    k = f"{c['name']} {name}"
    if k not in have:
        out = b.WORK / "enc" / f"gop_{c['name']}_{name}.mp4".replace(" ", "")
        b.ff(["-i", str(refs[c["name"]]), "-c:v", "libsvtav1", "-preset", "5", "-crf", "51", *args, "-an", str(out)])
        have[k] = b.sizes(out) / c["seconds"] * 60 / 1000; out.unlink(); STORE.write_text(json.dumps(have))
    return have[k]


variants = {f"every {s} s": (lambda c, s=s: ["-g", str(s * 5)]) for s in (30, 60, 120, 240, 9999)}
for s in (30, 60, 120, 240):
    variants[f"planned {s} s"] = lambda c, s=s: ["-g", "99999", "-force_key_frames", ",".join(["0"] + [f"{k / 5:.1f}" for k in plan(scores[c["name"]], s * 5)])]
print(f"{'kB/min':14}" + "".join(f"{c['name'][5:]:>12}" for c in clips) + f"{'mean':>8}{'keys/min':>9}")
with ThreadPoolExecutor(5) as pool:
    for name, make in variants.items():
        r = list(pool.map(lambda c: one(c, name, make(c)), clips))
        keys = np.mean([len(plan(scores[c["name"]], int(name.split()[1]) * 5)) / c["seconds"] * 60 for c in clips]) if "planned" in name else 60 / int(name.split()[1])
        print(f"{name:14}" + "".join(f"{x:12.0f}" for x in r) + f"{np.mean(r):8.1f}{keys:9.2f}", flush=True)
