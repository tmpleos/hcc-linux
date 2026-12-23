#!/bin/bash
# Build the image with tests/live/window.HC and tools/hccwin.c, and show it in a window (needs SDL2).
# Run after `cargo build`.
# GKEY=1 loads the German layout of https://github.com/Rion96/GKey, cloned to ../GKey.
set -eu
cd "$(dirname "$0")/.."
mkdir -p target/live
# The newer of the two builds; `cargo build --release` makes the image about ten times faster.
if [ -z "${HCC:-}" ]; then
  HCC=$(ls -t target/release/hcc target/debug/hcc 2>/dev/null | head -1)
  [ -n "$HCC" ] || { echo "livewin: run cargo build first"; exit 1; }
fi
export HCC=$(realpath "$HCC")
cc -O2 -Wall -Wextra tools/hccwin.c -o target/live/hccwin $(pkg-config --cflags --libs sdl2)
tz=$(( $(date -d "$(date -u '+%F %T')" +%s) - $(date -u -d "$(date -u '+%F %T')" +%s) )) # UTC minus local time
export LINUX_TZ_SECS=$((-tz))
prog=tests/live/window.HC
if [ "${GKEY:-}" = 1 ]; then
  plugin=$(realpath ../GKey/HomeKeyPlugIns.HC)
  cat > target/live/keyplugins.HC <<END
//The plug-in overwrites the scan decode tables, which are in the read-only code: mprotect() them.
LinuxSyscall(10,NORMAL_KEY_SCAN_DECODE_TABLE&~0xFFF,0x2000,7);
LinuxCopyFile("$plugin","B:/Home/HomeKeyPlugIns.HC");
END
  prog=target/live/window.HC
  sed '/^\/\/@KEYPLUGINS@/r target/live/keyplugins.HC' tests/live/window.HC > "$prog"
fi
scripts/imagerun.sh "$prog" -o target/live/image
exec target/live/hccwin target/live/image
