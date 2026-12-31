#!/usr/bin/env bash
# How long the Rust app's first start on somebody's folder takes on this machine's own disk (docs/rust/R8.md), with 1,000, 6,000 and
# 20,000 made-up files, nothing of them in memory. It says a table and holds nothing. Linux, a Mac or Windows (Git's bash), as somebody
# who may have the system forget what it read; where it does not, the table's third column is small and the copy is flattered.
#
#   tools/rewrite/first-start.sh [folder to make them in, the system's temporary one if none] [how many files]...
set -euo pipefail
here="$(cd "$(dirname "$0")/../.." && pwd)"
in="${1:-}"; if [ $# -gt 0 ]; then shift; fi
[ $# -gt 0 ] || set -- 1000 6000 20000
case "$(uname -s)" in
    MINGW* | MSYS*) windows=1; python=python; native() { cygpath -w "$1"; } ;;
    *) windows=; python=python3; native() { echo "$1"; } ;;
esac
cd "$here/rust"
bin="$(cargo test --locked --release -p neue-store --test first_start --no-run --message-format=json |
    "$python" -c 'import json,sys; print([e for l in sys.stdin for e in [json.loads(l).get("executable")] if e][-1])' | tr -d '\r')"
# Only a folder in the temporary one is ever opened as a person's (DataRoot::open_taken_at).
if [ -n "$in" ]; then mkdir -p "$in"; TMPDIR="$(cd "$in" && pwd -P)"; export TMPDIR TMP="$TMPDIR" TEMP="$TMPDIR"; fi
at="$(mktemp -d)"
trap 'rm -rf "${at:?}"' EXIT
forget() {
    if [ -n "$windows" ]; then powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(native "$here/tools/rewrite/forget.ps1")"
    elif [ "$(uname -s)" = Darwin ]; then sync; sudo -n purge
    elif [ "$(id -u)" = 0 ]; then sync; echo 3 >/proc/sys/vm/drop_caches
    else sync; echo 3 | sudo -n tee /proc/sys/vm/drop_caches >/dev/null; fi
}
echo "Made in \`$(native "$at")\`"
echo
echo "| System | Files | Copied at once | A small file read, ms | To the first copied, s | To the last copied, s | The library read, sums, waited for, s | The sums by themselves, s | The library opened, s | In all, s |"
echo "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
timed() {
    export NEUE_FIRST_AT_ONCE="$2"
    local files=$1 said
    NEUE_FIRST_START="$(native "$at/$files")"
    export NEUE_FIRST_FILES="$files" NEUE_FIRST_START
    said="$("$bin" --exact a_folder_is_made --ignored --nocapture)" || { echo "$said" >&2; exit 1; }
    echo "$said" | grep -oE '[0-9]+ files, [0-9]+ MB' >&2
    forget >&2 || echo "What was read is still in memory: these $files files were not read from the disk." >&2
    said="$("$bin" --exact the_first_start_is_timed --ignored --nocapture)" || { echo "$said" >&2; exit 1; }
    echo "$said" | grep -oE '\| [a-z]+ \| [0-9]+ \|.*'
    rm -rf "${at:?}/${files:?}" "${at:?}/${files:?}.look"
}
for files in "$@"; do
    # As the app does it, and then so many files at once, one kind after another on the same machine and back again: two machines of one
    # name differ by more than the kinds do, and a machine grows slower or quicker as it goes on.
    timed "$files" ''
    case "$files" in
        6000) for at_once in 1 2 4 8 8 4 2 1; do timed "$files" "$at_once"; done ;;
        20000) for at_once in 1 8 8 1; do timed "$files" "$at_once"; done ;;
    esac
done
