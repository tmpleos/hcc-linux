#!/bin/bash
# Regression for ../TempleOS/Adam: every MakeAdam.HC item (Make*.HC groups joined in their own
# order) through scripts/try.py, then the whole MakeAdam chain as one unit.
# usage: scripts/adamreg.sh [KEEP_DIR]   (run from the hcc repo root after `cargo build`)
set -u
cd "$(dirname "$0")/.."
A=../TempleOS/Adam
KEEP=${1:-$(mktemp -d)}; mkdir -p "$KEEP"
export STUBS=include/AdamFns.HH BASE= HDRS=$A/Gr/Gr.HH
# Files a Make*.HC includes, in order (headers come in through HDRS).
inc(){ grep -o '#include "[^"]*"' "$A/$1.HC" | sed 's/#include "//;s/"//;s/\.HC$//;s#^::/Adam/##' | grep -v '\.HH$'; }
r(){ printf '%-14s ' "$2"; SRC_DIR=$1 KEEP=$KEEP python3 scripts/try.py "$3" 2>&1 | tail -1; }
chain=()
for l in $(inc MakeAdam); do
  case $l in
    */Make*) d=${l%/*}; r "$A/$d" "$d" "$(inc "$l" | paste -sd+)"; for x in $(inc "$l"); do chain+=("$d/$x"); done;;
    *) r "$A" "$l" "$l"; chain+=("$l");;
  esac
done
r "$A" MakeAdam "$(IFS=+; echo "${chain[*]}")"
