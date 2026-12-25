#!/usr/bin/env bash
# A year of use on several made-up devices over a synced folder (two_years.py, which says what is asked of every round). It builds
# what tools/rewrite/fortnight.sh builds, by playing one short round of it, and goes on with that. Linux, with a JDK and gcc.
# Everything in it is made up; nobody's own folder is ever read.
#
#   tools/rewrite/two-years.sh <empty folder> [two_years.py's own: --devices rk,kk,rkr --minutes 60 --seed 1 --late]
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
[ $# -ge 1 ] || { sed -n '2,7p' "$0"; exit 2; }
at="$1"; shift
"$root/tools/rewrite/fortnight.sh" "$at" --seeds 1 --rounds 2 --pairs rk
at="$(cd "$at" && pwd -P)"
rust="$(cd "$root/rust" && cargo test -p neue-pages --lib --no-run --message-format=json 2>/dev/null |
    python3 -c 'import json,sys; print([e for l in sys.stdin for e in [json.loads(l).get("executable")] if e][-1])')"
python3 "$root/tools/rewrite/two_years.py" "$at" --home "$at/kotlin/home-plain" --classpath "$at/classpath" --rust "$rust" --cut "$at/cut.so" "$@"
