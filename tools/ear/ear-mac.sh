#!/usr/bin/env bash
# The app read by VoiceOver on a Mac of GitHub's, which is thrown away after: what it says is read off its own panel on the screen.
# A made-up home. It says plainly where VoiceOver cannot be started or heard, and gets round nothing.
#
#   tools/ear/ear-mac.sh <neue-preview> <night> <an empty folder> [the walks: seeded new slash]
#
# From the folder of the app's own checkout, whose made-up home it plants; the script may be another's.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
app="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"; night="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"; mkdir -p "$3"; out="$(cd "$3" && pwd)"; shift 3
[ $# -gt 0 ] || set -- seeded new slash
swiftc -O "$here/captions.swift" -o "$out/captions"; export EAR_CAPTIONS="$out/captions"
# Its own settings, as its own window writes them: no welcome over the app, and its words on the screen.
defaults write com.apple.VoiceOverTraining doNotShowSplashScreen -bool true
defaults write com.apple.VoiceOver4/default SCRCShouldShowCaptionPanel -bool true || true
/System/Library/CoreServices/VoiceOver.app/Contents/MacOS/VoiceOverStarter || true
for _ in $(seq 30); do pgrep -x VoiceOver >/dev/null && break; sleep 1; done
screencapture -x "$out/voiceover.png" || true
pgrep -x VoiceOver >/dev/null || { echo "VoiceOver did not start: see voiceover.png"; exit 1; }
trap 'pkill -x VoiceOver || true' EXIT
# This computer alone, as the other two walks have it: the app would fetch the real cards over the made-up ones.
alone='(version 1)(allow default)(deny network-outbound (remote ip "*:*"))(allow network-outbound (remote ip "localhost:*"))'
for walk in "$@"; do
  data="$(mktemp -d)"; mkdir -p "$out/$walk"
  if [ $walk != new ]; then NEUE_RS_DATA_DIR="$data" "$night" fixtures/ui/builder http://127.0.0.1:18765/v1 18999 tok; fi
  # Every key it is given is written in app.txt, with the letters that came with it.
  NEUE_PREVIEW_TRACE=1 NEUE_RS_DATA_DIR="$data" sandbox-exec -p "$alone" "$app" >"$out/$walk/app.txt" 2>&1 & own=$!
  python3 "$here/walk.py" $walk "$out/$walk/heard.txt" || echo "the walk $walk ended by itself"
  kill $own 2>/dev/null || true; wait $own 2>/dev/null || true
  cat "$out/$walk/heard.txt" || true
done
