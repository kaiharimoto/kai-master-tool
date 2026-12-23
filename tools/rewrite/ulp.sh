#!/bin/bash
# Every parity lane again, or the lanes named, on another system's maths library: a small library loaded first moves one
# inexact result in five of ln, exp, pow, sin and their kind by its last digit, as another Linux, Windows or a Mac may.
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
LD_PRELOAD="$O/libulp.so" ./target/debug/xtask parity ${1:+--lane "$1"}
