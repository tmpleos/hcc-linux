#!/bin/bash
# Regression for ../TempleOS/Kernel and ../TempleOS/Compiler: every Kernel, Mem and SerialDev file
# on its own, BlkDev joined in MakeBlkDev.HC order, Compiler joined in Compiler.PRJ order.
# usage: scripts/kernelreg.sh   (run after `cargo build`; every line should end in OK)
set -u
cd "$(dirname "$0")/.."
K=../TempleOS/Kernel
inc(){ grep -o '#include "[^"]*"' "$1" | sed 's/#include "//;s/"//'; }
for f in $(cd $K && ls *.HC Mem/*.HC SerialDev/*.HC | grep -v Make | sed 's/\.HC$//'); do
  python3 scripts/try.py "$f" 2>&1 | tail -1
done
printf 'BlkDev   '; SRC_DIR=$K/BlkDev python3 scripts/try.py "$(inc $K/BlkDev/MakeBlkDev.HC | paste -sd+)" 2>&1 | tail -1
printf 'Compiler '; scripts/tryc.sh "$(inc ../TempleOS/Compiler/Compiler.PRJ | grep -v '/\|\.HH' | paste -sd+)" 2>&1 | tail -1
