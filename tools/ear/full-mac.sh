#!/usr/bin/env bash
# Whether a Mac's window has the keys once it fills the screen, with no screen reader there: a made-up home, the keys alone.
# What is asked is which program the system says has the keys, and which keys the app itself was given (its own trace).
#
#   tools/ear/full-mac.sh <neue-preview> <night> <an empty folder>
set -euo pipefail
app="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"; night="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"; mkdir -p "$3"; out="$(cd "$3" && pwd)"
! pgrep -x VoiceOver >/dev/null || { echo "VoiceOver is on: this asks what there is without it"; exit 1; }
data="$(mktemp -d)"; NEUE_RS_DATA_DIR="$data" "$night" fixtures/ui/builder http://127.0.0.1:18765/v1 18999 tok
alone='(version 1)(allow default)(deny network-outbound (remote ip "*:*"))(allow network-outbound (remote ip "localhost:*"))'
NEUE_PREVIEW_TRACE=1 NEUE_RS_DATA_DIR="$data" sandbox-exec -p "$alone" "$app" >"$out/app.txt" 2>&1 & own=$!
trap 'kill $own 2>/dev/null || true' EXIT
say() { osascript -e "tell application \"System Events\" to $1"; }
key() { say "key code $1${2:+ using $2}"; sleep 0.4; }
at=0
stands() {
  at=$((at + 1)); screencapture -x "$out/$at.png" || true
  echo "$1: $(say 'name of first process whose frontmost is true') has the keys; the app was given $(grep -c ': key ' "$out/app.txt" || true) keys" | tee -a "$out/stands.txt"
}
# By its name in the palette, as F11 is the system's own on a Mac: Command K, "imme" of "Immersive mode", Return.
full() { key 40 '{command down}'; for code in 34 46 46 14; do key "$code"; done; sleep 0.6; key 36; }
for _ in $(seq 60); do [ "$(say 'exists (first process whose name contains "neue-preview")')" = true ] && break; sleep 1; done
sleep 8; stands "opened"
key 19 '{command down}'; stands "Command 2, in its window"
full; sleep 1; stands "a second after it filled the screen"
sleep 4; stands "five seconds after"
key 18 '{command down}'; key 44; for code in 0 11; do key "$code"; done; stands "Command 1, the slash, a and b, over the whole screen"
key 53; key 53; full; sleep 5; stands "out of it again"
key 19 '{command down}'; stands "Command 2, in its window"
grep -E ': key |Immersive' "$out/app.txt" >"$out/keys.txt" || true
