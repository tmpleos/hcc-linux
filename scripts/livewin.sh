#!/bin/bash
# Build the image with tests/live/window.HC and tools/hccwin.c, and show it in a window (needs SDL2).
# Run after `cargo build`.
set -eu
cd "$(dirname "$0")/.."
mkdir -p target/live
cc -O2 -Wall -Wextra tools/hccwin.c -o target/live/hccwin $(pkg-config --cflags --libs sdl2)
scripts/imagerun.sh tests/live/window.HC -o target/live/image
exec target/live/hccwin target/live/image
