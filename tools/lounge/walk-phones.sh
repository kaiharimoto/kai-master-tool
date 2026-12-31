#!/usr/bin/env bash
# The Lounge's page as a friend's phone meets it (docs/rust/LOUNGE-PAGE.md): walk-phone.js once for each phone, in the engine it
# has: an iPhone's is WebKit, an Android phone's Chromium, or Firefox where its owner chose it. Each has a door and a room of its own, with the host at the other seat.
#   tools/lounge/walk-phones.sh ["<engine>:<Playwright's device>"]...
# Needs the page (tools/lounge/page.sh) and Playwright's browsers. Pictures land in shots/lounge-phones.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
page="${CARGO_TARGET_DIR:-$root/rust/target}/lounge-page"
shots="$root/shots/lounge-phones"
mkdir -p "$shots"
test -f "$page/index.html" || { echo "No page at $page: run tools/lounge/page.sh first"; exit 1; }
[ $# -gt 0 ] || set -- "webkit:iPhone 15" "webkit:iPhone 7+old" "chromium:Pixel 7" "firefox:Pixel 7"
cd "$root/rust" || exit 1
export NEUE_LOUNGE_PAGE="$page"
cargo test --locked -p neue-app --no-run || exit 1
harness=""
ends() { [ -z "$harness" ] || { pkill -P "$harness"; kill "$harness"; wait "$harness"; } 2>/dev/null; harness=""; }
trap ends EXIT
failed=0
for phone in "$@"; do
  log="$shots/harness-$(echo "$phone" | tr ': +' '---').log"
  LOUNGE_SITS=1 LOUNGE_HOLD_MS=300000 cargo test --locked -p neue-app -- --ignored --nocapture serve_for_a_browser > "$log" 2>&1 &
  harness=$!
  for _ in $(seq 1 60); do grep -q "kai is here" "$log" && break; sleep 1; done
  grep -q "kai is here" "$log" || { tail -20 "$log"; echo "FAILED: $phone: the door never opened"; exit 1; }
  node "$here/walk-phone.js" "http://127.0.0.1:${LOUNGE_PORT:-47391}/" "$shots" "${phone%%:*}" "${phone#*:}" "$(sed -n 's/^\[lounge\] deck //p' "$log")" || failed=1
  grep -q "the browser threw" "$log" || { echo "FAILED: $phone: the host never saw the dice"; failed=1; }
  grep -q "Rin came back to their seat" "$log" || { echo "FAILED: $phone: the host never saw them back"; failed=1; }
  ends
done
[ "$failed" = 0 ] && echo "The Lounge works on a phone"
exit "$failed"
