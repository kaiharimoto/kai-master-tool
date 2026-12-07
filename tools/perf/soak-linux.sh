#!/usr/bin/env bash
# The memory soak on Linux (docs/PERFORMANCE.md §1): the desktop app under Xvfb, its resident and anonymous memory
# sampled every 10 s into <out>/samples.csv, read by tools/perf/soak_summary.py as memory-soak.yml's are.
#
#   tools/perf/soak-linux.sh <out> <minutes> <OPENGL|SOFTWARE> <normal|always> [rest|moving]
#
# Needs :neue:createDistributable built (app/neue/build/compose/binaries/main/app). A fresh data folder each run.
set -euo pipefail
out=$1; minutes=$2; api=$3; ambient=$4; motion=${5:-rest}
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
bin=$(ls "$repo"/app/neue/build/compose/binaries/main/app/*/bin/* | head -1)
mkdir -p "$out"
data=$(mktemp -d)
export XDG_DATA_HOME="$data"
export SKIKO_RENDER_API="$api"
opts=""
[ "$ambient" = "always" ] && opts="-Dneue.ambient=always"
export JAVA_TOOL_OPTIONS="${JAVA_TOOL_OPTIONS:-} $opts"
display=:$((90 + RANDOM % 9))
Xvfb "$display" -screen 0 1920x1080x24 >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null || true' EXIT
sleep 1
DISPLAY=$display "$bin" >"$out/stdout.txt" 2>&1 &
app=$!
echo "seconds,privateMb,workingSetMb" >"$out/samples.csv"
start=$(date +%s)
end=$((start + minutes * 60))
while [ "$(date +%s)" -lt "$end" ]; do
  # the launcher execs java; the JVM is the launcher's process or its child
  pid=$(pgrep -P "$app" java || echo "$app")
  [ -r "/proc/$pid/status" ] || { echo "the app ended" >&2; break; }
  anon=$(awk '/^RssAnon:/ {print int($2/1024)}' "/proc/$pid/status")
  rss=$(awk '/^VmRSS:/ {print int($2/1024)}' "/proc/$pid/status")
  echo "$(( $(date +%s) - start )),$anon,$rss" >>"$out/samples.csv"
  if [ "$motion" = "moving" ] && command -v xdotool >/dev/null; then
    for i in $(seq 1 100); do DISPLAY=$display xdotool mousemove $((400 + (i * 11) % 1100)) $((300 + (i * 7) % 500)); sleep 0.1; done
  else
    sleep 10
  fi
done
kill "$app" 2>/dev/null || true
sleep 2
cp "$data"/neue-master-tool/logs/*.log "$out/" 2>/dev/null || true
python3 "$repo/tools/perf/soak_summary.py" "$out" "linux $api ambient=$ambient motion=$motion minutes=$minutes"
