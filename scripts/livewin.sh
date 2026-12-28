#!/bin/bash
# Build the image with tests/live/window.HC and tools/hccwin.c, and show it in a window (needs SDL2).
# Run after `cargo build`.
# HCC_HOME=DIR keeps the home folder in DIR instead of ~/.local/share/hcc/home; HCC_HOME= keeps nothing.
# scripts/livewin.sh --test runs scripts/live.py's checks instead of showing the window.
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
# The checks need no window, SDL2 or sound card.
[ "${1:-}" = --test ] || cc -O2 -Wall -Wextra tools/hccwin.c -o target/live/hccwin $(pkg-config --cflags --libs sdl2)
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
# Build the image again only if something it is made from changed.
stamp=target/live/stamp
key="$HCC $LINUX_TZ_SECS ${GKEY:-} $(realpath ../TempleOS)"
if [ ! -x target/live/image ] || [ "$(cat $stamp 2>/dev/null)" != "$key" ] ||
   [ -n "$(find "$HCC" scripts include tests/live ../TempleOS $([ "${GKEY:-}" = 1 ] && echo ../GKey) \
           -path '*/.git' -prune -o -newer $stamp -print -quit)" ]; then
  rm -f $stamp
  touch target/live/stamp.new  # before the build, to notice files changed during it
  scripts/imagerun.sh "$prog" -o target/live/image.new
  mv target/live/image.new target/live/image
  echo "$key" > target/live/key
  touch -r target/live/stamp.new target/live/key
  mv target/live/key $stamp
fi
if [ "${1:-}" = --test ]; then exec python3 scripts/live.py target/live/image; fi
# Start-up's output, and why the image ended if it does so by itself.
target/live/hccwin target/live/image > target/live/log || { tail -n 3 target/live/log; exit 1; }
