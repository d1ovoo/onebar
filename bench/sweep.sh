#!/bin/bash
# Runs configurations one after the other at low priority: bash bench/sweep.sh LOGNAME NAME [NAME...]
cd "$(dirname "$0")/.." || exit 1
mkdir -p target/bench/log; log=target/bench/log/$1.txt; shift
for n in "$@"; do nice -n 10 python bench/bench.py run "$n" --jobs 6 ${SET:+--set $SET} 2>&1 | grep -E "FAILED|failed" ; done > "$log" 2>&1
python bench/bench.py rank "$@" --anchor ${ANCHOR:-long} ${SET:+--set $SET} >> "$log" 2>&1
echo DONE >> "$log"; cat "$log"
