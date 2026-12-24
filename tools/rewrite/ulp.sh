#!/bin/bash
# Every parity lane again, or the lanes named, on another system's maths library: a small library loaded first moves an
# inexact result of ln, exp, pow, sin and their kind by its last digit, as another Linux, Windows or a Mac may. It is run twice
# at once: with every such result moved, and with one in five, since numbers moved together can hide one another.
# A lane that differs here holds such a number as text or as bits. Hold it `near` instead (docs/rust/R4.md).
# Linux with a C compiler only. Run from anywhere in the repository, once `cargo xtask` has been built.
#   tools/rewrite/ulp.sh [lane,lane...]
set -eu
W=$(git rev-parse --show-toplevel)
O=${TMPDIR:-/tmp}/rewrite-ulp
mkdir -p "$O"
cc -O1 -fno-builtin -shared -fPIC -o "$O/libulp.so" "$W/tools/rewrite/ulp.c" -ldl -lm
cd "$W/rust"
cargo build -q --locked -p xtask
# The one just built, wherever that is: an old one under target/ would answer for code that is gone.
X=${CARGO_TARGET_DIR:-target}/debug/xtask
ULP_EVERY=1 LD_PRELOAD="$O/libulp.so" "$X" parity ${1:+--lane "$1"} > "$O/every.log" 2>&1 & every=$!
ULP_EVERY=5 LD_PRELOAD="$O/libulp.so" "$X" parity ${1:+--lane "$1"} > "$O/fifth.log" 2>&1 & fifth=$!
bad=0
wait $every || bad=1
wait $fifth || bad=1
echo "== every result moved"; cat "$O/every.log"
echo "== one in five moved"; cat "$O/fifth.log"
exit $bad
