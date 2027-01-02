"""Picture bytes and average jump for different limits between keyframes, on whole Oak lessons. Keyframes are placed
where the picture changes, as onebar does. `python bench/keygap.py [120 60 30]`"""
import json, sys, threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import bench as B
from configs import NEW
from keyplan import change_scores, plan

B.WORK.mkdir(parents=True, exist_ok=True)

FPS = 5
STORE = B.WORK / "keygap.json"
STORE_LOCK = threading.Lock()
have = json.loads(STORE.read_text()) if STORE.exists() else {}


def lesson(folder, limits):
    todo = [g for g in limits if f"{folder.name} {g}" not in have]
    if not todo:
        return
    ref = B.WORK / f"keygap_{folder.name}.mkv"
    B.ff(["-i", str(folder / "source.mp4"), "-map", "0:V:0", "-vf", f"fps={FPS}:start_time=0,scale=-2:'min(720,ih)':flags=bicubic,setsar=1,format=yuv420p",
          "-c:v", "libx264", "-qp", "0", "-preset", "ultrafast", str(ref)])
    scores = change_scores(ref)
    for g in todo:
        keys = [0] + plan(scores, g * FPS)
        out = ref.with_suffix(f".{g}.mp4")
        B.ff(["-i", str(ref), "-c:v", "libsvtav1", "-preset", "5", "-crf", "57", "-g", "99999", "-force_key_frames",
              ",".join(f"{k / FPS:.1f}" for k in keys), "-svtav1-params", NEW, "-an", str(out)])
        gaps = [b - a for a, b in zip(keys, keys[1:] + [len(scores)])]
        with STORE_LOCK:
            have[f"{folder.name} {g}"] = {"kbmin": B.sizes(out) / 1000 / (len(scores) / FPS / 60), "keys": len(keys),
                                          "worst_jump_s": max(gaps) / FPS, "mean_jump_s": sum(x * x for x in gaps) / 2 / len(scores) / FPS}
            STORE.write_text(json.dumps(have, indent=1))
        out.unlink()
    ref.unlink()


if __name__ == "__main__":
    limits = [int(x) for x in sys.argv[1:]] or [120, 60, 30]
    folders = sorted({(B.ROOT / c["source"]).parent for c in B.clips("oak_tune") + B.clips("oak_hold")})
    with ThreadPoolExecutor(2) as pool:
        list(pool.map(lambda f: lesson(f, limits), folders))
    for f in folders:
        rows = [have[f"{f.name} {g}"] for g in limits]
        print(f"{f.name[:40]:40}" + "".join(f"{r['kbmin']:8.1f} {100 * (r['kbmin'] / rows[0]['kbmin'] - 1):+5.0f}% {r['mean_jump_s']:5.1f} s" for r in rows))
