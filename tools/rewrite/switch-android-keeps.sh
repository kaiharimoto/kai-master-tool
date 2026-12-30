#!/usr/bin/env bash
# What Android itself keeps of the Kotlin app when the Rust one goes over it (docs/rust/R8.md), on an emulator:
#   switch-android-keeps.sh <the Kotlin .apk> <the Rust .apk under its id> <a report to write> <a folder for pictures>
# Set up in the Kotlin app as a person does: "Always" for a deck's file, the Duel Companion's shortcut on the home screen, a folder
# lent to sync, the camera, the microphone and notifications allowed. Then the Rust app goes over it while it is on the screen, and
# each is asked for again. What could not be set up is said as not tried, and is no yes.
#
# It removes Neue and every deck in it first, so it runs only on an emulator made to be thrown away: NEUE_THROWAWAY=1, and the
# device says that it is one.
set -uo pipefail
[ "${NEUE_THROWAWAY:-}" = 1 ] || { echo "NEUE_THROWAWAY=1 says this device may be changed"; exit 2; }
kotlin=$1 rust=$2 report=$3 pictures=$4
id=com.kaiharimoto.mastertool
door=$id/$id.MainActivity
companion=$id.action.DUEL_COMPANION
failed=0 untried=0
mkdir -p "$pictures"

say() { echo "$*"; echo "- $*" >> "$report"; }
fail() { say "**FAILED: $***"; failed=1; }
skip() { say "Not tried: $*"; untried=$((untried + 1)); }
shot() { adb exec-out screencap -p > "$pictures/$1.png" 2> /dev/null; }
process() { adb shell pidof "$id" 2> /dev/null | tr -d '\r'; }
alive() { [ -n "$(process)" ]; }
front() { adb shell dumpsys activity activities 2> /dev/null | tr -d '\r' | grep -E 'topResumedActivity|mResumedActivity' | head -1; }
# The screen's own words and where they stand, a node a line. An emulator just begun is slow, and Android says over everything that
# its home screen does not answer (run 51838869589, where nothing could be set up under it): that is waited out, as a person does.
# The last look is taken away first: one that fails says nothing, and never what stood there before.
looked() {
  adb shell "rm -f /sdcard/neue-ui.xml; uiautomator dump /sdcard/neue-ui.xml > /dev/null 2>&1; cat /sdcard/neue-ui.xml 2> /dev/null" | tr -d '\r' | sed 's/<node/\n<node/g'
}
middle() {
  sed -n 's/.*bounds="\[\([0-9]*\),\([0-9]*\)\]\[\([0-9]*\),\([0-9]*\)\]".*/\1 \2 \3 \4/p' |
    awk '{ if ($4 > $2) printf "%d %d", ($1 + $3) / 2, ($2 + $4) / 2 }'
}
screen() {
  local seen at
  for _ in 1 2 3 4; do
    seen=$(looked)
    if [ -z "$seen" ]; then sleep 2; continue; fi
    grep -q "responding" <<< "$seen" || break
    at=$(grep -E 'text="Wait"' <<< "$seen" | head -1 | middle)
    # shellcheck disable=SC2086 # Two numbers.
    [ -n "$at" ] && adb shell input tap $at
    sleep 5
  done
  echo "$seen"
}
# The middle of the first node whose words are one of <words|words>, whatever its letters' case, or that and the dots of what opens
# more: `x y`.
where() {
  screen | grep -iE "(text|content-desc)=\"($1)(…|\.\.\.)?\"" | head -1 | middle
}
# press <words|words> [<how many times to look, a page further down each after the third>]
press() {
  local at i
  for i in $(seq "${2:-6}"); do
    at=$(where "$1")
    if [ -n "$at" ]; then
      # shellcheck disable=SC2086 # Two numbers.
      adb shell input tap $at
      sleep 3
      return 0
    fi
    [ "$i" -gt 3 ] && adb shell input swipe 540 1600 540 800 400
    sleep 2
  done
  echo "  no \"$1\" on the screen: $(screen | grep -oE '(text|content-desc)="[^"]+"' | tr '\n' ' ' | cut -c1-600)"
  return 1
}
# A door by its whole name: Android leaves out of it what the app's own id says.
whole() { tr -d '\r' | sed "s#$id/\.#$id/$id.#"; }
# Who opens a deck's file another app hands over: one app, or Android's own question.
opens() { adb shell cmd package resolve-activity --brief -a android.intent.action.VIEW -c android.intent.category.DEFAULT -d content://made.up/deck.ydk -t text/plain | whole | tail -1; }
allowed() { adb shell dumpsys package "$id" | tr -d '\r' | grep -E "^ *android\.permission\.$1: granted=true" > /dev/null; }
# A folder lent to this app and kept past a restart: Android writes each grant as three lines, whose it is on the second and, on the
# third, what may be kept (persistable) and what is (persisted).
lent() {
  adb shell dumpsys activity permissions 2> /dev/null | tr -d '\r' |
    awk -v id="$id" '/UriPermission\{/ { tree = /\/tree\//; mine = 0 } $0 ~ "targetPkg=" id "( |$)" { mine = 1 } tree && mine && /persisted=0x[123]/ { print; exit }'
}
pinned() { adb shell dumpsys shortcut 2> /dev/null | tr -d '\r' | grep -E "ShortcutInfo \{id=duel-companion" | head -1; }

adb wait-for-device
ANDROID_SERIAL=$("$(dirname "$0")/../android/emulator-only.sh") || exit 2
export ANDROID_SERIAL
adb shell settings put global hide_error_dialogs 1
# Nothing here asks the network, and with one the pictures would show real cards.
"$(dirname "$0")/../android/no-network.sh" || { fail "the emulator still has a network, so real cards would stand on the pictures"; exit 1; }
echo "### What Android keeps of the Kotlin app" >> "$report"
adb uninstall "$id" > /dev/null 2>&1 || true
adb install "$kotlin" > /dev/null || { fail "the Kotlin app was not installed"; exit 1; }

# As it was before the switch.
for right in CAMERA RECORD_AUDIO POST_NOTIFICATIONS; do adb shell pm grant "$id" "android.permission.$right"; done
adb shell am start -W -n "$door" > /dev/null
sleep 25
# The first start's own questions, each put off.
for _ in 1 2 3; do press "Later" 1 > /dev/null || break; done
shot 1-kotlin

always=no
adb shell am start -a android.intent.action.VIEW -d content://made.up/deck.ydk -t text/plain > /dev/null 2>&1
sleep 5
shot 2-which-app
before=$(opens)
if press "Neue Master Tool|Open with Neue Master Tool" 3 > /dev/null; then press "Always" 3 > /dev/null; fi
# Where nothing else opens the file, Android names Neue without being told "Always": then nothing was chosen.
[ "$before" != "$door" ] && [ "$(opens)" = "$door" ] && always=yes
echo "  a deck's file is opened by $(opens), and before it was chosen by $before"

adb shell am start -W -n "$door" -a "$companion" > /dev/null
sleep 5
shot 3-companion
pin=no
if press "More" 4 && press "Add shortcut" 6; then
  sleep 2
  shot 4-pin
  press "Add to home screen|Add automatically|Add" 4
  sleep 3
  [ -n "$(pinned)" ] && pin=yes
fi

folder=no
adb shell mkdir -p /sdcard/Documents/Neue
# A made-up PC has been in it, so there is something to come from it.
python3 -B "$(dirname "$0")/switch-folder.py" lay "$pictures" || echo "  the made-up PC's deck was not laid in the folder"
adb shell am force-stop "$id"
adb shell am start -W -n "$door" > /dev/null
sleep 8
# A phone's settings stand by topics, each under its family.
if press "Settings" 4 && press "Topics" 4 && press "Data &amp; offline" 4 && press "Device sync" 4 && press "Folder" 6 && press "Choose folder" 6; then
  sleep 3
  press "Documents" 3
  press "Neue" 3
  shot 5-folder
  press "Use this folder" 3 && press "Allow" 3
  [ -n "$(lent)" ] && folder=yes
fi
shot 6-before
echo "  set up: always $always, shortcut $pin, folder $folder"

# The Rust app over it, while the old one stands on the screen.
adb shell am start -W -n "$door" > /dev/null
sleep 4
alive || fail "the Kotlin app is not running: what follows proves nothing of an update under it"
old=$(process)
adb logcat -c
adb install -r "$rust" > /dev/null || { fail "Android refused the Rust app over the Kotlin one"; exit 1; }
sleep 5
shot 7-updated-under-it
if [ -n "$old" ] && [ "$(process)" != "$old" ]; then
  say "The app updated while it was on the screen: Android ended it, and shows \`$(front | sed 's/.* u0 //; s/ .*//')\`"
else
  fail "the app updated while it was on the screen, and the old one runs on (process ${old:-unknown})"
fi
recent=$(adb shell dumpsys activity recents | tr -d '\r' | grep -E 'Recent #|baseIntent|realActivity' | grep "$id" | head -2 | tr -s ' ' | tr '\n' ' ')
if [ -n "$recent" ]; then
  adb shell input keyevent KEYCODE_HOME
  sleep 2
  # In front already, it would be found there by a press that did nothing.
  front | grep -q "$id" && fail "the home screen did not come, so the recent apps prove nothing"
  adb shell input keyevent KEYCODE_APP_SWITCH
  sleep 4
  # Android's word that the home screen does not answer would take the press: it is waited out here.
  screen > /dev/null
  shot 8-recents
  adb shell input tap 540 1100
  sleep 12
  shot 9-from-recents
  if front | grep -q "$id"; then say "From the recent apps, where the old one stood, the new one opens"; else fail "pressed in the recent apps it does not open: \`$(front | cut -c1-200)\`"; fi
else
  say "The recent apps no longer have it"
  adb shell am start -W -n "$door" > /dev/null
  sleep 12
fi
alive || fail "the Rust app did not stay open: $(adb logcat -d -b crash | head -20)"
for _ in 1 2 3; do press "Later" 1 > /dev/null || break; done

for right in CAMERA RECORD_AUDIO POST_NOTIFICATIONS; do
  if allowed "$right"; then say "$right is allowed still"; else fail "$right was allowed, and is not"; fi
done

doors=$(adb shell cmd package query-activities --brief -a android.intent.action.VIEW -c android.intent.category.DEFAULT -d content://made.up/deck.ydk -t text/plain | whole | grep -oE "$id/[A-Za-z0-9._]+" | sort -u)
if [ "$doors" = "$door" ]; then say "One door of the app's opens a deck's file: \`$doors\`"; else fail "a deck's file is opened by $(echo "$doors" | grep -c .) doors of the app's, not by its one: \`$(echo "$doors" | tr '\n' ' ')\`"; fi

now=$(opens)
if [ "$always" = no ]; then skip "\"Always\" for a deck's file, which was not set; asked now, Android says \`$now\`"
elif [ "$now" = "$door" ]; then say "\"Always\" for a deck's file stands: \`$now\`"
else fail "\"Always\" for a deck's file is forgotten: Android says \`$now\`"; fi

if [ "$pin" = no ]; then skip "the shortcut on the home screen, which the launcher was not brought to put there"
elif [ -n "$(pinned)" ]; then say "The companion's shortcut is on the home screen still"
else fail "the companion's shortcut is gone from the home screen"; fi
# As the shortcut asks it, whether or not one could be put there.
adb logcat -c
adb shell am start -W -n "$door" -a "$companion" > /dev/null
sleep 6
shot 10-by-its-shortcut
if adb logcat -d -s NeueAsk | grep -q "the companion's shortcut opened"; then say "What the old shortcut asks opens the companion"; else fail "what the old shortcut asks does not open the companion"; fi

if [ "$folder" = no ]; then skip "the folder lent to sync, which was not chosen"
elif [ -n "$(lent)" ]; then say "The folder lent to sync is lent still"
else fail "the folder lent to sync is lent no more"; fi
# And in use: what the PC changed meanwhile comes, and a deck made here goes. The companion lies over the window, so it is begun anew.
if [ "$folder" = yes ]; then
  adb shell am force-stop "$id"
  used=$(python3 -B "$(dirname "$0")/switch-folder.py" after "$pictures" 2>&1) || failed=1
  while IFS= read -r line; do say "The folder: $line"; done <<< "$used"
fi

# The old app over the new one, as a person opens an APK, from the Files app: what Android tells them.
adb root > /dev/null; adb wait-for-device; sleep 2
adb push "$kotlin" /sdcard/Download/old.apk > /dev/null
# Put there by adb, it is in the Files app's lists once Android has looked at it.
adb shell am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Download/old.apk > /dev/null 2>&1
adb shell content call --uri content://media --method scan_file --arg /sdcard/Download/old.apk > /dev/null 2>&1
# The Files app hands a file of the downloads over in the name of whoever keeps them, and Android asks whether that one may install.
for files in $(adb shell pm list packages | tr -d '\r' | sed -n 's/^package://p' | grep -E 'documentsui|providers\.(media|downloads)'); do
  adb shell appops set "$files" REQUEST_INSTALL_PACKAGES allow > /dev/null 2>&1
done
# The Files app at its downloads, by the first way that brings it: in the trial of 25 December the plain asking brought nothing, and the
# companion was still on the screen (run 51838869589).
adb shell input keyevent KEYCODE_HOME
files_app() { front | grep -q documentsui; }
came=no
for way in "-a android.intent.action.VIEW -t vnd.android.document/root -d content://com.android.providers.downloads.documents/root/downloads" \
  "-a android.intent.action.VIEW_DOWNLOADS" "-a android.intent.action.MAIN -c android.intent.category.LAUNCHER -p com.google.android.documentsui" \
  "-a android.intent.action.MAIN -c android.intent.category.LAUNCHER -p com.android.documentsui"; do
  # shellcheck disable=SC2086 # The words of one command.
  adb shell am start $way > /dev/null 2>&1
  for _ in 1 2 3 4 5; do
    sleep 2
    if files_app; then came=yes; break 2; fi
  done
done
pressed=no
if [ "$came" = yes ] && press "old.apk" 5; then
  shot 11a-pressed
  press "Package installer|Just once" 1 > /dev/null
  # Asked all the same, a person allows it there and comes back.
  if screen | grep -q 'unknown apps from this source' && press "Settings" 2; then
    press "Allow from this source" 3
    adb shell input keyevent KEYCODE_BACK
    sleep 3
    shot 11b-allowed
    where "Update|Install|Update anyway" | grep -q . || press "old.apk" 3
  fi
  press "Update|Install|Update anyway" 4 && pressed=yes
fi
# Android takes its time over an APK, and what is asked for is its answer.
refused=no
[ "$pressed" = yes ] && for _ in $(seq 20); do
  if screen | grep -iE 'text="[^"]*(not installed|n(.|&apos;)t (be )?installed|conflicts with)' > /dev/null; then refused=yes; break; fi
  sleep 3
done
shot 11-the-old-one-again
said=$(screen | grep -oE 'text="[^"]+"' | sed 's/^text="//; s/"$//' | paste -sd'|' | cut -c1-300)
if ! adb shell dumpsys package "$id" | tr -d '\r' | grep -E "versionName=$(basename "$rust" | sed -n 's/.*-\([0-9.]*\)\.apk/\1/p')" > /dev/null; then
  fail "the old APK went over the new one"
elif [ "$came" = no ]; then
  skip "the old APK opened from the Files app, which did not come up: \`$(front | cut -c1-160)\`"
elif [ "$pressed" = no ]; then
  skip "the old APK opened from the Files app; the screen says: ${said:-nothing}"
elif [ "$refused" = no ]; then
  skip "the old APK opened from the Files app, which Android did not say no to in a minute; the screen says: ${said:-nothing}"
else
  say "The old APK opened from the Files app is refused: the new app stays, and the screen says: ${said:-nothing}"
fi

# A phone with no room left as the new app is first opened: it says how much it needs, changes nothing, and opens once there is room.
# The room is taken by one file of this script's, and given back whatever happens.
# Every file of the old app's by its sum: the library with what SQLite keeps beside it, and all there is under files/. Its log is
# the one thing written to whatever happens, and -shm is SQLite's own scratch. The two profile files are a library's of Android's, which
# notes in them, for each APK as it first opens, that its compiled profile was looked at (run 52365137947): nothing of a person's.
kept_files() { adb shell "cd /data/data/$id && find databases files -type f ! -name '*-shm' ! -path 'files/logs/*' ! -path files/profileInstalled ! -path files/profileinstaller_profileWrittenFor_lastUpdateTime.dat -exec md5sum {} +" | tr -d '\r' | sort; }
full() {
  local at=/data/data/$id filler=/data/local/tmp/neue-filler free was now words shown by changed
  adb uninstall "$id" > /dev/null 2>&1
  adb install "$kotlin" > /dev/null || { fail "the Kotlin app was not installed anew"; return; }
  adb shell am start -W -n "$door" > /dev/null
  sleep 25
  adb shell am force-stop "$id"
  adb install -r "$rust" > /dev/null || { fail "Android refused the Rust app over the Kotlin one"; return; }
  free=$(adb shell df /data | tr -d '\r' | awk 'NR == 2 { print $4 }')
  if [ -z "$free" ] || [ "$free" -gt 8000000 ]; then skip "a full phone (free: ${free:-unknown} KB)"; return; fi
  was=$(kept_files)
  adb shell "dd if=/dev/zero of=$filler bs=1048576 2>/dev/null; dd if=/dev/zero bs=4096 >> $filler 2>/dev/null"
  adb logcat -c
  adb shell am start -W -n "$door" > /dev/null
  sleep 15
  shot 12-no-room
  words=$(adb logcat -d -s NeueStart | tr -d '\r' | sed -n 's/.*the data is not opened: //p' | tail -1)
  now=$(kept_files)
  by=$(adb shell cat "$at/files/backups/taken-by.txt" 2> /dev/null)
  adb shell rm -f "$filler"
  sleep 5
  case "$words" in
    *"MB of free space"*) say "On a full phone it says: $words" ;;
    *) fail "on a full phone it says no word of room: \`${words:-nothing}\`" ;;
  esac
  # The window is still up, and can be asked for its words now that there is room to write them: they are the first start's own, and
  # not those said over another reason's.
  shown=$(screen | sed -n 's/.*text="\([^"]*\)".*resource-id="android:id\/message".*/\1/p' | head -1)
  case "$shown" in
    *"It says"*) fail "the window says it over another reason's words: $shown" ;;
    *"MB of free space"*) say "And so does the window" ;;
    *) fail "the window does not say it: \`${shown:-no words}\`" ;;
  esac
  # What was there and is not, or is not the same. A file of the new app's own beside them changes nothing of the old one's.
  changed=$(comm -23 <(echo "$was") <(echo "$now") | sed 's/^[0-9a-f]* *//' | paste -sd' ' | cut -c1-400)
  if grep -q "databases/kai_master_tool.db$" <<< "$was" && [ -z "$changed" ] && [ -z "$by" ]; then
    say "And all $(echo "$was" | wc -l) of the old app's files are as it left them, the library among them"
  else
    fail "on a full phone something of the old app's data was changed: ${changed:-${by:-its library was not found}}"
  fi
  press "Close" 3 > /dev/null || adb shell am force-stop "$id"
  adb shell am start -W -n "$door" > /dev/null
  for _ in $(seq 60); do
    by=$(adb shell cat "$at/files/backups/taken-by.txt" 2> /dev/null | tr -d '\r')
    [ -n "$by" ] && break
    sleep 1
  done
  shot 13-room-again
  if [ -n "$by" ] && alive; then say "With room again it takes the data over and opens"; else fail "with room again it does not open"; fi
}
full
adb shell rm -f /data/local/tmp/neue-filler
if [ "$untried" -gt 0 ]; then say "**$untried not tried above: this run says nothing of them, for or against**"; else say "Nothing was left untried"; fi
exit $failed
