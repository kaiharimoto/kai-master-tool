#!/usr/bin/env bash
# A power cut while many files are flushed together (B1239, docs/rust/R8.md): a first sync received, a later one and a restore, of the
# Rust app and of Kotlin's, taken down by strace, and the app started and synced again on the disks a cut could leave
# (power_cut_batch.py, which says what is asked of each). Linux, as root, with strace and a JDK. Everything in it is made up; nobody's own folder is ever read.
#
#   tools/rewrite/power-cut-batch.sh <empty folder> [--apps rust,kotlin] [--scenes first,again,restore,back] [--most 400] [--mixed 4] [--seed 1]
#
# With --built <folder> first, what `fortnight.sh <folder> --build` made is taken and nothing is built. In memory (/dev/shm) it is
# much sooner done: nothing here waits for a real disk. It fails where anything is lost.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
[ $# -ge 1 ] && [ -z "$(ls -A "$1" 2>/dev/null)" ] || { sed -n '2,10p' "$0"; exit 2; }
[ "$(id -u)" = 0 ] || { echo "power-cut-batch: only root can give each worker a folder of its own at one place" >&2; exit 1; }
command -v strace >/dev/null || { echo "power-cut-batch: strace is not here" >&2; exit 1; }
mkdir -p "$1"
at="$(cd "$1" && pwd -P)"; shift
for name in ANDROID_HOME ANDROID_SDK_ROOT ANDROID_NDK_HOME ANDROID_NDK_ROOT; do
    [ -z "${!name:-}" ] || { echo "power-cut-batch: $name is set, so Gradle would use that SDK. Without it: env -u $name $0 ..." >&2; exit 1; }
done
if [ "${1:-}" = "--built" ]; then built="$(cd "$2" && pwd -P)"; shift 2
else built="$at/built"; "$root/tools/rewrite/fortnight.sh" "$built" --build; fi
rust="$(cat "$built/rust")"
python3 "$root/tools/rewrite/power_cut_batch.py" "$at/cut" --home "$built/kotlin/home-plain" --classpath "$built/classpath" --rust "$rust" "$@"
