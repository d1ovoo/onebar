"""Writes bench/RESULTS.md: every idea that was tried and what it gained or lost.   python bench/table.py"""
import json, subprocess, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import bench
import numpy as np
from configs import CONFIGS

HERE = Path(__file__).parent
WHAT = {
    "today": "Before this work: preset 5, a full picture every 30 s", "long": "Preset 5, full pictures only where needed",
    "p0": "Preset 0", "p1": "Preset 1", "p2": "Preset 2", "p3": "Preset 3", "scm0": "Never treat it as a screen recording", "scm1": "Always treat it as a screen recording",
    "scm3": "Other screen detection", "p0_scm1": "Preset 0 + screen mode", "p1_scm1": "**Preset 1 + screen mode**", "p2_scm1": "Preset 2 + screen mode",
    "p3_scm1": "Preset 3 + screen mode", "p1_vb1": "... + more bits for flat areas", "p1_tfs1": "... + weaker temporal filter", "p1_10bit": "... + 10 bits per colour",
    "p1_vfr3": "... + leave out pictures that stay the same", "p1_vfr4": "... + the same, stricter", "p1_fastdec1": "... + easier to decode", "p1_wide": "... + compression beyond CRF 63",
    "tune0": "Tune for the eye (VQ)", "tune2": "Tune for SSIM", "tune3": "Tune for film grain", "tune4": "Tune for still pictures (MS-SSIM)", "varboost1": "More bits for flat areas",
    "varboost2": "More bits for flat areas, stronger", "qm0": "Quantisation matrices", "qm8": "Quantisation matrices, weaker", "tf0": "No temporal filter", "tfs1": "Weaker temporal filter",
    "sharp1": "Sharper loop filter", "sharp-1": "Softer loop filter", "acbias1": "Keep more texture", "aq0": "No adaptive quantisation", "hl4": "Shorter picture groups",
    "look120": "Look 120 pictures ahead", "keyq-24": "Better full pictures", "keyq-8": "Slightly better full pictures", "overlay": "Overlay pictures", "dlf2": "More loop filter search",
    "qpcomp1": "Even out quality between picture levels", "superres": "AV1 super-resolution", "lumbias": "More bits for dark areas", "startmg4": "Shorter first group",
    "chroma+6": "Fewer bits for colour", "vfr1": "Leave out pictures that hardly change", "hqt2": "Remove noise over time", "hqt4": "Remove noise over time, stronger",
    "h540": "540p instead of 720p", "h630": "630p instead of 720p", "aom3": "libaom, speed 3", "aom3_screen": "libaom, speed 3, screen mode", "new_small_p3": "Settings in use, but preset 3", "new_small_p0": "Settings in use, but preset 0", "scm1_vb2_c2": "Settings in use, but preset 5", "vp9": "VP9", "vp9_screen": "VP9, screen mode",
    "h264_today": "Before this work: slow, Main, a full picture every 30 s", "h264_long": "Full pictures only where needed", "h264_high": "... + High profile",
    "h264_veryslow": "... + veryslow, 5 references", "h264_ref9": "... + 9 references, 8 B-pictures", "h264_b16": "... + 16 B-pictures", "h264_aq0": "... + no adaptive quantisation",
    "h264_c3": "veryslow, 5 references, slightly better colour", "h264_c6": "veryslow, 5 references, better colour", "h264_c9": "veryslow, 5 references, much better colour", "h264_aq3": "... + more bits for dark areas", "h264_nopsy": "... + no psychovisual tricks", "h264_psy03": "... + weak psychovisual tricks", "h264_deblock1": "... + softer edges",
    "new_small": "**In use: preset 1, screen mode, variance boost 2, curve 2**", "h264_new_main": "**In use: veryslow, Main, 5 references, better colour, weak tricks**",
    "h264_new": "The same with High profile, which Android does not promise", "h264_new_a8p3": "The same with High profile, which Android does not promise",
    "h264_final_aq06": "Smallest, but faint lines disappear", "h540": "540p instead of 720p", "h432": "432p instead of 720p", "deband": "Remove colour steps first", "nlm": "Remove noise first",
    "h264_qcomp8": "... + qcomp 0.8", "h264_ip17": "... + better full pictures", "h264_nombtree": "... + no macroblock tree",
}


def describe(n):
    """The words above, or else the exact options."""
    args = [str(a) for a in CONFIGS[n]["args"]]
    after = lambda flag: args[args.index(flag) + 1] if flag in args else ""
    options = after("-svtav1-params") or after("-x264-params") or after("-aom-params") or " ".join(f"{k}={v}" for k, v in CONFIGS[n].items() if k not in ("args", "q"))
    return WHAT.get(n) or " ".join(x for x in (f"preset {after('-preset')}" if "-preset" in args else "", options.replace(":", " ")) if x)


def table(title, anchor, names, which):
    have = bench.load(); clips = bench.clips(which)
    base = bench.rows_of(anchor, CONFIGS[anchor], clips, have)
    lines = [f"### {title}", "", "| Idea | Name | Clips | Mean | NEG | worst 5% | XPSNR | worst 5% | SSIMULACRA2 | CPU s/min |", "|---|---|" + "---:|" * 8]
    rows = []
    for n in names:
        found = bench.rows_of(n, CONFIGS[n], clips, have)
        per = [[bench.bd_rate(base[c], r, m) for m in bench.METRICS] for c, r in found.items() if len(r) >= 3 and len(base.get(c, [])) >= 3]
        if per:
            m = [np.mean([x for x in column if x is not None] or [np.nan]) for column in zip(*per)]
            cpu = np.mean([x["cpu_per_min"] for r in found.values() for x in r])
            few = len(per) < len(clips) - 1  # stopped early, so not comparable
            rows.append(((few, np.nanmean(m)), f"| {describe(n)}{' (stopped early, few clips)' if few else ''} | `{n}` | {len(per)} | **{np.nanmean(m):+.1f}** | " + " | ".join(f"{x:+.1f}" for x in m) + f" | {cpu:.0f} |"))
    return lines + [r for _, r in sorted(rows)] + [""]


def main():
    out = ["# Every idea that was tried", "", "Made by `python bench/table.py`. Percent size **at equal quality**, so -10 means 10% fewer bytes and +10 means 10% more.",
           "\"Mean\" is over all five measures.", "",
           "Everything was chosen on the tuning clips. With this many tries the best numbers there are partly luck, so the held-out",
           "clips, which were used for no choice, are the ones to believe. A few clips each: differences of 1-2% mean little.", ""]
    av1 = [n for n in CONFIGS if not n.startswith(("h264", "gap", "plan")) and n != "p5_scm1"]; h264 = [n for n in CONFIGS if n.startswith(("h264", "vp9"))]
    for which, name in (("tune", "clips used for tuning"), ("hold", "held-out clips")):
        anchor = "long" if which == "tune" else "today"
        out += table(f"AV1 pictures, {name}, compared with `{anchor}`", anchor, [n for n in av1 if not n.startswith("vp9")], which)
        out += table(f"H.264 pictures, {name}, compared with `h264_today`", "h264_today", h264, which)
    venv = bench.WORK / "venv" / "Scripts" / "python.exe"
    venv = venv if venv.exists() else sys.executable
    for which, name in (("tune", "clips used for tuning"), ("hold", "held-out clips")):
        text = subprocess.run([str(venv), str(HERE / "voice.py"), "rank", "--set", which], capture_output=True, text=True).stdout
        out += [f"### Voice, {name}", "", "The word columns are the middle clip, not the average, because the speech recogniser sometimes gets stuck. They leave out",
                "`art`, where nobody speaks English. Differences of a few percent there mean nothing. `full` includes tones above 8 kHz.", "", "```", *[l for l in text.splitlines() if l.strip()], "```", ""]
    (HERE / "RESULTS.md").write_text("\n".join(out), "utf-8", newline="\n")
    print("\n".join(out[:12]))


main()
