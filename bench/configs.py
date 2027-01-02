"""Every picture configuration that was tried. {q} is replaced by each quality value."""
CONFIGS = {}


def svt(name, preset=5, params="", g=150, q=(43, 51, 59), pix=None, **more):
    args = ["-c:v", "libsvtav1", "-preset", str(preset), "-crf", "{q}", "-g", str(g)]
    if params:
        args += ["-svtav1-params", params]
    if pix:
        args += ["-pix_fmt", pix]
    CONFIGS[name] = {"args": args, "q": list(q), **more}


# What src/produce.rs uses today.
svt("today")

# Only one full picture per clip. On whole lessons this is like one every 60 to 120 s.
LONG = 9999
svt("long", 5, g=LONG)


def options(prefix, preset, table, **more):
    for name, params in table.items():
        svt(prefix + name, preset, params, g=LONG, **more)


# Round 1a: how much does encoder effort buy?
for p in (4, 3, 2, 1, 0):
    svt(f"p{p}", p, g=LONG)

# Round 1b: one option at a time, at preset 5.
options("", 5, {
    "scm0": "scm=0", "scm1": "scm=1", "scm3": "scm=3",
    "tune0": "tune=0", "tune2": "tune=2", "tune3": "tune=3", "tune4": "tune=4",
    "varboost1": "enable-variance-boost=1:variance-boost-strength=1", "varboost2": "enable-variance-boost=1",
    "qm0": "enable-qm=1:qm-min=0", "qm8": "enable-qm=1",
    "tf0": "enable-tf=0", "tf2": "enable-tf=2", "tfs1": "tf-strength=1", "tfs4": "tf-strength=4",
    "sharp1": "sharpness=1", "acbias1": "ac-bias=1.0", "aq0": "aq-mode=0", "aq1": "aq-mode=1",
    "hl4": "hierarchical-levels=4", "hl3": "hierarchical-levels=3", "look120": "lookahead=120",
    "overlay": "enable-overlays=1", "dlf2": "enable-dlf=2",
    "qpcomp1": "qp-scale-compress-strength=1", "qpcomp3": "qp-scale-compress-strength=3",
    "keyq-8": "key-frame-qindex-offset=-8", "keyq-24": "key-frame-qindex-offset=-24",
})
svt("10bit", 5, g=LONG, pix="yuv420p10le")

# ---- The file for old phones -------------------------------------------------------------------


def x264(name, preset="slow", params="", profile="main", g=150, q=(26, 30, 34), extra=(), **more):
    args = ["-c:v", "libx264", "-preset", preset, "-profile:v", profile, "-crf", "{q}", "-g", str(g), *extra]
    CONFIGS[name] = {"args": args + (["-x264-params", params] if params else []), "q": list(q), **more}


x264("h264_today")
x264("h264_long", g=LONG)
x264("h264_high", g=LONG, profile="high")
x264("h264_veryslow", "veryslow", "level=3.1:ref=5", "high", LONG)
x264("h264_ref9", "veryslow", "level=4.0:ref=9:bframes=8", "high", LONG)
BEST = "level=4.0:ref=9:bframes=8:rc-lookahead=250"
for name, more in {
    "b16": "bframes=16", "aq0": "aq-mode=0", "aq2": "aq-mode=2", "aq3": "aq-mode=3", "nopsy": "psy=0", "psy03": "psy-rd=0.3,0",
    "still": "psy-rd=2.0,0.7:deblock=-3,-3:aq-strength=1.2", "deblock1": "deblock=1,1", "qcomp8": "qcomp=0.8", "qcomp5": "qcomp=0.5",
    "ip17": "ipratio=1.7", "ip12": "ipratio=1.2", "nombtree": "mbtree=0", "pb16": "pbratio=1.6", "fast": "me=tesa:subme=11:trellis=2",
}.items():
    x264("h264_" + name, "veryslow", BEST + ":" + more, "high", LONG)
CONFIGS["vp9"] = {"args": ["-c:v", "libvpx-vp9", "-b:v", "0", "-crf", "{q}", "-g", "9999", "-deadline", "good", "-cpu-used", "1", "-row-mt", "1",
                           "-lag-in-frames", "25", "-auto-alt-ref", "6", "-arnr-maxframes", "7"], "q": [32, 40, 48], "ext": "webm"}
CONFIGS["vp9_screen"] = {**CONFIGS["vp9"], "args": CONFIGS["vp9"]["args"] + ["-tune-content", "screen"]}

# Round 2: prepare the pictures before AV1 (preset 5, one full picture).
for name, vf in {
    "hqt2": "hqdn3d=0:0:2:2", "hqt4": "hqdn3d=0:0:4:4", "hqt8": "hqdn3d=0:0:8:8", "hq1": "hqdn3d=1:1:3:3",
    "ata": "atadenoise=0a=0.01:0b=0.02:1a=0.01:1b=0.02:2a=0.01:2b=0.02:s=5", "ata9": "atadenoise=s=9",
    "h540": "scale=-2:540:flags=lanczos", "h630": "scale=-2:630:flags=lanczos", "h432": "scale=-2:432:flags=lanczos",
    "deband": "deband=1thr=0.01:2thr=0.01:3thr=0.01", "nlm": "nlmeans=s=1.5:p=5:r=9",
}.items():
    svt(name, 5, g=LONG, vf=vf)

# Other AV1 encoders, tuned for screen pictures and not.
def aom(name, cpu, extra=(), q=(43, 51, 59), g=LONG, **more):
    CONFIGS[name] = {"args": ["-c:v", "libaom-av1", "-cpu-used", str(cpu), "-crf", "{q}", "-b:v", "0", "-g", str(g), "-lag-in-frames", "48",
                              "-row-mt", "1", "-threads", "4", *extra], "q": list(q), **more}


aom("aom4", 4); aom("aom3", 3); aom("aom2", 2)
aom("aom3_screen", 3, ["-aom-params", "tune-content=screen"])
aom("aom3_ssim", 3, ["-aom-params", "tune=ssim"])
aom("aom3_10bit", 3, ["-pix_fmt", "yuv420p10le"])
aom("aom3_noaq", 3, ["-aom-params", "deltaq-mode=0:aq-mode=0"])
CONFIGS["rav1e4"] = {"args": ["-c:v", "librav1e", "-speed", "4", "-qp", "{q}", "-g", "9999", "-tiles", "1"], "q": [130, 165, 200]}

# Keyframe distance, on whole lessons (--set full). gapN = every N seconds, planN = at changes, at most N seconds apart.
for s in (30, 60, 120, 240):
    svt(f"gap{s}", 5, g=s * 5, q=(51,))
for s in (60, 120, 180, 240):
    CONFIGS[f"plan{s}"] = {"args": ["-c:v", "libsvtav1", "-preset", "5", "-crf", "{q}", "-g", "9999", "-force_key_frames", f"PLAN:{s}"], "q": [51]}
svt("scd", 5, "scd=1", g=600, q=(51,))

# Leave out pictures that (almost) equal the one before. The player keeps showing the last one.
for name, limits in {"vfr1": "hi=128:lo=64:frac=0.01", "vfr2": "hi=320:lo=160:frac=0.05"}.items():
    CONFIGS[name] = {"args": ["-fps_mode", "vfr", *CONFIGS["long"]["args"]], "q": [43, 51, 59], "vf": "mpdecimate=" + limits, "vfr": True}

# Round 3: on top of preset 1.
options("p1_", 1, {"scm1": "scm=1", "vb1": "scm=1:enable-variance-boost=1:variance-boost-strength=1", "tfs1": "scm=1:tf-strength=1",
                   "fastdec1": "scm=1:fast-decode=1"})
for p in (0, 2, 3, 5, 8):
    svt(f"p{p}_scm1", p, "scm=1", g=LONG)
svt("p1_10bit", 1, "scm=1", g=LONG, pix="yuv420p10le")

# Leave out a picture only if every 8x8 block is nearly equal. vfr1 also skipped thin pencil lines.
for name, limits in {"vfr3": "hi=64:lo=32:frac=0.002", "vfr4": "hi=32:lo=16:frac=0.001"}.items():
    CONFIGS[name] = {**CONFIGS["vfr1"], "vf": "mpdecimate=" + limits}
    CONFIGS["p1_" + name] = {**CONFIGS[name], "args": ["-fps_mode", "vfr", *CONFIGS["p1_scm1"]["args"]]}
# SVT's own scale goes on after 63.
CONFIGS["p1_wide"] = {"args": ["-c:v", "libsvtav1", "-preset", "1", "-svtav1-params", "scm=1:crf={q}", "-g", "9999"], "q": [59, 63, 67]}

# Round 4: the last untried options, at preset 5.
options("", 5, {
    "superres": "superres-mode=4", "fastdec1": "fast-decode=1", "fastdec2": "fast-decode=2", "lumbias": "luminance-qp-bias=20",
    "startmg4": "startup-mg-size=4", "sharp-1": "sharpness=-1", "chroma+6": "chroma-u-ac-qindex-offset=6:chroma-v-ac-qindex-offset=6",
    "tx32": "max-tx-size=32", "nnorm1": "noise-norm-strength=1",
})

# The exact settings chosen for the converter, to compare with "today" at its CRF 50 and 32.
svt("p1_q52", 1, "scm=1", g=LONG, q=(52,))
svt("today_q50", 5, q=(50,))
x264("h264_vs_q32", "veryslow", "ref=5", "high", LONG, q=(32,))
x264("h264_today_q32", q=(32,))
x264("h264_vs_long", "veryslow", "ref=5", "high", LONG, q=(30, 34, 38, 42))
# At strong compression x264 makes coloured letters patchy. Seen by eye; only SSIMULACRA2 notices.
for o in (3, 6, 9):
    x264(f"h264_c{o}", "veryslow", f"level=3.1:ref=5:chroma-qp-offset=-{o}", "high", LONG)
x264("h264_c3_q32", "veryslow", "ref=5:chroma-qp-offset=-3", "high", LONG, q=(32,))
x264("h264_new", "veryslow", "ref=5:chroma-qp-offset=-3:aq-strength=0.8:psy-rd=0.3,0", "high", LONG, q=(28, 31, 34))
# H.264 final round: better colour, no psychovisual tricks, 5 references.
FINAL = "ref=5:chroma-qp-offset=-3:psy=0"
for name, more in {"": "", "_deblock1": ":deblock=1,1", "_qcomp8": ":qcomp=0.8", "_nombtree": ":mbtree=0", "_aq08": ":aq-strength=0.8", "_aq3": ":aq-mode=3", "_c0": ":chroma-qp-offset=0",
                   "_look": ":rc-lookahead=250", "_umh": ":me=umh:merange=32"}.items():
    x264("h264_final" + name, "veryslow", FINAL + more, "high", LONG, q=(28, 31, 34))
for name, more in {"aq06": "aq-strength=0.6", "aq07_q5": "aq-strength=0.7:qcomp=0.5", "aq08_ip17": "aq-strength=0.8:ipratio=1.7", "aq08_pb12": "aq-strength=0.8:pbratio=1.2",
                   "aq08_noskip": "aq-strength=0.8:no-fast-pskip=1:no-dct-decimate=1", "aq08_b16": "aq-strength=0.8:bframes=16", "aq08_look": "aq-strength=0.8:rc-lookahead=250"}.items():
    x264("h264_final_" + name, "veryslow", FINAL + ":" + more, "high", LONG, q=(28, 31, 34))
# More bits where contrast is low: the only thing that keeps faint grid lines.
options("scm1_", 5, {f"vb{k}": f"scm=1:enable-variance-boost=1:variance-boost-strength={k}" for k in (1, 2, 3)})
options("scm1_", 5, {"vb2_o4": "scm=1:enable-variance-boost=1:variance-boost-strength=2:variance-octile=4", "vb2_c2": "scm=1:enable-variance-boost=1:variance-boost-strength=2:variance-boost-curve=2"})
options("p1_", 1, {"vb2": "scm=1:enable-variance-boost=1:variance-boost-strength=2"})
for name, more in {"a8p3": "aq-strength=0.8:psy-rd=0.3,0", "a8p6": "aq-strength=0.8:psy-rd=0.6,0", "a10p6": "psy-rd=0.6,0", "a10p10": "psy-rd=1.0,0"}.items():
    x264("h264_new_" + name, "veryslow", "ref=5:chroma-qp-offset=-3:" + more, "high", LONG, q=(28, 31, 34))
options("scm1_", 5, {f"vb{k}_c{c}": f"scm=1:enable-variance-boost=1:variance-boost-strength={k}:variance-boost-curve={c}" for k, c in ((1, 1), (1, 2), (2, 1), (3, 2))})
# What the converter uses now.
svt("new_small", 1, "scm=1:enable-variance-boost=1:variance-boost-strength=2:variance-boost-curve=2", g=LONG)
CONFIGS["new_small_q57"] = {**CONFIGS["new_small"], "q": [57]}
CONFIGS["new_small_q63"] = {**CONFIGS["new_small"], "q": [63]}
# Android promises only Baseline and Main for H.264 (developer.android.com/media/platform/supported-formats),
# and lesson.mp4 is for the phones that cannot play anything else. So: how much does Main cost?
x264("h264_new_main", "veryslow", "ref=5:chroma-qp-offset=-3:aq-strength=0.8:psy-rd=0.3,0", "main", LONG, q=(28, 31, 34))
svt("new_small_p3", 3, "scm=1:enable-variance-boost=1:variance-boost-strength=2:variance-boost-curve=2", g=LONG)
svt("new_small_p0", 0, "scm=1:enable-variance-boost=1:variance-boost-strength=2:variance-boost-curve=2", g=LONG)
# The best of the last round on top of the settings in use (preset 5 to save time).
options("scm1_vb2_c2_", 5, {k: "scm=1:enable-variance-boost=1:variance-boost-strength=2:variance-boost-curve=2:" + v for k, v in
                            {"lum10": "luminance-qp-bias=10", "lum25": "luminance-qp-bias=25", "dlf2": "enable-dlf=2"}.items()})

# ---- Oak lessons (sets oak_tune and oak_hold) --------------------------------------------------
# Real use is at 57 to 63, so these measure around there.
NEW = "scm=1:enable-variance-boost=1:variance-boost-strength=2:variance-boost-curve=2"
OAKQ = (50, 57, 63)
svt("oak_now", 1, NEW, g=LONG, q=OAKQ)
for p in (0, 2, 3, 4):
    svt(f"oak_p{p}", p, NEW, g=LONG, q=OAKQ)
svt("oak_10bit", 1, NEW, g=LONG, q=OAKQ, pix="yuv420p10le")
options("oak_", 1, {
    "tune5": NEW + ":tune=5", "tune0": NEW + ":tune=0", "acbias1": NEW + ":ac-bias=1.0", "novb": "scm=1",
    "fast1": NEW + ":fast-decode=1", "fast2": NEW + ":fast-decode=2", "scm3": NEW.replace("scm=1", "scm=3"),
    "grain8": NEW + ":film-grain=8", "sharp1": NEW + ":sharpness=1",
}, q=OAKQ)


def fork(name, app, preset, params, q=OAKQ, depth=8, **more):
    args = ["--preset", str(preset), "--crf", "{q}", "--keyint", "-1", "--input-depth", str(depth), "--progress", "0",
            "--color-primaries", "1", "--transfer-characteristics", "1", "--matrix-coefficients", "1"]  # as the reference; without it colours are compared wrongly
    for k, v in (x.split("=") for x in params.split(":")):
        args += ["--" + k, v]
    CONFIGS[name] = {"args": args, "q": list(q), "app": app, **more}


fork("oak_hdr_plain", "SVT_HDR", 1, NEW)  # the fork with its own defaults
fork("oak_hdr_quiet", "SVT_HDR", 1, NEW + ":enable-qm=0:sharpness=0:ac-bias=0:noise-norm-strength=0:sharp-tx=0:qp-scale-compress-strength=0:kf-tf-strength=3:tf-strength=3")
