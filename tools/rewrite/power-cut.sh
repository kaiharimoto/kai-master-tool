#!/usr/bin/env bash
# The move of a person's data in a power cut (docs/rust/R8.md): the first start and the way back are run under strace on a made-up
# folder, every disk a cut could have left after each of their calls is made by hand (tools/rewrite/power_cut.py), and the app is
# started on each. Linux only, with strace, and as root: a disk that fills is a small one made for it. Everything in it is made up; nobody's own folder is ever read.
#
#   tools/rewrite/power-cut.sh <empty folder> [home kind: plain, hot, wal, or a folder Kotlin wrote]
#
# <folder>/first and /back hold states.tsv (each disk, and what made it), went.tsv (and what became of it) and rules.txt (names
# given before the bytes were on the disk). It fails where anything was lost, stopped or left half made.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
[ $# -ge 1 ] && [ -z "$(ls -A "$1" 2>/dev/null)" ] || { sed -n '2,11p' "$0"; exit 2; }
[ "$(id -u)" = 0 ] || { echo "power-cut: only root can make a small disk" >&2; exit 1; }
command -v strace >/dev/null || { echo "power-cut: strace is not here" >&2; exit 1; }
mkdir -p "$1"
at="$(cd "$1" && pwd -P)"
kind="${2:-plain}"
few=(); [ -d "$kind" ] && few=(--few)
cd "$root/rust"
bin="$(cargo test -p neue-store --test power_cut --no-run --message-format=json 2>"$at/cargo.txt" |
    python3 -c 'import json,sys; print([e for l in sys.stdin for e in [json.loads(l).get("executable")] if e][-1])')" ||
    { tail -n 60 "$at/cargo.txt" >&2; echo "power-cut: the program that is cut was not built" >&2; exit 1; }
# Only a folder in the temporary one is ever opened as a person's (DataRoot::open_taken_at).
mkdir -p "$at/tmp"; export TMPDIR="$at/tmp"
run() { "$bin" --exact "$1" >"$at/said.txt" 2>&1 || { cat "$at/said.txt" >&2; exit 1; }; }
work="$at/tmp/data"
if [ -d "$kind" ]; then cp -a "$kind" "$work"; else mkdir "$work"; NEUE_CUT="$work" NEUE_CUT_HOME="$kind" run a_home; fi
mkdir "$at/first" "$at/back"
cp -a "$work" "$at/first/home"; cp -a "$work" "$at/back/home"
wrong=0
started() {
    NEUE_CUT="$1" NEUE_CUT_KIND=$2 run every_disk_is_started
    cut -f5 "$1/went.tsv" | sed 's/ at backups.*//' | sort | uniq -c | sort -rn
    # By one program reading the file to its end: in a pipe that ends at the first match the count of what was lost would be lost too.
    [ "$(awk -F'\t' '$5 ~ /^(LOST|STOPPED|LEFT)/ {n++} END {print n + 0}' "$1/went.tsv")" = 0 ] || wrong=1
    [ "$(wc -l <"$1/went.tsv")" = "$(wc -l <"$1/states.tsv")" ] || { echo "power-cut: not every disk was started" >&2; wrong=1; }
}
for step in first back; do
    if [ $step = back ]; then NEUE_CUT_STEP=ask NEUE_CUT="$work" run one_step; fi
    cp -a "$work" "$at/$step/was"
    NEUE_CUT_STEP=$step NEUE_CUT="$work" strace -f -y -xx -s 99999999 -o "$at/$step/trace" -e signal=none \
        -e trace=openat,open,creat,close,read,write,pwrite64,ftruncate,fallocate,lseek,fsync,fdatasync,copy_file_range,sendfile,rename,renameat,renameat2,unlink,unlinkat,rmdir,mkdir,mkdirat,writev,pwritev,pwritev2,link,linkat,symlink,symlinkat,truncate \
        "$bin" --exact one_step >"$at/said.txt" 2>&1 || { cat "$at/said.txt" >&2; exit 1; }
    cp -a "$work" "$at/$step/is"
    echo -n "$step: "
    python3 "$root/tools/rewrite/power_cut.py" "$at/$step/trace" "$at/$step/was" "$work" "$at/$step" "${few[@]}"
    started "$at/$step" $step
    # A disk that fills: a small one of its own, a page larger each time until the step has room, and room again at the next start.
    full="$at/$step-full"
    mkdir -p "$full/left"
    for which in was is home; do cp -a "$at/$step/$which" "$full/$which"; done
    pages=$(($(find "$at/$step/was" -type f -size +0 -printf '%s\n' | awk '{n += int(($1 + 4095) / 4096)} END {print n}') + 1))
    code=1; n=0
    while [ $code != 0 ]; do
        n=$((n + 1))
        rm -rf "${work:?}"; mkdir "$work"
        mount -t tmpfs -o size=$(((pages + n) * 4096)) none "$work"
        cp -a "$at/$step/was/." "$work/"
        code=0
        NEUE_CUT_STEP=$step NEUE_CUT="$work" "$bin" --exact one_step --nocapture >"$at/said.txt" 2>&1 || code=$?
        cp -a "$work" "$full/left/$n"
        umount "$work"
    done
    rm -rf "${work:?}"; cp -a "$at/$step/is" "$work"
    echo -n "$step, a full disk: "
    python3 "$root/tools/rewrite/power_cut.py" --left "$full"
    started "$full" $step
done
exit $wrong
