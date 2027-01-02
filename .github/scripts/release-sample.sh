#!/usr/bin/env bash
set -euo pipefail

onebar=$1
dist=$2
name=onebar-sample
title='Counting with arrays'
creator='onebar contributors'
licence='CC0 1.0'
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
lesson=$work/source/counting
mkdir -p "$lesson" "$dist"

cat > "$lesson/source.json" <<JSON
{"title":"$title","subject":"Maths","years":["3"],"unit":"Multiplication","author":"$creator",
 "licence":"$licence","licence_url":"https://creativecommons.org/publicdomain/zero/1.0/",
 "source_url":"https://github.com/d1ovoo/onebar"}
JSON
ffmpeg -hide_banner -loglevel error -f lavfi -i color=c=0x14286e:s=640x360:r=15:d=5 \
  -vf "drawbox=x=200:y=80:w=240:h=180:color=white:t=fill,drawgrid=x=200:y=80:w=60:h=60:t=2:c=0x14286e,drawtext=fontfile=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf:text='3 rows of 4 make 12':fontcolor=white:fontsize=30:x=(w-tw)/2:y=288" \
  -c:v libx264 "$lesson/source.mp4"

"$onebar" folder "$work/source" --library "$work/lessons" --jobs 1 --av1-preset 10 --fixed-crf
"$onebar" pack --library "$work/lessons" --out "$work/packs" --unit Multiplication --video h264 --name "$name"
pack=$work/packs/$name
zim=$work/$name.zim
python3 export/zim.py "$pack" "$zim" --title "$title" --creator "$creator" --licence "$licence"

python3 - "$pack" "$zim" "$title" "$creator" "$licence" <<'PY'
import pathlib
import subprocess
import sys
import zipfile

from libzim.reader import Archive

pack, zim = map(pathlib.Path, sys.argv[1:3])
title, creator, licence = sys.argv[3:]
archive = Archive(zim)
assert archive.check(), "ZIM checksum failed"
main = archive.main_entry.get_item()
assert main.path == "index.html" and main.mimetype == "text/html"
assert archive.entry_count > 1
print(f"Verified ZIM checksum, main entry {main.path}, {archive.entry_count} entries")
for key, expected in {"Title": title, "Creator": creator, "License": licence}.items():
    assert archive.get_metadata(key).decode("utf-8") == expected
    print(f"{key}: {expected}")
illustration = archive.get_illustration_item(48)
assert illustration.mimetype == "image/png" and bytes(illustration.content).startswith(b"\x89PNG\r\n\x1a\n")
print("Verified 48 px PNG illustration")

pages = sorted(pack.rglob("*.html"))
videos = list(pack.rglob("*.mp4"))
assert len(list((pack / "l").glob("*.html"))) == len(videos) == 1
for file in pages + videos:
    path = file.relative_to(pack).as_posix()
    item = archive.get_entry_by_path(path).get_item()
    assert item.mimetype == {".html": "text/html", ".mp4": "video/mp4"}[file.suffix]
    assert bytes(item.content) == file.read_bytes(), path
codec = subprocess.check_output(
    ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=codec_name",
     "-of", "default=nw=1:nk=1", str(videos[0])], text=True,
).strip()
assert codec == "h264", codec
print(f"Verified byte-for-byte readback of {len(pages)} HTML pages and one {codec} MP4")

with zipfile.ZipFile(pack.with_suffix(".zip")) as zipped:
    assert zipped.testzip() is None
    for file in pages + videos:
        assert zipped.read(f"{pack.name}/{file.relative_to(pack).as_posix()}") == file.read_bytes()
print("Verified sample ZIP integrity and matching HTML and MP4 contents")
PY

cp "$work/packs/$name.zip" "$zim" "$dist/"
