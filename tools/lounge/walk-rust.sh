#!/usr/bin/env bash
# The Rust app's Lounge end to end (docs/rust/LOUNGE-PAGE.md): its door opened with the built page (tools/lounge/page.sh) over a
# made-up library, and two friends and a watcher in Chromium, or in ENGINE=firefox or webkit. It passes when the friends' duel was played, neither was told a
# card of the other's, and a page whose connection was cut came back to its seat by itself. Pictures land in shots/lounge-rust.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
page="${CARGO_TARGET_DIR:-$root/rust/target}/lounge-page"
shots="$root/shots/lounge-rust${ENGINE:+-$ENGINE}"
log="$shots/harness.log"
mkdir -p "$shots"
test -f "$page/index.html" || { echo "No page at $page: run tools/lounge/page.sh first"; exit 1; }
cd "$root/rust"
export NEUE_LOUNGE_PAGE="$page"
cargo test --locked -p neue-app --no-run
LOUNGE_SITS="${LOUNGE_SITS:-0}" LOUNGE_HOLD_MS=300000 cargo test --locked -p neue-app -- --ignored --nocapture serve_for_a_browser > "$log" 2>&1 &
harness=$!
trap 'pkill -P $harness 2>/dev/null || true; kill $harness 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do
  grep -q "deck " "$log" && break
  kill -0 $harness 2>/dev/null || { cat "$log"; echo "The harness ended before the door opened"; exit 1; }
  sleep 1
done
cards="$(sed -n 's/^\[lounge\] cards //p' "$log")"
half() { python3 -c "import sys; ids=sorted(set(sys.argv[2].split())); half=ids[::2] if sys.argv[1]=='0' else ids[1::2]; assert len(half) >= 14; print(' '.join((half*3)[:40]))" "$1" "$cards"; }
node "$here/walk-rust.js" "http://127.0.0.1:${LOUNGE_PORT:-47391}/" "$shots" "$(half 0)" "$(half 1)" | tee "$shots/walk.log"
! grep -q FAILED "$shots/walk.log" || { tail -20 "$log"; exit 1; }
grep -q "Rin came back to their seat" "$log" || { tail -20 "$log"; echo "The page did not come back by itself"; exit 1; }
echo "The Lounge works end to end"
