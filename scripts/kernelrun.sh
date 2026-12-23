#!/bin/bash
# Run real TempleOS Kernel code on Linux: the hardware-free Kernel files (tasks, jobs, messages
# and the scheduler, heap, strings, printing, math, dates, hashing, queues and FIFOs, compression,
# sorting, kernel globals, fonts), compiled by hcc together with include/LinuxBoot.HC (the heap,
# task and table setup from TempleOS's boot) and your program, as one executable.
#
# usage: scripts/kernelrun.sh PROG.HC [-o OUT]   build PROG with the Kernel files and run it
#        scripts/kernelrun.sh --test             run tests/kernel/*.HC, compare with *.expected
# Run from anywhere after `cargo build`; needs ../TempleOS next to the hcc repo.
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
K=$ROOT/../TempleOS/Kernel
HCC=${HCC:-$ROOT/target/debug/hcc}
# In Kernel.PRJ order. The last one is compiled by try.py; the rest form its base chain.
CHAIN="KMathA KUtils KExts StrA KGlbls KMathB Sched Mem/MemPag Mem/BlkPool Mem/MemPhysical Mem/MAllocFree Mem/HeapCtrl Mem/PageTables FontStd FontCyrillic StrB KHashA KDataTypes Compress KHashB KLoad KDate StrPrint StrScan KDefine Display KMisc KInts KDbg PCIBIOS KeyDev KExcept SerialDev/Mouse SerialDev/Keyboard SerialDev/Message QSort KTask Job MultiProc EdLite FunSeg"
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT

last=${CHAIN##* }
(cd "$ROOT" && BASE="${CHAIN% *}" KEEP=$W python3 scripts/try.py "$last" | grep -q " OK$") \
  || { echo "kernelrun: the Kernel chain does not compile:"; (cd "$ROOT" && BASE="${CHAIN% *}" KEEP=$W python3 scripts/try.py "$last"); exit 1; }

# build PROG OUT: Kernel chain + LinuxBoot.HC + PROG -> OUT
build() {
  cat "$W/t_$last.HC" "$ROOT/include/LinuxBoot.HC" "$1" > "$W/prog.HC"
  "$HCC" build "$W/prog.HC" -o "$2" -i "$K/KernelA.HH" -i "$K/KernelB.HH" -i "$K/KernelC.HH" \
    -i "$W/kf_$last.HH" 2>&1 | grep -v ': note: '
  return "${PIPESTATUS[0]}"
}

if [ "${1:-}" = --test ]; then
  fail=0
  for t in "$ROOT"/tests/kernel/*.HC; do
    n=$(basename "$t" .HC)
    if ! build "$t" "$W/$n"; then
      echo "$n FAIL (build)"; fail=1; continue
    fi
    if timeout 10 "$W/$n" > "$W/$n.out" 2>&1 && cmp -s "$W/$n.out" "${t%.HC}.expected"; then
      echo "$n OK"
    else
      echo "$n FAIL"; diff "${t%.HC}.expected" "$W/$n.out" | head -20; fail=1
    fi
  done
  exit $fail
fi

[ $# -ge 1 ] || { sed -n '2,8p' "$0"; exit 1; }
prog=$1; shift
if [ "${1:-}" = -o ]; then
  build "$prog" "$2"
else
  build "$prog" "$W/a.out" && "$W/a.out"
fi
