#!/usr/bin/env bash
# The scripts of the switch, run to their ends on a copy of the commit that is checked out, and the copy thrown away: work beside
# them (a new workflow, a file moved, a line reworded) stops one of them here and not on the day it is wanted. Half a minute; it
# builds nothing. Once `switched.sh` has been run it tries those that are left.
#
#   tools/rewrite/try-the-switch.sh
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
copy="$(mktemp -d)/tree"
trap 'cd "$root"; git -C "$root" worktree remove --force "$copy" 2> /dev/null || true; rm -rf "$(dirname "$copy")"' EXIT
git -C "$root" worktree add --quiet --detach "$copy" HEAD
cd "$copy"
kept() { git add -A && git -c user.name=try -c user.email=try@localhost commit --quiet --allow-empty --no-verify -m "$1"; }
if [ ! -e fixtures/SWITCHED ]; then
    # Kotlin's last whole games, by their names alone: neither script reads them.
    for file in trace/trace.jsonl trace/kotlin.txt ladder/games.jsonl ladder/cues.jsonl ladder/kotlin.txt mapper/cases.jsonl mapper/kotlin.txt home.tar; do
        mkdir -p "$(dirname "fixtures/whole/$file")"
        [ -e "fixtures/whole/$file.gz" ] || : > "fixtures/whole/$file.gz"
    done
    kept whole
    bash tools/rewrite/switched.sh --do-it
    kept switched
    # Kotlin is built and released from this tree for as long as the way back is open: nothing it reads may have gone.
    python3 - <<'P'
import subprocess, sys
git = lambda *args: subprocess.run(["git", *args], capture_output=True, text=True).stdout.splitlines()
missed = []
for file in git("diff", "--name-only", "--no-renames", "--diff-filter=D", "HEAD~1", "HEAD"):
    missed += [f"{line[:200]} ({file})" for line in git("grep", "-nF", file, "--", "app/*.kt", "app/*.kts")
               if not line.split(":", 2)[2].lstrip().startswith(("//", "*", "/*"))]
if missed:
    sys.exit("try-the-switch: the Kotlin app reads what switched.sh takes away\n  " + "\n  ".join(missed))
P
fi
if ! grep -q "true-words" fixtures/SWITCHED; then
    bash tools/rewrite/true-words.sh --words-only
    # It says so itself once the pictures are drawn and the tests are green, which is not tried here.
    echo "true-words.sh, for the trial" >> fixtures/SWITCHED
    kept words
fi
bash tools/rewrite/after-the-switch.sh --do-it
python3 - <<'P'
import sys
from pathlib import Path
try:
    import yaml
except ImportError:
    sys.exit("try-the-switch: it needs Python's yaml, to read the workflows that are left")
for flow in sorted(Path(".github/workflows").glob("*.yml")):
    jobs = yaml.safe_load(flow.read_text())["jobs"]
    for name, job in jobs.items():
        needs = job.get("needs", [])
        for need in [needs] if isinstance(needs, str) else needs:
            if need not in jobs:
                sys.exit(f"try-the-switch: {flow}: {name} waits for {need}, which is not there")
P
# And a release would still know what to ask for.
python3 -I tools/release/passed-try.py
echo "try-the-switch: what is left of them would run today."
