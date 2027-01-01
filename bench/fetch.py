"""Downloads the extra test videos from Wikimedia Commons, with maker and licence next to each one.
Only licences that allow changes are accepted. `python bench/fetch.py`"""
import json, re, subprocess, time
from pathlib import Path
import requests

ROOT = Path(__file__).resolve().parent.parent
AGENT = "lesson-video-benchmark/1.0 (python-requests)"
# name: (title on Commons, subject, first second, seconds). Long videos are only downloaded in part.
WANTED = {
    "blockchain_lecture": ("Abuse on the blockchain – Guest lecture at Stanford University by Molly White (2022).webm", "Computing", 600, 240),
    "piano_lesson": ("Henle Tutorial, Beethoven- Piano Sonata op. 13 “Pathétique”, Tutorial on the Technique.webm", "Music", 180, 180),
    "inkscape_screen": ("Inkscape- making a biohazard symbol.webm", "Computing", 0, 531),
    "kettlebell": ("Kettlebell Juggling and Other Kettlebell Exercises.webm", "Physical Education", 20, 100),
    "blender_screen": ("Module 3 Lesson 1 Screencast v2.webm", "Computing", 0, 193),
    "active_learner": ("The Voice of the Active Learner by Blackboard and JESS3.webm", "Citizenship", 0, 137),
}
S = requests.Session(); S.headers["User-Agent"] = AGENT


def main():
    for name, (title, subject, start, seconds) in WANTED.items():
        folder = ROOT / "samples" / "real" / name
        if (folder / "source.json").exists():
            continue
        r = S.get("https://commons.wikimedia.org/w/api.php", timeout=60, params=dict(
            action="query", format="json", titles="File:" + title, prop="videoinfo", viprop="url|extmetadata",
            viextmetadatafilter="LicenseShortName|LicenseUrl|Artist|Credit"))
        r.raise_for_status()
        v = next(iter(r.json()["query"]["pages"].values()))["videoinfo"][0]
        text = lambda k: re.sub(r"\s+", " ", re.sub("<[^>]+>", " ", str(v["extmetadata"].get(k, {}).get("value", "")))).strip()
        licence = text("LicenseShortName")
        if not re.match(r"(CC BY(-SA)? [\d.]+|CC0|Public domain)", licence) or "ND" in licence:
            print("refused", name, licence); continue
        folder.mkdir(parents=True, exist_ok=True)
        subprocess.run(["ffmpeg", "-v", "fatal", "-y", "-user_agent", AGENT, "-ss", str(start), "-t", str(seconds), "-i", v["url"],
                        "-map", "0:V:0", "-map", "0:a:0?", "-c", "copy", str(folder / "source.webm")], check=True)
        (folder / "source.json").write_text(json.dumps({
            "title": title.rsplit(".", 1)[0], "subject": subject, "author": text("Artist"), "licence": licence, "licence_url": text("LicenseUrl"),
            "source_url": v["descriptionurl"], "credit": text("Credit"), "part": f"{seconds} seconds from second {start}"}, indent=1, ensure_ascii=False), "utf-8")
        print(name, licence, round((folder / "source.webm").stat().st_size / 1e6), "MB", flush=True)
        time.sleep(30)


if __name__ == "__main__":
    main()
