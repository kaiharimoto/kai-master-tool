#!/usr/bin/env bash
# Where the desktop app's memory goes (docs/PERFORMANCE.md §2.7): the packaged app under Xvfb in one of kai's configurations
# (tools/configs/kai.json, seeded as the soaks seed it), with the JVM's Native Memory Tracking on. At each sample: the
# process as the system counts it (/proc: resident, anonymous resident, smaps_rollup), the JVM's own native memory by
# category (jcmd VM.native_memory summary), and the app's own minute line. What the JVM accounts for is NMT's committed
# total; anonymous memory beyond it is everything native that is not the JVM's (Skia, its surfaces and caches, decoded
# pictures, fonts, the C library's arenas, the drivers).
#
#   tools/perf/memory-linux.sh <out> <settled data folder> [entry id=kai-desk-idle] [samples in s="60 180"] [WxH=2560x1380]
#
# Needs :neue:createDistributable built and a data folder a first start filled (the pool downloaded): it is copied, never
# changed. Measuring only; nothing here is in the app. Linux draws in software, so its surfaces are the CPU's; Windows'
# Direct3D keeps some of them in the driver's memory instead.
set -u
out=$1; from=$2; id=${3:-kai-desk-idle}; samples=${4:-60 180}; size=${5:-2560x1380}
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
bin=${BIN:-$(ls "$repo"/app/neue/build/compose/binaries/main/app/*/bin/* | head -1)}
rm -rf "$out/data"; mkdir -p "$out"; cp -r "$from" "$out/data"
python3 "$repo/tools/configs/kai.py" seed --data "$out/data/neue-master-tool" --id "$id" >"$out/seed.txt" 2>&1 || { cat "$out/seed.txt"; exit 1; }
export XDG_DATA_HOME="$out/data"
export JAVA_TOOL_OPTIONS="-XX:NativeMemoryTracking=summary"
display=:$((80 + RANDOM % 9))
Xvfb "$display" -screen 0 "${size}x24" >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null || true' EXIT
sleep 1
DISPLAY=$display "$bin" >"$out/stdout.txt" 2>&1 &
app=$!
sleep 3
pid=$(pgrep -P "$app" java || echo "$app")
started=$(date +%s)
for at in $samples; do
  while [ $(( $(date +%s) - started )) -lt "$at" ]; do sleep 1; done
  {
    echo "== at ${at} s, pid $pid"
    grep -E '^(VmRSS|RssAnon|RssFile|RssShmem|Threads):' "/proc/$pid/status"
    cat "/proc/$pid/smaps_rollup" | grep -E '^(Rss|Pss|Private_Clean|Private_Dirty|Anonymous):'
    echo "-- the app's last minute line"
    grep 'memory heap' "$out/data/neue-master-tool/logs/neue.log" | tail -1
    echo "-- NMT"
    jcmd "$pid" VM.native_memory summary scale=MB | sed -n '/Total:/,$p' | grep -E 'Total|^-|committed=' | head -60
  } >"$out/at-${at}.txt" 2>&1
done
kill "$app" 2>/dev/null; sleep 2; kill -9 "$pid" 2>/dev/null || true
