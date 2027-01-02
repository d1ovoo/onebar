"""Voice benchmark. Run with the environment in target/bench/venv (see bench/README.md).

  python bench/voice.py run NAME [NAME...]    encode and measure configurations from voice_configs.py
  python bench/voice.py rank [NAME...]
"""
import argparse, hashlib, json, os, re, subprocess, sys, time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
WORK = ROOT / "target" / "bench" / "voice"
RESULTS = Path(__file__).with_name("voice_results.jsonl")
CLIPS = json.loads(Path(__file__).with_name("voice_clips.json").read_text("utf-8"))


def ff(*args):
    subprocess.run(["ffmpeg", "-v", "error", "-y", *map(str, args)], check=True, stdin=subprocess.DEVNULL)


def read(path, rate):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(rate), "-f", "f32le", "-"],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.float32).astype(np.float64)


def reference(clip):
    out = WORK / "ref" / f"{clip['name']}.wav"
    if not out.exists():
        out.parent.mkdir(parents=True, exist_ok=True)
        ff("-ss", clip["start"], "-t", clip["seconds"], "-i", ROOT / clip["source"], "-vn", "-ac", 1, "-ar", 48000, out)
    return out


def align(ref, deg):
    """Removes a constant delay of up to 400 ms (HE-AAC has a long one) and makes both equally long."""
    n = min(len(ref), len(deg), 16000 * 30)
    c = np.fft.irfft(np.fft.rfft(deg[:n], 2 * n) * np.conj(np.fft.rfft(ref[:n], 2 * n)))
    lags = np.r_[np.arange(0, 6400), np.arange(-1600, 0)]
    lag = int(lags[np.argmax(c[lags])])
    deg = deg[lag:] if lag >= 0 else np.r_[np.zeros(-lag), deg]
    n = min(len(ref), len(deg))
    return ref[:n], deg[:n], lag


def signal_job(a):
    """Everything that needs no graphics card, for one clip and one configuration."""
    clip, cfg, key = a
    ref = reference(clip)
    enc = WORK / "enc" / f"{key}.{cfg.get('ext', 'mp4')}"; enc.parent.mkdir(parents=True, exist_ok=True)
    if "tool" in cfg:  # an encoder outside ffmpeg
        cfg_mod = __import__("voice_configs"); getattr(cfg_mod, cfg["tool"])(ref, enc, cfg)
    else:
        ff("-i", ref, *(["-af", cfg["af"]] if cfg.get("af") else []), *cfg["args"], enc)
    pk = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "packet=size", "-of", "csv=p=0", str(enc)], capture_output=True, text=True).stdout.split()
    pk = [int(x.strip(",")) for x in pk if x.strip(",")]
    if enc.with_suffix(".sizes").exists():
        pk = json.loads(enc.with_suffix(".sizes").read_text())
    if "nominal_kbps" in cfg:
        pk = [cfg["nominal_kbps"] * 125 * clip["seconds"] / (cfg["packets_min"] * clip["seconds"] / 60)] * round(cfg["packets_min"] * clip["seconds"] / 60)
    dec = WORK / "dec" / f"{key}.wav"; dec.parent.mkdir(parents=True, exist_ok=True)
    ff("-i", enc, "-ac", 1, "-ar", 48000, dec)
    r, d, lag = align(read(ref, 16000), read(dec, 16000))
    from pesq import pesq
    from pystoi import stoi
    from visqol import VisqolApi
    api = VisqolApi(); api.create(mode="speech")
    parts = range(0, len(r) - 16000 * 8, 16000 * 10)
    gain = np.sqrt(np.mean(r ** 2) / max(1e-12, np.mean(d ** 2)))
    d = np.clip(d * gain, -1, 1)
    p = [pesq(16000, r[i:i + 160000], d[i:i + 160000], "wb", on_error=1) for i in parts]
    v = [api.measure_from_arrays(r[i:i + 160000], d[i:i + 160000], 16000).moslqo for i in parts]
    full = VisqolApi(); full.create(mode="audio")
    R, D = read(ref, 48000), read(dec, 48000); n = min(len(R), len(D)); D = np.clip(D * gain, -1, 1)
    parts = [min(48000 * 30, max(0, n - 480000))]  # slow, so only 10 seconds per clip
    f = [full.measure_from_arrays(R[i:i + 480000], D[i:i + 480000], 48000).moslqo for i in parts]
    return {"full": float(np.mean(f)), "kbmin": sum(pk) / clip["seconds"] * 60 / 1000, "packets_min": len(pk) / clip["seconds"] * 60,
            "pesq": float(np.mean(p)), "visqol": float(np.mean(v)), "estoi": float(stoi(r, d, 16000, extended=True)), "lag": lag}


def words(text):
    return re.sub(r"[^a-z0-9' ]", " ", text.lower()).split()


def errors(ref, hyp):
    prev = np.arange(len(hyp) + 1)
    for i, w in enumerate(ref, 1):
        cur = np.empty_like(prev); cur[0] = i
        for j, x in enumerate(hyp, 1):
            cur[j] = min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (w != x))
        prev = cur
    return int(prev[-1])


MODELS = {}


def transcribe(audio, name="small.en"):
    if name not in MODELS:
        for d in Path(sys.prefix).glob("Lib/site-packages/nvidia/*/bin"):
            os.environ["PATH"] = f"{d}{os.pathsep}{os.environ['PATH']}"
        from faster_whisper import WhisperModel
        try:
            MODELS[name] = WhisperModel(name, device="cuda", compute_type="float16"); list(MODELS[name].transcribe(np.zeros(16000, np.float32))[0])
        except Exception as e:
            print("no graphics card for speech recognition:", str(e)[:100]); MODELS[name] = WhisperModel(name, device="cpu", compute_type="int8", cpu_threads=6)
    seg, _ = MODELS[name].transcribe(audio.astype(np.float32), language="en", beam_size=5, temperature=[0.0, 0.2, 0.4], condition_on_previous_text=False)
    return " ".join(s.text for s in seg)


def with_noise(x, snr=10.0):
    """Speech-shaped steady noise: like a loud room, and the same noise every time."""
    rng = np.random.default_rng(7); n = rng.standard_normal(len(x))
    f = np.fft.rfft(n); hz = np.fft.rfftfreq(len(x), 1 / 16000); f *= 1 / np.maximum(hz, 200) ** 0.7
    n = np.fft.irfft(f, len(x)); loud = np.abs(x) > 0.02 * np.abs(x).max()
    return x + n * np.sqrt(np.mean(x[loud] ** 2) / np.mean(n ** 2) / 10 ** (snr / 10))


def truth(clip):
    """What was said, from the large model on the untouched sound."""
    p = WORK / "ref" / f"{clip['name']}.txt"
    if not p.exists():
        p.write_text(transcribe(read(reference(clip), 16000), "medium"), "utf-8")
    return words(p.read_text("utf-8"))


def load():
    rows = {}
    if RESULTS.exists():
        for l in RESULTS.read_text("utf-8").splitlines():
            r = json.loads(l)
            if "full" in r:  # rows from before the full-band score do not count
                rows[r["key"]] = r
    return rows


def key_of(clip, cfg):
    return hashlib.sha1(json.dumps([clip, {k: v for k, v in cfg.items()}], sort_keys=True).encode()).hexdigest()[:16]


def chosen(which):
    return [c for c in CLIPS if which == "all" or c["set"] == which]


def installed(which):
    """The clips to measure: with "all", optional clips whose video is not downloaded are left out."""
    return [c for c in chosen(which) if which != "all" or (ROOT / c["source"]).exists()]


def rank(names, which):
    from voice_configs import VOICES
    have = load(); table = []
    for n in names or VOICES:
        rows = [have[k] for c in chosen(which) if (k := key_of(c, VOICES[n])) in have]
        if rows:
            m = lambda k: np.mean([r[k] for r in rows]); english = [r for r in rows if r["clip"] != "art"] or rows  # nobody speaks English in "art"
            # Now and then the recogniser gets stuck and repeats itself. That says nothing about the sound.
            wrong = lambda k: np.median([100 * r[k] / r["words"] for r in english])
            # MP4 stores 4 bytes for every packet, but nothing if all are equally large.
            index = 0 if "-vbr" in VOICES[n].get("args", []) else m("packets_min") * 4 / 1000
            table.append((m("kbmin") + index, n, len(rows), m("kbmin") * 8 / 60, m("packets_min"), m("visqol"), m("full"), m("pesq"), m("estoi"),
                          wrong("err"), wrong("err_noise")))
    print(f"{'config':24}{'clips':>5}{'kB+index':>9}{'kbps':>6}{'pkt/min':>8}{'ViSQOL':>8}{'full':>6}{'PESQ':>6}{'ESTOI':>7}{'words wrong %':>15}{'in noise %':>12}")
    for t in sorted(table):
        print(f"{t[1]:24}{t[2]:5}{t[0]:9.1f}{t[3]:6.1f}{t[4]:8.0f}{t[5]:8.2f}{t[6]:6.2f}{t[7]:6.2f}{t[8]:7.3f}{t[9]:15.1f}{t[10]:12.1f}")


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).parent))
    p = argparse.ArgumentParser(); p.add_argument("command", choices=["run", "rank"]); p.add_argument("names", nargs="*")
    p.add_argument("--set", default="tune"); p.add_argument("--jobs", type=int, default=6)
    a = p.parse_args()
    from voice_configs import VOICES
    if a.command == "run":
        have = load(); start = time.time()
        for c in installed(a.set):
            reference(c)
        todo = [(c, VOICES[n], key_of(c, VOICES[n]), n) for n in a.names for c in installed(a.set)]
        todo = [t for t in todo if t[2] not in have]
        with ProcessPoolExecutor(a.jobs) as pool:
            done = {t[2]: pool.submit(signal_job, t[:3]) for t in todo}
            for c, cfg, key, n in todo:
                try:
                    row = done[key].result()
                except Exception as e:
                    print("FAILED", n, c["name"], str(e)[:300]); continue
                x = read(WORK / "dec" / f"{key}.wav", 16000); t = truth(c)
                row.update(words=len(t), err=errors(t, words(transcribe(x))), err_noise=errors(t, words(transcribe(with_noise(x)))))
                row = {"key": key, "config": n, "clip": c["name"], "set": c["set"], **row, "cfg": cfg}
                with open(RESULTS, "a", encoding="utf-8") as f:
                    f.write(json.dumps(row) + "\n")
                (WORK / "dec" / f"{key}.wav").unlink()
        print(f"{len(todo)} new measurements, {time.time() - start:.0f} s")
    rank(a.names if a.command == "run" else a.names, a.set)
