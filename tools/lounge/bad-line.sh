#!/usr/bin/env bash
# The Lounge's page over a line that is slow, dies without a word and comes back as another one (docs/rust/LOUNGE-PAGE.md): bad-line.js at the
# Rust app's door, with the host at the other seat. ENGINE=firefox or webkit walks it in another browser.
# LOUNGE_PORT gives each a door of its own, where several run at a time.
#   tools/lounge/bad-line.sh [slow|loads|faults|lost|dies|tabs|older]...
# `older` needs OLDER, the folder of another version's page, and a door of its own: name it alone. Needs the page (tools/lounge/page.sh)
# and Playwright's browsers. About ten minutes: half of it is waiting on lines that are dead. Pictures land in shots/lounge-bad-line.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
page="${CARGO_TARGET_DIR:-$root/rust/target}/lounge-page"
shots="$root/shots/lounge-bad-line${ENGINE:+-$ENGINE}"
log="$shots/harness.log"
mkdir -p "$shots"
test -f "$page/index.html" || { echo "No page at $page: run tools/lounge/page.sh first"; exit 1; }
cd "$root/rust"
export NEUE_LOUNGE_PAGE="$page"
cargo test --locked -p neue-app --no-run
LOUNGE_SITS=1 LOUNGE_HOLD_MS=1500000 cargo test --locked -p neue-app -- --ignored --nocapture serve_for_a_browser > "$log" 2>&1 &
harness=$!
trap 'pkill -P $harness 2>/dev/null || true; kill $harness 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do
  grep -q "kai is here" "$log" && break
  kill -0 $harness 2>/dev/null || { cat "$log"; echo "The harness ended before the door opened"; exit 1; }
  sleep 1
done
node "$here/bad-line.js" "${LOUNGE_PORT:-47391}" "$shots" "$(sed -n 's/^\[lounge\] deck //p' "$log")" "$@"
echo "The Lounge works over a bad line"
