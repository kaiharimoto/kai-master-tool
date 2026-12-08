#!/usr/bin/env bash
# How long the desktop app takes to open, and what wakes it at rest (docs/PERFORMANCE.md §2.2, §2.5): the packaged app under
# Xvfb, on a data folder of its own that the first start fills (the pool downloaded) and then settles (no art library
# download, the setup steps seen, as a used install is). Each start is timed by the app's own log lines ("first frame
# drawn", "the pool on screen"); the last is left a minute and a quarter to rest, then every thread's wake-ups (voluntary
# context switches) are counted over [rest] seconds from /proc.
#
#   tools/perf/starts-linux.sh <out> [starts=3] [rest seconds=60] [extra JVM options]
#
# Needs :neue:createDistributable built (app/neue/build/compose/binaries/main/app). BIN=<launcher> runs another one (the
# app's jars on a full JDK, to try JVM options the packaged runtime lacks, such as a class-data archive).
set -u
out=$1; starts=${2:-3}; rest=${3:-60}; extra=${4:-}
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
bin=${BIN:-$(ls "$repo"/app/neue/build/compose/binaries/main/app/*/bin/* | head -1)}
mkdir -p "$out/data"
export XDG_DATA_HOME="$out/data"
export JAVA_TOOL_OPTIONS="${JAVA_TOOL_OPTIONS:-} $extra"
log="$out/data/neue-master-tool/logs/neue.log"
display=:$((90 + RANDOM % 9))
Xvfb "$display" -screen 0 1920x1080x24 >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null || true' EXIT
sleep 1

settle() {
  python3 - "$out/data" <<'PY'
import sqlite3, json, sys, glob
db = glob.glob(sys.argv[1] + "/neue-master-tool/*.db")[0]
c = sqlite3.connect(db)
row = c.execute("SELECT prefValue FROM preferenceEntity WHERE prefKey='neue.ui'").fetchone()
p = json.loads(row[0]) if row else {}
p["hdArt"] = False
p["start"] = {"seen": "99.0.0", "done": []}
c.execute("INSERT OR REPLACE INTO preferenceEntity(prefKey, prefValue) VALUES ('neue.ui', ?)", (json.dumps(p),))
c.commit()
PY
}

threads() {
  for t in /proc/$1/task/*; do
    printf "%s\t%s\n" "$(cat "$t/comm" 2>/dev/null)" "$(awk '/^voluntary_ctxt_switches/ {print $2}' "$t/status" 2>/dev/null)"
  done
}

fresh=0; [ -f "$log" ] || fresh=1
for run in $(seq 1 "$starts"); do
  mkdir -p "$(dirname "$log")"; echo "== start $run" >>"$log"
  DISPLAY=$display "$bin" >"$out/stdout-$run.txt" 2>&1 &
  app=$!
  for i in $(seq 1 1200); do
    sed -n "/== start $run\$/,\$p" "$log" | grep -q "pool on screen" && sed -n "/== start $run\$/,\$p" "$log" | grep -q "first frame drawn" && break
    sleep 0.25
  done
  sleep 2
  pid=$(pgrep -P "$app" java || echo "$app")
  if [ "$run" = "$starts" ]; then
    sleep 75
    threads "$pid" >"$out/threads-before.tsv"
    cpu0=$(awk '{print $14 + $15}' "/proc/$pid/stat")
    sleep "$rest"
    threads "$pid" >"$out/threads-after.tsv"
    cpu1=$(awk '{print $14 + $15}' "/proc/$pid/stat")
    echo "processor time over $rest s at rest: $(( (cpu1 - cpu0) * 10 )) ms" >"$out/rest.txt"
  fi
  kill "$pid" 2>/dev/null; sleep 4; kill -9 "$pid" 2>/dev/null; sleep 1
  if [ "$fresh" = 1 ] && [ "$run" = 1 ]; then settle; fi
done

grep -E "== start|first frame drawn|pool on screen|frames in the last minute" "$log" | sed 's/^.*  //'
[ -f "$out/rest.txt" ] && python3 - "$out" <<'PY'
import sys, collections
out = sys.argv[1]
def load(name):
    d = collections.Counter()
    for line in open(f"{out}/{name}"):
        name_, _, n = line.rstrip("\n").partition("\t")
        if n.strip(): d[name_] += int(n)
    return d
a, b = load("threads-before.tsv"), load("threads-after.tsv")
rows = sorted(((b[k] - a[k], k) for k in b if k in a and b[k] > a[k]), reverse=True)
print(f"wake-ups at rest: {sum(r[0] for r in rows)} (threads that lived through the window)")
for n, k in rows[:15]: print(f"  {n:6d}  {k}")
print(open(f"{out}/rest.txt").read().strip())
PY
