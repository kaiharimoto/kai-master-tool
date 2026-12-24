#!/usr/bin/env bash
# The switch on a Mac, there and back, with the real images and the Kotlin app's own scripts (docs/release/INSTALLERS.md):
#   switch-mac.sh <the Kotlin .dmg> <the Rust .dmg> <MacScriptsExportTest's folder> <a made-up library (switch-read.py)> <a report to write>
# It installs and runs Neue in /Applications, so it runs only on a machine made to be thrown away: NEUE_THROWAWAY=1.
set -euo pipefail
[ "${NEUE_THROWAWAY:-}" = 1 ] || { echo "NEUE_THROWAWAY=1 says this machine may be changed"; exit 2; }
kotlin=$1 rust=$2 scripts=$3 wrote=$4 report=$5
app=/Applications/NeueMasterTool.app
data="$HOME/Library/Application Support/NeueMasterTool"
work=$(mktemp -d)

say() { echo "$*"; echo "- $*" >> "$report"; }
fail() { say "**FAILED: $***"; exit 1; }
plist() { /usr/libexec/PlistBuddy -c "Print :$1" "$2/Contents/Info.plist"; }
reads() { python3 "$(dirname "$0")/switch-read.py" "$1" "$data" "$wrote" "$2"; }
is_kotlin() { [ -d "$app/Contents/runtime" ]; }
# The files a person made: their sums, sizes and names. Not the library, which the app that is running writes, nor the copies
# the Rust app's first start is to make. What was in backups/ before is a person's too.
sums() { (cd "$data" && find . -path "./backups/before-*" -prune -o -type f -name 'made-up*' -print | sort | while read -r file; do echo "$(shasum -a 256 < "$file" | cut -d' ' -f1) $(wc -c < "$file" | tr -d ' ') $file"; done); }
# Whether they are as they were. Each that is not is said as it was (<) and as it is (>): all of it is made up.
as_before() {
  [ "$(sums)" = "$before" ] && return
  echo "$before" > "$1/before.txt"; sums > "$1/after.txt"
  diff "$1/before.txt" "$1/after.txt" | grep '^[<>]' | while read -r line; do say "$line"; done
  return 1
}
close() { pkill -f "$app/Contents/MacOS/" || true; sleep 3; }
version_in() {
  local at; at=$(mktemp -d)
  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$at" "$1"
  plist CFBundleShortVersionString "$at/NeueMasterTool.app"
  hdiutil detach -quiet "$at"
}
run() { # <script> <image>
  sed -e "s#@DIR@/alive.json#$data/operator/alive.json#g" -e "s#@DMG@#$2#g" -e "s#@APP@#$app#g" -e "s#@DIR@#$work#g" -e "s#@VERSION@#$new#g" -e "s#@FROM@#$old#g" "$scripts/$1" > "$work/$1"
  sh "$work/$1"
}
check() { # <version> <kotlin|rust> <what>
  [ "$(plist CFBundleShortVersionString "$app")" = "$1" ] || fail "$3: version $(plist CFBundleShortVersionString "$app"), not $1"
  [ "$(plist CFBundleIdentifier "$app")" = com.kaiharimoto.neue ] || fail "$3: another bundle's id"
  if is_kotlin; then [ "$2" = kotlin ] || fail "$3: the Kotlin app is still there"; else [ "$2" = rust ] || fail "$3: not the Kotlin app"; fi
  [ "$(ls -d /Applications/NeueMasterTool*.app* | wc -l | tr -d ' ')" = 1 ] || fail "$3: $(ls -d /Applications/NeueMasterTool*)"
  codesign --verify --strict "$app" 2> /dev/null || fail "$3: the bundle's seal is broken"
  as_before "$work" || fail "$3: a person's files changed"
  say "$3: version $1, one app, its seal whole, a person's files as they were"
}

old=$(version_in "$kotlin") new=$(version_in "$rust")
reads lay "$old"
mkdir -p "$data/duel/replays"
echo '{"made":"up"}' > "$data/duel/replays/made-up.json"
echo 'made up' > "$data/backups/made-up.zip"
before=$(sums)

at=$(mktemp -d)
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$at" "$kotlin"
ditto "$at/NeueMasterTool.app" "$app"
hdiutil detach -quiet "$at"
check "$old" kotlin "Kotlin installed"

run manual.sh "$rust"
check "$new" rust "The Rust app over it, by the Install button's own script"
sleep 10
pgrep -f "$app/Contents/MacOS/" > /dev/null || fail "the Rust app was not left open"
if ! reads opened "$new" > "$work/read.txt" 2>&1; then
  cat "$work/read.txt"
  echo "What the app was doing, and what it says when it is run by hand:"
  sample "$(pgrep -f "$app/Contents/MacOS/" | head -1)" 2 2> /dev/null | head -80 || true
  ls -la "$HOME/Library/Application Support" "$data" 2>&1 || true
  close
  for program in "$app"/Contents/MacOS/*; do "$program" & done
  sleep 20
  close
  fail "the Rust app is open and did not take the Kotlin app's data over"
fi
say "$(cat "$work/read.txt")"
[ ! -e "$HOME/Library/Application Support/NeueRsPreview" ] || fail "the Rust app made the preview's folder"
close

run manual.sh "$kotlin"
check "$old" kotlin "The Kotlin app back over it, by the same script"
sleep 5
close

# The operator's update. An app says it is alive only while the operator is on. Silent, it is put back; heard, it is kept.
update() { # <on|off> <script> <how it is to end>
  python3 "$(dirname "$0")/switch-operator.py" "$data/kai_master_tool.db" "$1" || fail "the operator could not be turned $1"
  rm -f "$work/update.log"
  run "$2" "$rust"
  sed "s/^/the update, the operator $1: /" "$work/update.log" | while read -r line; do say "$line"; done
  tail -1 "$work/update.log" | grep -q "$3" || fail "the operator's update, the operator $1, did not end with: $3"
}
update off update.sh "rolled back $new to $old"
check "$old" kotlin "The operator's update of an app that does not say it is alive, put back"
sleep 5
close
# As a desk really asks for it: through the operator, so its server was open, and the script waits for the new one's too.
update on update-served.sh "alive $new"
check "$new" rust "The operator's update of one that does, kept"
say "What it said: \`$(cat "$data/operator/alive.json")\`"
close

# The Kotlin app put back opens the folder as the Rust app left it.
run manual.sh "$kotlin"
check "$old" kotlin "Kotlin again"
sleep 5
close
reads again "$new"
open --env SKIKO_RENDER_API=SOFTWARE "$app"
reads read "$old" > "$work/read.txt" 2>&1 || { cat "$work/read.txt"; fail "the Kotlin app did not read what the Rust app left"; }
say "$(cat "$work/read.txt")"
close

# What a stranger's Mac thinks of a downloaded one. Said, not judged: neither app is signed today.
at=$(mktemp -d)
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$at" "$rust"
ditto "$at/NeueMasterTool.app" "$work/NeueMasterTool.app"
hdiutil detach -quiet "$at"
xattr -w com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;" "$work/NeueMasterTool.app"
say "Gatekeeper on the downloaded app (macOS $(sw_vers -productVersion)): \`$(spctl --assess --type execute --verbose=2 "$work/NeueMasterTool.app" 2>&1 | tr '\n' ' ' || true)\`"
rm -rf "$app"
