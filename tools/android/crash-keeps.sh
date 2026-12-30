#!/usr/bin/env bash
# The Kotlin APK made to crash with a deck nobody saved, on an emulator (B996):
#   crash-keeps.sh <the .apk> <a folder for what it says and its pictures>
# A deck is renamed with Auto save off, and the app is made to crash while it stands in front, by Android's own `am crash`, which goes
# through the app's handler as any exception does. The next start has to name the copy, and Open to bring it back with its cards. The
# deck in the library stays as it was.
#
# It removes Neue and every deck in it first, so it runs only on an emulator.
set -uo pipefail
APK="$1"; OUT="$2"; APP=com.kaiharimoto.mastertool
DB=/data/data/$APP/databases/kai_master_tool.db; FILES=/data/data/$APP/files; SAID="$OUT/said-crash.txt"; CARDS=900000001,900000001,900000002
mkdir -p "$OUT"; : > "$SAID"
ANDROID_SERIAL=$("$(dirname "$0")/emulator-only.sh") || exit 2
export ANDROID_SERIAL
say() { echo "$*" | tee -a "$SAID"; }
shot() { adb exec-out screencap -p > "$OUT/crash-$1.png"; }
# What stands on the screen now. The last look is taken away first: one that fails is no look at an older screen.
look() { adb shell "rm -f /sdcard/crash-ui.xml; uiautomator dump /sdcard/crash-ui.xml > /dev/null 2>&1; cat /sdcard/crash-ui.xml 2> /dev/null" | tr -d '\r'; }
words() { look | grep -oE '(text|content-desc)="[^"]+"' | sed 's/^[a-z-]*="//; s/"$//' | paste -sd'|' | cut -c1-600; }
fail() { say "FAILED: $1"; say "   the screen says: $(words)"; shot failed; adb logcat -d -b crash | tail -60 > "$OUT/crash-buffer.txt"; exit 1; }
sql() { adb shell "sqlite3 -cmd '.timeout 10000' $DB \"$1\"" 2>&1 | tr -d '\r'; } # The app may be writing as it asks.
deck() { sql "select name || ' ' || main from deckEntity where id = 'rehearsal'"; }
opened() { adb shell monkey -p $APP -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1; }
runs() { adb shell pidof $APP | tr -d '\r'; }
# Whether <words> come to stand on the screen, in a minute.
stands() { local _; for _ in $(seq 20); do look | grep -qF -- "$1" && return 0; sleep 3; done; return 1; }
# <what its words are, a pattern>: pressed in its middle once it is there, and stands where the look before found it: a look takes
# seconds, and a note that goes meanwhile moves the one over it.
tap() {
  local at was= _
  for _ in $(seq 20); do
    at="$(look | python3 -c '
import re, sys, xml.etree.ElementTree as E
try: root = E.fromstring(sys.stdin.read())
except E.ParseError: sys.exit()
for n in root.iter("node"):
    if any(re.fullmatch(sys.argv[1], n.get(k) or "") for k in ("text", "content-desc")):
        a = list(map(int, re.findall(r"-?\d+", n.get("bounds"))))
        if a[2] > a[0] and a[3] > a[1]: print((a[0] + a[2]) // 2, (a[1] + a[3]) // 2); break
' "$1")"
    # shellcheck disable=SC2086 # Two numbers.
    if [ -n "$at" ] && [ "$at" = "$was" ]; then adb shell input tap $at; return 0; fi
    was="$at"
    [ -n "$at" ] || sleep 3
  done
  fail "\"$1\" never came"
}

adb root > /dev/null; adb wait-for-device; sleep 3
adb shell settings put global hide_error_dialogs 1
# Letters of their usual size, whatever a walk before this one left: with the largest the deck's counts are not shown.
adb shell settings put system font_scale 1.0
"$(dirname "$0")/no-network.sh" || fail "the emulator could not be taken off its network"
adb uninstall $APP > /dev/null 2>&1
adb install "$APK" | grep -q Success || fail "it would not install"
opened; sleep 25
for _ in $(seq 30); do [ "$(sql "select count(*) from deckEntity")" = 0 ] && break; sleep 3; done
adb shell am force-stop $APP
WENT="$(sql "insert into deckEntity(id, name, main, createdAtEpochMs, updatedAtEpochMs) values ('rehearsal', 'Rehearsal deck', '$CARDS', 1, 1)")"
[ -z "$WENT" ] || fail "the deck did not go in: $WENT"
# As someone who has been through the setup, with Auto save off.
sql "insert or replace into preferenceEntity(prefKey, prefValue) values ('neue.ui', '{\\\"start\\\":{\\\"seen\\\":\\\"999.0.0\\\"},\\\"autoSaveOn\\\":false}')"
OWNER="$(adb shell stat -c %u:%g /data/data/$APP | tr -d '\r')"
adb shell "chown -R $OWNER /data/data/$APP/databases; restorecon -R /data/data/$APP/databases"

opened
tap 'Rehearsal deck'; sleep 2
adb shell input keyevent KEYCODE_MOVE_END; adb shell input text '%sred'; sleep 2
stands 'text="Rehearsal deck red"' || fail "the deck was not renamed"
shot 1-renamed
# Saved already, or copied, it would prove nothing.
[ "$(deck)" = "Rehearsal deck $CARDS" ] || fail "the deck was saved before the crash: $(deck)"
[ -z "$(adb shell ls $FILES/recovered 2> /dev/null)" ] || fail "there is a copy before the crash"
WAS="$(runs)"; [ -n "$WAS" ] || fail "it does not run"
adb logcat -b crash -c; adb shell am crash $APP
for _ in $(seq 20); do [ "$(runs)" != "$WAS" ] && break; sleep 1; done
[ "$(runs)" != "$WAS" ] || fail "it did not crash"
adb logcat -d -b crash | grep "Process: $APP" > /dev/null || fail "it ended, and Android names no crash of it"
say "Android's word for it: $(adb logcat -d -b crash | tr -d '\r' | grep -oE 'android\.app\.[A-Za-z$]+(Exception|Error).*' | head -1)"
[ "$(deck)" = "Rehearsal deck $CARDS" ] || fail "the crash changed the deck in the library: $(deck)"
COPY="$(adb shell ls $FILES/recovered 2> /dev/null | tr -d '\r')"
grep -qE '^Rehearsal deck red [0-9]{8}-[0-9]{6}\.ydkx$' <<< "$COPY" || fail "the recovered folder holds: ${COPY:-nothing}"
TOLD="$(adb shell cat $FILES/operator/guard-restart.txt 2> /dev/null | tr -d '\r')"
[ "$TOLD" = "Your unsaved deck was kept as $COPY in the recovered folder." ] || fail "the next start is told: ${TOLD:-nothing}"
say "It crashed with the deck renamed and not saved, and left a copy: $COPY"

opened
# The crash's own screen first.
stands 'crashed last time it ran' || fail "the next start does not show the crash"
shot 2-its-crash
tap 'CONTINUE'
stands "Your unsaved deck was kept as $COPY in the recovered folder." || fail "the next start does not name the copy"
shot 3-the-copy-offered
say "The next start names it"
# Nobody answers, and it goes after its minute; the start after that offers it again.
# A look that failed is empty, and says nothing of it.
WENT=
for _ in $(seq 40); do
  SEEN="$(look)"
  if grep -qF '<node' <<< "$SEEN" && ! grep -qF "Your unsaved deck was kept" <<< "$SEEN"; then WENT=1; break; fi
  sleep 3
done
[ -n "$WENT" ] || fail "the offer never went"
adb shell am force-stop $APP; opened
stands "Your unsaved deck was kept as $COPY in the recovered folder." || fail "an offer nobody answered is not made again"
stands 'Dismiss' || fail "it cannot be put away"
shot 4-offered-again
say "Unanswered, it is offered again at the start after"
tap 'Open'
# The name's own field: the note's words hold the name too.
stands 'text="Rehearsal deck red"' || fail "Open did not bring the copy in"
stands 'Main 3' || fail "Open brought it in without its three cards"
shot 5-the-copy-opened
[ "$(deck)" = "Rehearsal deck $CARDS" ] || fail "Open changed the deck in the library: $(deck)"
# Saved, it is a deck of its own with its cards, and only then.
[ "$(sql "select count(*) from deckEntity")" = 1 ] || fail "opened, the copy was written into the library already"
adb shell input keycombination KEYCODE_CTRL_LEFT KEYCODE_S; OWN=
for _ in $(seq 10); do OWN="$(sql "select name || ' ' || main from deckEntity where id != 'rehearsal'")"; [ -n "$OWN" ] && break; sleep 1; done
[ "$OWN" = "Rehearsal deck red $CARDS" ] || fail "saved, the copy is: ${OWN:-nothing}"
[ "$(deck)" = "Rehearsal deck $CARDS" ] || fail "saving the copy changed the other deck: $(deck)"
shot 6-saved
for _ in $(seq 10); do adb shell ls $FILES/operator/guard-restart.txt > /dev/null 2>&1 || break; sleep 1; done
adb shell ls $FILES/operator/guard-restart.txt > /dev/null 2>&1 && fail "the word was answered, and is there still"
[ -n "$(runs)" ] || fail "it is gone"
say "Open brings it back with its three cards, saved it is a deck of its own, and the deck in the library is as it was"
