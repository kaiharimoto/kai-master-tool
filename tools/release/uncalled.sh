#!/usr/bin/env bash
# What of the Rust app nothing in it calls: ported and tested, and reached from no program. No lane sees that, for a lane asks the function.
#
#   tools/release/uncalled.sh > uncalled.txt
#
# The desk's program is built as a debug build is, without inlining, as the preview and as the app itself, and so is the Lounge's page. The
# linker drops what nothing leads to. Told are the functions of our crates that are in none of the three: about eleven hundred, most of them
# Android's, a value's name, or there for a test. Android's library is not built here, so what it alone calls is told too. A generic function
# is told only where a crate has made one of it. What was judged of them: docs/rust/handoff/uncalled.md. Ten minutes and 6 GB, on Linux.
set -euo pipefail
cd "$(dirname "$0")/../../rust"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_GUEST_OPT_LEVEL=0 LC_ALL=C
at="$(mktemp -d)"
trap 'rm -rf "$at"' EXIT

# The names in the file given, a crate's number taken out of them. `nm` ends badly at a library's own list of types, after all its names.
names() { { nm --defined-only -C "$1" 2>/dev/null || true; } | cut -d' ' -f3- | sed -E 's/\[[0-9a-f]{16}\]//g'; }
# The libraries of ours a build of the desk's program was made of.
ours() {
    cargo build --locked --message-format=json -p neue-app "$@" | python3 -I -c '
import json, sys
for line in sys.stdin:
    one = json.loads(line)
    if one.get("reason") == "compiler-artifact" and "/crates/" in one["manifest_path"]:
        print("\n".join(f for f in one["filenames"] if f.endswith(".rlib")))'
}

ours --features switched > "$at/switched"
names target/debug/neue-preview >> "$at/reached"
ours > "$at/preview"
names target/debug/neue-preview >> "$at/reached"
cargo rustc --locked --profile guest -p neue-guest --target-dir target/guest \
    --config 'target."cfg(all())".rustflags=["--cfg","guests_alone"]'
names target/guest/guest/neue-guest >> "$at/reached"
sort -u -o "$at/reached" "$at/reached"

sort -u "$at/switched" "$at/preview" | while read -r library; do names "$library"; done > "$at/ours"
[ "$(wc -l < "$at/ours")" -gt 100000 ] || { echo "uncalled: the libraries' names were not read" >&2; exit 1; }
grep -E '^<?neue_' "$at/ours" | grep -vE '\{closure|drop_glue|^<.* as |\{shim|\.o:$' | sort -u | comm -23 - "$at/reached"
