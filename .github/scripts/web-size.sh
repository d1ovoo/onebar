#!/usr/bin/env bash
# Students pay for every byte of these files, so they may only grow on purpose.
# Measured as `onebar site` publishes them, for a library with one empty lesson.
set -euo pipefail
cd "$(dirname "$0")/../.."

baseline=5802 # bytes on 2027-01-01
budget=6960 # 20% more, rounded

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
lesson=$work/lessons/test/a
mkdir -p "$lesson"
touch "$lesson/lesson.mp4"
cat > "$lesson/lesson.json" <<'JSON'
{"id": "a", "source": "test", "title": "A", "subject": "Maths", "source_url": "https://example.org/a",
 "licence": "CC BY 4.0", "licence_url": "https://example.org/by", "attribution": "By A", "position": 0,
 "files": [{"name": "lesson.mp4", "mime": "video/mp4", "bytes": 0}],
 "original_bytes": 0, "duration_s": 60, "captions": false, "work_s": 0}
JSON
cargo run --quiet -- site --library "$work/lessons" --out "$work/site"

total=0
for file in app.js style.css sw.js; do
  bytes=$(gzip -9c < "$work/site/$file" | wc -c)
  total=$((total + bytes))
  printf '%-10s %6d bytes\n' "$file" "$bytes"
done
printf '%-10s %6d bytes of %d allowed (gzip -9, baseline %d)\n' total "$total" "$budget" "$baseline"

if [ "$total" -gt "$budget" ]; then
  echo "::error::The published website files are $((total - budget)) bytes over the budget. Make them smaller, or raise the budget in .github/scripts/web-size.sh and say why in the pull request."
  exit 1
fi
