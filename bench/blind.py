"""Makes a local page to compare the old and the new files without knowing which is which.

  python bench/blind.py OLD_FOLDER NEW_FOLDER [--file small.mp4]
Then open out/blind/small/index.html (or lesson/index.html) in Chrome or Edge. Nothing leaves this computer.
The preview inside the Claude app plays no videos from the disk. For that: python bench/serve.py out/blind 8770
"""
import argparse, base64, json, random, shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAGE = Path(__file__).with_name("blind.html")
# Lesson folder, second where it starts, what to watch for. Never a multiple of 30: the old files are at their best there.
PICTURES = [("adaptive_teaching", 97, "the drawn lines and the text"), ("log_plots", 157, "small numbers and lines on the slides"),
            ("sem_lecture", 337, "the teacher's face and the handwriting"), ("chemistry_practical", 77, "the liquid and the hands"),
            ("maths_architecture", 82, "the hand and the fine drawing"), ("art_perspective", 35, "the paper and the hands"),
            ("kettlebell", 47, "the moving body, the water and the colours"), ("blender_screen", 52, "the faint grid on the floor and the small menus")]
VOICE = [("adaptive_teaching", 32), ("log_plots", 62), ("sem_lecture", 122), ("chemistry_practical", 32), ("maths_architecture", 42), ("blockchain_lecture", 62)]


def main():
    p = argparse.ArgumentParser(); p.add_argument("old", type=Path); p.add_argument("new", type=Path); p.add_argument("--file", default="small.mp4")
    a = p.parse_args(); rng = random.SystemRandom()
    OUT = ROOT / "out" / "blind" / Path(a.file).stem
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    names, tests, key = {}, [], []

    def copy(folder, lesson):
        if (folder, lesson) not in names:
            names[folder, lesson] = f"{rng.getrandbits(40):010x}.mp4"
            shutil.copy(folder / lesson / a.file, OUT / names[folder, lesson])
        return names[folder, lesson]

    for kind, items in (("picture", PICTURES), ("voice", VOICE)):
        for lesson, start, *look in items:
            if not ((a.old / lesson / a.file).exists() and (a.new / lesson / a.file).exists()):
                continue
            pair = [("old", copy(a.old, lesson)), ("new", copy(a.new, lesson))]; rng.shuffle(pair)
            tests.append({"kind": kind, "start": start, "look": look[0] if look else "", "files": [f for _, f in pair]}); key.append([w for w, _ in pair])
    sizes = {w: sum((folder / l / a.file).stat().st_size for l in {t[0] for t in PICTURES + VOICE} if (a.old / l / a.file).exists() and (a.new / l / a.file).exists()) for w, folder in (("old", a.old), ("new", a.new))}
    page = PAGE.read_text("utf-8").replace("/*TESTS*/null", json.dumps(tests))
    page = page.replace("/*KEY*/null", json.dumps(base64.b64encode(json.dumps({"key": key, "sizes": sizes}).encode()).decode()))
    (OUT / "index.html").write_text(page, "utf-8")
    print(f"{len(tests)} comparisons in {OUT / 'index.html'}")


if __name__ == "__main__":
    main()
