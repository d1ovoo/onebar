"""Every voice configuration that was tried."""
VOICES = {}


def opus(name, kbps, frame=60, app="voip", extra=(), af=None, rate=48000):
    VOICES[name] = {"af": af, "args": ["-c:a", "libopus", "-application", app, "-b:a", f"{kbps}k", "-ar", str(rate),
                                       "-frame_duration", str(frame), *map(str, extra)]}


VOICES["source"] = {"args": ["-c:a", "pcm_s16le"], "ext": "wav"}  # what the measures say without any loss
opus("today", 16)
for k in (6, 8, 9, 10, 11, 12, 14, 20, 24):
    opus(f"opus{k}", k)
VOICES["aac24_today"] = {"args": ["-c:a", "aac", "-ar", "24000", "-b:a", "24k"]}

# Round 2: packets, silence, clean-up before encoding, less bandwidth.
opus("opus10_f20", 10, 20); opus("opus10_f40", 10, 40); opus("opus10_f120", 10, 120)
opus("opus12_f120", 12, 120); opus("opus12_dtx", 12, 120, extra=("-dtx", 1)); opus("opus12_audio", 12, 120, app="audio")
LEVEL = "highpass=f=70,loudnorm=I=-18:TP=-2:LRA=7"
opus("opus12_level", 12, 120, af=LEVEL); opus("opus10_level", 10, 120, af=LEVEL)
opus("opus10_hp", 10, 120, af="highpass=f=70"); opus("opus10_hp_lp", 10, 120, af="highpass=f=70,lowpass=f=7600")
opus("opus10_denoise", 10, 120, af="highpass=f=70,afftdn=nr=10:nf=-40:tn=1"); opus("opus10_16k", 10, 120, rate=16000)
opus("opus9_level", 9, 120, af=LEVEL); opus("opus8_level", 8, 120, af=LEVEL)
for k in (16, 18, 20, 22):
    VOICES[f"aac{k}"] = {"args": ["-c:a", "aac", "-ar", "16000" if k < 20 else "22050", "-b:a", f"{k}k"]}
VOICES["aac20_24k"] = {"args": ["-c:a", "aac", "-ar", "24000", "-b:a", "20k"]}
VOICES["aac20_level"] = {"af": LEVEL, "args": ["-c:a", "aac", "-ar", "22050", "-b:a", "20k"]}

# HE-AAC and xHE-AAC from Fraunhofer's library, built in WSL by bench/build_fdk.sh. FFmpeg cannot make these.
def _wsl(command):
    import subprocess
    subprocess.run(["wsl", "-d", "Ubuntu", "--", "bash", "-c", command], check=True, capture_output=True)


def _linux(path):
    p = str(path).replace("\\", "/")
    return "/mnt/" + p[0].lower() + p[2:]


def fdk(ref, out, cfg):
    import subprocess
    wav, raw = out.with_suffix(".in.wav"), out.with_suffix(".raw")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(ref), *(["-af", cfg["af"]] if cfg.get("af") else []), "-ar", str(cfg["rate"]),
                    "-c:a", "pcm_s16le", str(wav)], check=True)
    _wsl(f"~/lessonbench/{cfg['program']} {cfg['options']} '{_linux(wav)}' '{_linux(raw)}'")
    kind = ["-f", "loas"] if cfg["program"] == "xheenc" else ["-f", "aac"]
    if cfg["program"] == "xheenc":
        _wsl(f"~/lessonbench/loasdec '{_linux(raw)}' '{_linux(out)}'"); raw.unlink()  # ffmpeg cannot read these
    else:
        subprocess.run(["ffmpeg", "-v", "error", "-y", *kind, "-i", str(raw), "-c", "copy", str(out)], check=True); raw.unlink()
    wav.unlink()


for k in (12, 14, 16, 20):
    VOICES[f"heaac{k}"] = {"tool": "fdk", "program": "aacenc", "options": f"-t 5 -r {k}000", "rate": 32000 if k > 14 else 24000}
for k in (12, 16):
    VOICES[f"xheaac{k}"] = {"tool": "fdk", "program": "xheenc", "options": f"-l -20 -r {k}000", "rate": 48000, "ext": "wav",
                            "nominal_kbps": k, "packets_min": 703}  # the file on disk is already decoded

# Round 3: 120 ms packets and DTX lost quality in round 2, so 60 ms again. With constant packets MP4 needs no size table.
for k in (10, 11, 12, 13):
    opus(f"opus{k}_cbr", k, 60, extra=("-vbr", 0))
opus("opus11", 11); opus("opus13", 13)
opus("opus13_wb", 13, 60, extra=("-cutoff", 8000)); opus("opus16_wb", 16, 60, extra=("-cutoff", 8000))
opus("opus11_level60", 11, 60, af=LEVEL); opus("opus11_hp60", 11, 60, af="highpass=f=70")

# Round 4: make pauses quieter so that they cost less; cheaper AAC for old phones.
GATE = "highpass=f=70,agate=threshold=0.012:ratio=6:range=0.03:attack=5:release=250:detection=rms"
opus("opus12_gate", 12, 60, af=GATE); opus("opus11_gate", 11, 60, af=GATE); opus("opus12_hp60", 12, 60, af="highpass=f=70")
for name, more in {"aac20_fast": ["-aac_coder", "fast"], "aac20_nopns": ["-aac_pns", "0"], "aac20_c7": ["-cutoff", "7000"], "aac20_c9": ["-cutoff", "9000"]}.items():
    VOICES[name] = {"args": VOICES["aac20_24k"]["args"] + more}
VOICES["aac18_24k"] = {"args": ["-c:a", "aac", "-ar", "24000", "-b:a", "18k"]}
VOICES["aac20_gate"] = {"af": GATE, "args": VOICES["aac20_24k"]["args"]}
for k in (18, 19):
    VOICES[f"aac{k}_c7"] = {"args": ["-c:a", "aac", "-ar", "24000", "-b:a", f"{k}k", "-cutoff", "7000"]}
VOICES["aac18_c6"] = {"args": ["-c:a", "aac", "-ar", "24000", "-b:a", "18k", "-cutoff", "6000"]}

# Music lessons (one clip only: piano). "full" is the measure that counts here.
for k in (24, 32, 40, 48):
    opus(f"music{k}", k, 60, app="audio")
opus("music32_f20", 32, 20, app="audio"); opus("music40_f20", 40, 20, app="audio"); opus("music48_f20", 48, 20, app="audio")
for k in (40, 48, 56, 64):
    VOICES[f"musicaac{k}"] = {"args": ["-c:a", "aac", "-ar", "44100", "-b:a", f"{k}k"]}
VOICES["musicaac48_32k"] = {"args": ["-c:a", "aac", "-ar", "32000", "-b:a", "48k"]}

# ---- Oak lessons: a fifth of the time nobody speaks ---------------------------------------------
opus("opus12_dtx60", 12, 60, extra=("-dtx", 1)); opus("opus11_dtx60", 11, 60, extra=("-dtx", 1))
opus("opus10_dtx60", 10, 60, extra=("-dtx", 1))


def opus_demo(ref, out, cfg):
    """libopus built with --enable-osce (OPUS_DEMO names its opus_demo). The packets are normal Opus; the
    enhancement is in the decoder, so today's browsers do not have it."""
    import json, os, struct, subprocess
    demo, pcm, bits, dec = os.environ["OPUS_DEMO"], out.with_suffix(".pcm"), out.with_suffix(".bit"), out.with_suffix(".dec")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(ref), "-ac", "1", "-ar", "48000", "-f", "s16le", str(pcm)], check=True)
    subprocess.run([demo, "-e", "voip", "48000", "1", str(cfg["kbps"] * 1000), "-framesize", "60", *cfg.get("enc", []), str(pcm), str(bits)], check=True, capture_output=True)
    subprocess.run([demo, "-d", "48000", "1", *cfg["dec"], str(bits), str(dec)], check=True, capture_output=True)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", "48000", "-ac", "1", "-i", str(dec), str(out)], check=True)
    data, at, sizes = bits.read_bytes(), 0, []
    while at < len(data):
        n = struct.unpack(">I", data[at:at + 4])[0]; sizes.append(n); at += 8 + n
    out.with_suffix(".sizes").write_text(json.dumps(sizes))
    for f in (pcm, bits, dec):
        f.unlink()


for k in (6, 7, 8, 9, 10, 12):
    for kind, dec in {"plain": ["-dec_complexity", "0"], "nolace": ["-dec_complexity", "7"], "nolace_bwe": ["-dec_complexity", "7", "-enable_osce_bwe"]}.items():
        VOICES[f"o16_{k}_{kind}"] = {"tool": "opus_demo", "kbps": k, "dec": dec, "enc": ["-bandwidth", "WB"] if kind != "plain" else [], "ext": "wav"}
