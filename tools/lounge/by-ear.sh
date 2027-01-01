#!/usr/bin/env bash
# The Lounge's page by what a browser tells a screen reader alone (docs/rust/LOUNGE-PAGE.md): by-ear.js, once at a desk and once on a phone,
# each at a door and a room of its own with the host at the other seat. ENGINE=firefox or webkit asks another browser.
#   tools/lounge/by-ear.sh [desk|phone]...
# Needs the page (tools/lounge/page.sh) and Playwright's browsers. What was told lands in shots/lounge-by-ear, beside its picture.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
page="${CARGO_TARGET_DIR:-$root/rust/target}/lounge-page"
shots="$root/shots/lounge-by-ear"
mkdir -p "$shots"
test -f "$page/index.html" || { echo "No page at $page: run tools/lounge/page.sh first"; exit 1; }
[ $# -gt 0 ] || set -- desk phone
cd "$root/rust" || exit 1
export NEUE_LOUNGE_PAGE="$page"
cargo test --locked -p neue-app --no-run || exit 1
harness=""
ends() { [ -z "$harness" ] || { pkill -P "$harness"; kill "$harness"; wait "$harness"; } 2>/dev/null; harness=""; }
trap ends EXIT
failed=0
for shape in "$@"; do
  log="$shots/harness-$shape.log"
  LOUNGE_SITS=1 LOUNGE_HOLD_MS=300000 cargo test --locked -p neue-app -- --ignored --nocapture serve_for_a_browser > "$log" 2>&1 &
  harness=$!
  for _ in $(seq 1 60); do grep -q "kai is here" "$log" && break; sleep 1; done
  grep -q "kai is here" "$log" || { tail -20 "$log"; echo "FAILED: $shape: the door never opened"; exit 1; }
  node "$here/by-ear.js" "http://127.0.0.1:${LOUNGE_PORT:-47391}/" "$shots" "$(sed -n 's/^\[lounge\] deck //p' "$log")" "$shape" || failed=1
  ends
done
[ "$failed" = 0 ] && echo "The Lounge works by ear"
exit "$failed"
