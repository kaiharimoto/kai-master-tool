#!/usr/bin/env bash
# The orchestrator's watcher (docs/harness/PLAN.md, item 7), kept in the repository so a container restart cannot take it.
#
#   tools/harness/watch.sh STATE_FILE BRANCH...
#   tools/harness/watch.sh /tmp/watch.state claude/perf claude/operator-loop claude/neue-ui claude/harness
#
# Every 60 s (WATCH_EVERY) it asks GitHub, through `gh api`, for each branch's head and its finished runs, and prints one
# line for each new thing, never the same line twice:
#
#   BRANCH <b> -> <sha8> <subject>
#   CI <b>: <workflow> <conclusion> <sha8> (run <id>)
#
# STATE_FILE keeps what was printed, so a restarted watcher goes on where it stopped. On its first round with an empty
# STATE_FILE it prints each head and keeps the runs already finished without printing them (one line says how many).
# A failed request is said once on stderr and that branch waits for the next round. WATCH_ONCE=1 runs one round.
set -uo pipefail

if [[ $# -lt 2 ]]; then
  sed -n '2,17p' "$0"
  exit 2
fi
state="$1"; shift
repo="${WATCH_REPO:-kaiharimoto/kai-master-tool}"
every="${WATCH_EVERY:-60}"
touch "$state"

# Reads GitHub's JSON on stdin and prints the lines this watcher speaks, one per head or finished run.
parse() {
  python3 -c '
import json, sys
kind, branch = sys.argv[1], sys.argv[2]
d = json.load(sys.stdin)
if kind == "head":
    c = d["commit"]
    print("BRANCH", branch, "->", c["sha"][:8], c["commit"]["message"].splitlines()[0][:100])
else:
    for r in sorted(d.get("workflow_runs", []), key=lambda r: r["id"]):
        if r["status"] == "completed":
            wf = r["path"].rsplit("/", 1)[-1].removesuffix(".yml")
            print("CI %s: %s %s %s (run %s, attempt %s)" % (branch, wf, r["conclusion"], r["head_sha"][:8], r["id"], r.get("run_attempt", 1)))
' "$@"
}

# The key a line is remembered by: a head by its sha, a run by its id and attempt (a re-run finishes again).
key() {
  case "$1" in
    BRANCH*) awk '{print "BRANCH", $2, $4}' <<<"$1" ;;
    CI*) sed -E 's/.*\(run ([0-9]+), attempt ([0-9]+)\)$/RUN \1 \2/' <<<"$1" ;;
  esac
}

# The line as the orchestrator reads it: the attempt shown only past the first.
shown() { sed -E 's/, attempt 1\)$/)/; s/, attempt ([0-9]+)\)$/, attempt \1)/' <<<"$1"; }

first=1
[[ -s "$state" ]] && first=0
while true; do
  seeded=0
  for b in "$@"; do
    for kind in head runs; do
      if [[ $kind == head ]]; then path="repos/$repo/branches/$b"; else path="repos/$repo/actions/runs?branch=$b&per_page=30"; fi
      if ! json=$(gh api "$path" 2>/dev/null); then
        echo "watch: $b's $kind could not be read; trying again next round" >&2
        continue
      fi
      while IFS= read -r line; do
        [[ -z "$line" ]] && continue
        k=$(key "$line")
        grep -Fxq "$k" "$state" && continue
        echo "$k" >> "$state"
        if [[ $first == 1 && $kind == runs ]]; then
          seeded=$((seeded + 1))
        else
          shown "$line"
        fi
      done < <(parse "$kind" "$b" <<<"$json" 2>/dev/null)
    done
  done
  if [[ $first == 1 ]]; then
    echo "WATCH started on $# branches; $seeded runs already finished, kept without a line"
    first=0
  fi
  [[ "${WATCH_ONCE:-0}" == 1 ]] && exit 0
  sleep "$every"
done
