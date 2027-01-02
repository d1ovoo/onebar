"""Picture benchmark. See bench/README.md.

  python bench/bench.py run  NAME [NAME...]     encode and measure configurations from configs.py
  python bench/bench.py rank [--anchor NAME]    table of size at equal quality (BD-rate)
"""
import argparse, hashlib, json, math, os, re, subprocess, sys, threading, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import psutil

ROOT = Path(__file__).resolve().parent.parent
WORK = ROOT / "target" / "bench"
RESULTS = Path(__file__).with_name("results.jsonl")
SIZE = (1280, 720)
METRICS = ["neg", "neg5", "xpsnr", "xpsnr5", "ssimu2"]


def clips(which):
    all_clips = json.loads(Path(__file__).with_name("clips.json").read_text("utf-8"))
    if which in ("tune", "hold", "full", "oak_tune", "oak_hold"):
        return [c for c in all_clips if c["set"] == which]
    if which == "all":
        return [c for c in all_clips if c["set"] in ("tune", "hold")]
    return [c for c in all_clips if c["name"] in which.split(",")]


def ff(args, cwd=None):
    """Runs ffmpeg and returns (wall seconds, processor seconds)."""
    start = time.time()
    p = psutil.Popen(["ffmpeg", "-hide_banner", "-nostats", "-v", "error", "-y", *args],
                     stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, stdin=subprocess.DEVNULL, cwd=cwd)
    cpu = [0.0]
    def watch():
        while True:
            try:
                t = p.cpu_times(); cpu[0] = max(cpu[0], t.user + t.system)
            except psutil.Error:
                return
            time.sleep(0.05)
    threading.Thread(target=watch, daemon=True).start()
    err = p.stderr.read().decode("utf-8", "replace")
    if p.wait() != 0:
        raise RuntimeError(f"ffmpeg failed: {' '.join(args)}\n{err[-1500:]}")
    return time.time() - start, cpu[0]


def reference(clip, fps):
    """The clip at 720p and `fps`, without loss. Everything is encoded from and compared with this."""
    out = WORK / "ref" / f"{clip['name']}_{fps:g}.mkv"
    if not out.exists():
        out.parent.mkdir(parents=True, exist_ok=True)
        tmp = out.with_suffix(".tmp.mkv")
        w, h = SIZE
        ff(["-ss", str(clip["start"]), "-t", str(clip["seconds"]), "-i", str(ROOT / clip["source"]), "-map", "0:V:0",
            "-vf", f"fps={fps}:start_time=0,scale=-2:'min({h},ih)':flags=bicubic:in_color_matrix=bt709:out_color_matrix=bt709"
                   ":out_range=tv,setsar=1,format=yuv420p",
            "-c:v", "ffv1", "-level", "3", "-g", "1", "-slices", "4", "-colorspace", "bt709", str(tmp)])
        tmp.replace(out)
    return out


def tail(values, share=0.05, low=True):
    """Mean of the worst 5% of the pictures."""
    v = np.sort(np.asarray(values, float))
    n = max(1, round(len(v) * share))
    return float(np.mean(v[:n] if low else v[-n:]))


def shape(ref):
    """Width, height and number of pictures of a reference."""
    if ref not in SHAPES:
        out = subprocess.run(["ffprobe", "-v", "error", "-count_packets", "-select_streams", "v:0", "-show_entries",
                              "stream=width,height,nb_read_packets", "-of", "csv=p=0", str(ref)], capture_output=True, text=True).stdout
        SHAPES[ref] = tuple(int(x) for x in out.strip().split(",")[:3])
    return SHAPES[ref]


SHAPES = {}
LOCK = threading.Lock()
SSIMU2 = ROOT / "target" / "ssimu2" / "release" / ("ssimu2.exe" if os.name == "nt" else "ssimu2")


def measure(video, ref, fps, key, held=False):
    """Compares a video with the reference, picture by picture. `held`: the video has fewer pictures and
    shows each one until the next, as a player does."""
    tmp = WORK / "tmp"; tmp.mkdir(parents=True, exist_ok=True)
    x, v = f"{key}.xpsnr", f"{key}.vmaf"
    w, h, count = shape(ref)
    # Time stamps are set as whole numbers. N/fps/TB is rounded down wrongly for some pictures.
    clock = f"settb=1/{fps},setpts=N"
    seen = (f"fps={fps}:start_time=0:round=near,tpad=stop_mode=clone:stop=99,trim=end_frame={count}," if held else "") + clock
    seen += f",scale={w}:{h}:flags=bicubic:sws_dither=none"  # no added noise when 10-bit becomes 8-bit
    graph = (f"[0:v]{seen},format=yuv420p,split[a][b];[1:v]{clock},format=yuv420p,split[c][d];"
             f"[a][c]libvmaf=n_threads=3:n_subsample=3:log_fmt=json:log_path={v}:model='version=vmaf_v0.6.1neg\\:name=neg':feature='name=cambi'[m];"
             f"[d][b]xpsnr=stats_file={x}[n]")
    ff(["-i", str(video), "-i", str(ref), "-filter_complex", graph, "-map", "[m]", "-f", "null", "-", "-map", "[n]", "-f", "null", "-"], cwd=tmp)
    # Slower measures look at a part of the pictures. The steps are not multiples of 2: encoders give every
    # 2nd, 4th, 8th... picture better quality, and only looking at those would flatter the result.
    pick = f",select='not(mod(n\\,{13 if fps <= 5 else 25}))'"
    out = subprocess.run([str(SSIMU2), str(w), str(h), str(video), seen + pick, str(ref), clock + pick], capture_output=True, text=True)
    if out.returncode:
        raise RuntimeError("ssimu2: " + out.stderr[-500:])
    s2 = [max(-50.0, float(l)) for l in out.stdout.split()]
    frames = [f["metrics"] for f in json.loads((tmp / v).read_text())["frames"]]
    frames = [f for f in frames if "neg" in f]
    xs = []
    for line in (tmp / x).read_text().splitlines():
        if line.startswith("n:"):
            part = line.replace(":", " ").split()
            y, u, w_ = (min(60.0, float(part[part.index(k) + 1])) for k in "yuv")
            xs.append((6 * y + u + w_) / 8)
    if len(xs) != count or len(frames) not in (count // 3, count // 3 + 1):
        raise RuntimeError(f"{video}: {len(frames)}/{len(xs)} pictures compared, expected {count}")
    (tmp / v).unlink(); (tmp / x).unlink()
    get = lambda k: [f[k] for f in frames]
    return {"frames": count, "neg": np.mean(get("neg")), "neg5": tail(get("neg")), "xpsnr": np.mean(xs), "xpsnr5": tail(xs),
            "ssimu2": np.mean(s2), "ssimu25": tail(s2), "cambi": np.mean(get("cambi")), "cambi5": tail(get("cambi"), low=False)}


def sizes(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "packet=codec_type,size", "-of", "csv=p=0", str(path)],
                         capture_output=True, text=True).stdout
    return sum(int(l.split(",")[1]) for l in out.splitlines() if l.startswith("video"))


def rates(clip, cfg):
    """Pictures per second of the video and of the reference. Clips about movement ask for more."""
    fps = cfg.get("fps", clip.get("fps", 5))
    return fps, cfg.get("ref_fps", fps)


def arguments(cfg, q, fps):
    return [re.sub(r"^FRAMES:(\d+)$", lambda m: str(int(m[1]) * fps), a.replace("{q}", str(q)).replace("{fps}", str(fps))) for a in cfg["args"]]


def planned(args, src, fps):
    """Replaces PLAN:seconds by keyframe times that suit this clip."""
    if not any(a.startswith("PLAN:") for a in args):
        return args
    from keyplan import change_scores, plan
    scores = change_scores(src)
    return [",".join(["0"] + [f"{k / fps:.3f}" for k in plan(scores, round(float(a[5:]) * fps))]) if a.startswith("PLAN:") else a for a in args]


def standalone(app, src, fps, vf, args, out):
    """Encodes with a SvtAv1EncApp that is not part of ffmpeg, for forks. `app` names an environment variable with its path."""
    raw, ivf = out.with_suffix(".y4m"), out.with_suffix(".ivf")
    ff(["-i", str(src), "-vf", (vf + "," if vf else "") + f"settb=1/{fps},setpts=N", "-pix_fmt", "yuv420p", "-r", str(fps), str(raw)])
    start = time.time()
    p = subprocess.run(["/usr/bin/time", "-f", "TIMES %U %S", os.environ[app], "-i", str(raw), "-b", str(ivf), *args], capture_output=True, text=True)
    wall = time.time() - start
    raw.unlink()
    if p.returncode:
        raise RuntimeError(f"{app} failed: {p.stderr[-800:]}")
    cpu = sum(float(x) for x in p.stderr.split("TIMES ")[-1].split()[:2])
    ff(["-i", str(ivf), "-c", "copy", str(out)])
    ivf.unlink()
    return wall, cpu


def job(clip, name, cfg, q):
    fps, ref_fps = rates(clip, cfg)
    args = arguments(cfg, q, fps)
    vf = cfg.get("vf")
    ident = json.dumps([clip["source"], clip["start"], clip["seconds"], fps, ref_fps, vf, args])
    key = hashlib.sha1(ident.encode()).hexdigest()[:16]
    if key in DONE:
        return DONE[key]
    src, ref = reference(clip, fps), reference(clip, ref_fps)
    out = WORK / "enc" / f"{key}.{cfg.get('ext', 'mp4')}"
    out.parent.mkdir(parents=True, exist_ok=True)
    if cfg.get("app"):
        wall, cpu = standalone(cfg["app"], src, fps, vf, args, out)
    else:
        wall, cpu = ff(["-i", str(src), *(["-vf", vf] if vf else []), *planned(args, src, fps), "-an", str(out)])
    m = measure(out, ref, ref_fps, key, held=fps != ref_fps or cfg.get("vfr", False))
    row = {"key": key, "config": name, "clip": clip["name"], "set": clip["set"], "q": q,
           "kbmin": sizes(out) / clip["seconds"] * 60 / 1000, "file_kbmin": out.stat().st_size / clip["seconds"] * 60 / 1000,
           "cpu_per_min": cpu / clip["seconds"] * 60, "wall": wall, **m, "fps": fps, "ref_fps": ref_fps, "vf": vf, "args": args,
           "when": time.strftime("%Y-%m-%d %H:%M:%S")}
    row = {k: round(float(v), 4) if isinstance(v, (float, np.floating)) else v for k, v in row.items()}
    with LOCK, open(RESULTS, "ab") as f:  # one write per line, or parallel jobs mix their lines
        f.write((json.dumps(row) + "\n").encode())
    DONE[key] = row
    if not cfg.get("keep"):
        out.unlink()
    return row


def load():
    rows = {}
    if RESULTS.exists():
        for line in RESULTS.read_text("utf-8").splitlines():
            try:
                r = json.loads(line); rows[r["key"]] = r
            except ValueError:
                pass  # cut off by a crash; it is simply measured again
    return rows


def bd_rate(anchor, test, metric):
    """Average size difference in percent at equal quality, over the quality range both reach."""
    from scipy.interpolate import PchipInterpolator
    def curve(rows):
        pts = sorted((r[metric], math.log(r["kbmin"])) for r in rows)
        clean = []
        for q, s in pts:  # quality has to grow with size
            if not clean or q > clean[-1][0] + 1e-6:
                clean.append((q, s))
        return np.array(clean).T
    a, t = curve(anchor), curve(test)
    if a.shape[1] < 2 or t.shape[1] < 2:
        return None
    lo, hi = max(a[0][0], t[0][0]), min(a[0][-1], t[0][-1])
    if hi - lo < 0.15 * (a[0][-1] - a[0][0]):
        return None  # hardly any common range: no honest answer
    x = np.linspace(lo, hi, 200)
    return (math.exp(np.mean(PchipInterpolator(*t)(x) - PchipInterpolator(*a)(x))) - 1) * 100


def rows_of(name, cfg, clip_list, have):
    out = {}
    for c in clip_list:
        fps, ref_fps = rates(c, cfg)
        for q in cfg["q"]:
            args = arguments(cfg, q, fps)
            key = hashlib.sha1(json.dumps([c["source"], c["start"], c["seconds"], fps, ref_fps, cfg.get("vf"), args]).encode()).hexdigest()[:16]
            if key in have:
                out.setdefault(c["name"], []).append(have[key])
    return out


def rank(names, anchor, which, per_clip=False):
    from configs import CONFIGS
    have = load(); cl = clips(which)
    base = rows_of(anchor, CONFIGS[anchor], cl, have)
    table = []
    for n in names or CONFIGS:
        rows = rows_of(n, CONFIGS[n], cl, have)
        common = [c for c in rows if c in base and len(rows[c]) >= 2]
        if not common:
            continue
        bd = {m: {c: bd_rate(base[c], rows[c], m) for c in common} for m in METRICS}
        mean = {m: (lambda v: np.mean(v) if v else float("nan"))([x for x in bd[m].values() if x is not None]) for m in METRICS}
        cpu = np.mean([r["cpu_per_min"] for c in common for r in rows[c]])
        overall = np.nanmean([mean[m] for m in METRICS])
        table.append((overall, n, len(common), mean, cpu, bd))
    print(f"set {which}, anchor {anchor}; percent size at equal quality, negative is smaller. 'score' = mean of all measures; a trailing 5 = worst 5% of pictures")
    print(f"{'config':26}{'clips':>5}{'score':>8}" + "".join(f"{m:>8}" for m in METRICS) + f"{'cpu s/min':>10}")
    for o, n, k, mean, cpu, bd in sorted(table, key=lambda t: t[0]):
        print(f"{n:26}{k:5}{o:8.1f}" + "".join(f"{mean[m]:8.1f}" for m in METRICS) + f"{cpu:10.0f}")
        if per_clip:
            for c in bd["neg"]:
                print(f"    {c:22}" + " " * 9 + "".join(f"{bd[m][c]:8.1f}" if bd[m][c] is not None else "       -" for m in METRICS))


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).parent))
    p = argparse.ArgumentParser()
    p.add_argument("command", choices=["run", "rank"])
    p.add_argument("names", nargs="*")
    p.add_argument("--set", default="tune", help="tune, hold, all, or clip names with commas")
    p.add_argument("--anchor", default="today")
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--clips", action="store_true", help="also show every clip")
    a = p.parse_args()
    from configs import CONFIGS
    DONE = load()
    if a.command == "run":
        todo = [(c, n, CONFIGS[n], q) for n in a.names for c in clips(a.set) for q in CONFIGS[n]["q"]]
        for c in clips(a.set):
            for f in {x for n in a.names for x in rates(c, CONFIGS[n])}:
                reference(c, f)
        start = time.time(); failed = 0
        with ThreadPoolExecutor(a.jobs) as pool:
            for f in [pool.submit(job, *t) for t in todo]:
                try:
                    f.result()
                except Exception as e:
                    failed += 1; print("FAILED", str(e)[:600], flush=True)
        print(f"{len(todo)} measurements, {failed} failed, {time.time() - start:.0f} s")
        rank([a.anchor] + [n for n in a.names if n != a.anchor], a.anchor, a.set, a.clips)
    else:
        rank(a.names, a.anchor, a.set, a.clips)
