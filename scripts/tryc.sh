#!/bin/sh
# Compile ../TempleOS/Compiler files (A+B+C joins them) with the compiler headers.
SRC_DIR=${COMPILER_DIR:-../TempleOS/Compiler} HDRS=${COMPILER_DIR:-../TempleOS/Compiler}/CompilerA.HH BASE= exec "$(dirname "$0")/try.py" "$@"
