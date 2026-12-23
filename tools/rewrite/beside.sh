#!/bin/bash
# A Kotlin file and its Rust port one after the other, without comments and imports, at a git ref:
#   beside.sh <ref> <kotlin dir> <rust dir> <Name:name>...
# Send long output to a file and read it in parts.
strip() { sed -E '/^import |^package |^use |^ *\/\/\/|^ *\/\/ |^ *\/\/!|^ *\* |^ *\*$|^ *\/\*\*|^ *\*\/|^$|^ *#\[must_use\]/d'; }
R=$1; K=$2; D=$3; shift 3
for p in "$@"; do
  echo "=== ${p%%:*}.kt"; git show "$R:$K/${p%%:*}.kt" | strip
  echo "=== ${p##*:}.rs"; git show "$R:$D/${p##*:}.rs" | sed '/^#\[cfg(test)\]/,$d' | strip
done
