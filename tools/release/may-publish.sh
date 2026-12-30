#!/usr/bin/env bash
# The question rust-release.yml asks before it begins to publish, and again before it writes anything: is this run of the commit that was
# named, is main that commit, and did every test pass on it (passed.py)? It ends well for yes alone, and says why on the run's page.
#
#   may-publish.sh <the commit's whole id>
set -euo pipefail
commit=${1:-}
[[ "$commit" =~ ^[0-9a-f]{40}$ ]] || { echo "::error::to publish, name the commit by its whole id: git rev-parse origin/main"; exit 1; }
[ "$GITHUB_SHA" = "$commit" ] || { echo "::error::this run is of $GITHUB_SHA, not of the commit to be released"; exit 1; }
said=$(mktemp) may=yes
python3 -I "$(dirname "$0")/passed.py" "$commit" --main 2>&1 | tee "$said" || may=no
{ echo '```'; cat "$said"; echo '```'; } >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
[ "$may" = yes ] || { echo "::error::nothing is published: not every test is known to have passed on $commit"; exit 1; }
