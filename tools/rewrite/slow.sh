#!/usr/bin/env bash
# The Rust app on a slow computer: one core, two gigabytes and no graphics card (docs/release/SLOW.md), kai's own window there, and
# the first opening on a year's library. Runs
# `neue-host`'s `slow` example, already built with --release, and holds what it says to rust/budgets.json.
#
#   cargo build --release --locked -p neue-host --example slow     (in rust/)
#   tools/rewrite/slow.sh [--measure]                              --measure says the numbers and holds nothing
set -euo pipefail
here=$(cd "$(dirname "$0")/../.." && pwd)
run=${NEUE_SLOW:-${CARGO_TARGET_DIR:-$here/rust/target}/release/examples/slow}
budgets=$here/rust/budgets.json
[ -x "$run" ] || { echo "Build it first: cargo build --release --locked -p neue-host --example slow" >&2; exit 2; }

# The memory limit is the system's, swap and all: past it the program is ended, and this fails.
limited() {
  if [ "$(id -u)" = 0 ] && [ -w /sys/fs/cgroup/memory/cgroup.procs ]; then
    local group=/sys/fs/cgroup/memory/neue-slow-$$
    mkdir "$group"
    echo $((2 * 1024 * 1024 * 1024)) > "$group/memory.limit_in_bytes"
    local ended=0
    ( echo "$BASHPID" > "$group/cgroup.procs"; exec taskset -c 0 "$run" "$@" ) || ended=$?
    rmdir "$group"
    return "$ended"
  fi
  sudo systemd-run --quiet --scope --uid="$(id -u)" -p MemoryMax=2G -p MemorySwapMax=0 taskset -c 0 "$run" "$@"
}

# Three times: the least of each is the machine's, and the rest is what else the machine was doing.
said=$(for _ in 1 2 3; do { limited; limited kais; limited year; } | jq -cs add; done | jq -cs 'reduce .[] as $one (.[0]; with_entries(.value = ([.value, $one[.key]] | min)))')
echo "$said" | jq .
[ "${1:-}" = --measure ] && exit 0

over=$(jq -r --argjson said "$said" '.slow | to_entries[] | select(($said[.key] // infinite) > .value)
  | "\(.key): \($said[.key]), and at most \(.value) is asked"' "$budgets")
if [ -n "$over" ]; then
  echo "Over its budget (rust/budgets.json):" >&2
  echo "$over" >&2
  exit 1
fi
echo "Within its budget."
