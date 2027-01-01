#!/usr/bin/env bash
# Students pay for every byte of these files, so they may only grow on purpose.
# The budget is the size on 2027-01-01 (5,784 bytes) plus 20%.
set -euo pipefail
cd "$(dirname "$0")/../.."

budget=6940
total=0
for file in web/app.js web/style.css web/sw.js; do
  bytes=$(gzip -9c < "$file" | wc -c)
  total=$((total + bytes))
  printf '%-14s %6d bytes\n' "$file" "$bytes"
done
printf '%-14s %6d bytes of %d allowed (gzip)\n' total "$total" "$budget"

if [ "$total" -gt "$budget" ]; then
  echo "::error::The website files are $((total - budget)) bytes over the budget. Make them smaller, or raise the budget in .github/scripts/web-size.sh and say why in the pull request."
  exit 1
fi
