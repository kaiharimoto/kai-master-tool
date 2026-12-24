#!/usr/bin/env bash
# emcc for the Lounge's page (docs/rust/LOUNGE-PAGE.md). Skia's ready-made archive leaves its JPEG code by Emscripten's own setjmp
# and Rust asks for WebAssembly's exceptions, which nothing here throws with (panic = abort); the two do not link together.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
args=()
for a in "$@"; do [ "$a" = "-fwasm-exceptions" ] || args+=("$a"); done
tag="${CARGO_TARGET_DIR:-$here/../../../rust/target}/lounge-tag.o"
mkdir -p "$(dirname "$tag")"
[ -f "$tag" ] || emcc -c "$here/tag.s" -o "$tag"
# Set to anything, each function keeps its name: which of ours a page over its limit holds.
[ -z "${LOUNGE_NAMES:-}" ] || args+=(--profiling-funcs)
exec emcc "${args[@]}" "$tag" -sSUPPORT_LONGJMP=emscripten
