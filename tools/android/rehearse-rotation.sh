#!/usr/bin/env bash
# The handing over of the signing key, walked on one emulator (docs/release/android-key.md). It is given a folder holding
# five builds, each with a higher versionCode than the last:
#   1-old.apk          signed as every release so far is
#   2-rotated.apk      the first with the new key (sign-rotated.sh)
#   3-old-alone.apk    signed by the old key alone, as anyone could
#   4-rotated.apk      the next release with the new key
#   5-new-alone.apk    signed by the new key with no handing over
# and names.sed, which names each certificate by the number Android shows for it.
# What each Android says is written to <folder>/said-<api>.txt, and a step that does not go as expected fails the run.
set -uo pipefail
"$(dirname "$0")/emulator-only.sh" || exit 2
DIR="$1"; APP=com.kaiharimoto.mastertool; DB=/data/data/$APP/databases/kai_master_tool.db
API="$(adb shell getprop ro.build.version.sdk | tr -d '\r')"; SAID="$DIR/said-$API.txt"; WRONG=0
say() { echo "$*" | tee -a "$SAID"; }
sql() { adb shell "sqlite3 $DB \"$1\"" 2>&1 | tr -d '\r'; }

start() { # the app opens and is still there half a minute on
  adb logcat -b crash -c; adb shell monkey -p $APP -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1
  sleep 30
  if [ -n "$(adb shell pidof $APP | tr -d '\r')" ] && ! adb logcat -d -b crash | grep -q "$APP"; then say "   it opens"; else say "   IT DOES NOT OPEN"; WRONG=1; adb logcat -d -b crash | head -40; fi
}
deck() {
  adb shell am force-stop $APP
  local kept; kept="$(sql "select name || ' ' || main from deckEntity where id = 'rehearsal'")"
  if [ "$kept" = "Rehearsal deck 900000001,900000001,900000002" ]; then say "   the deck is there"; else say "   THE DECK IS NOT THERE: $kept"; WRONG=1; fi
}
shown() { # the certificate the device holds the app to now, and those it had before
  local line; line="$(adb shell dumpsys package $APP | tr -d '\r' | grep -m1 'signatures=PackageSignatures')"
  say "   certificate: $(sed -f "$DIR/names.sed" <<< "$line" | sed -E 's/^ *signatures=PackageSignatures\{[^ ]* //; s/\}$//')"
}
put() { # <apk> <taken|refused> <what it is>
  local out took; out="$(adb install -r "$DIR/$1" 2>&1 | tr -d '\r' | grep -E 'Success|Failure|INSTALL_' | head -1)"
  case "$out" in *Success*) took=taken ;; *) took=refused ;; esac
  say "$3: $took${out:+ ($out)}"
  if [ "$took" != "$2" ]; then say "   EXPECTED $2"; WRONG=1; fi
  say "   on the device: $(adb shell dumpsys package $APP | tr -d '\r' | grep -m1 -oE 'versionCode=[0-9]+')"
  shown
  [ "$took" = taken ] || return 0
  start; [ -n "${EMPTY:-}" ] || deck
}

adb root > /dev/null; adb wait-for-device; sleep 3
say "Android $(adb shell getprop ro.build.version.release | tr -d '\r'), API $API"
adb uninstall $APP > /dev/null 2>&1
EMPTY=yes put 1-old.apk taken "Today's app, by the old key"
adb shell am force-stop $APP
sql "insert into deckEntity(id, name, main, createdAtEpochMs, updatedAtEpochMs) values ('rehearsal', 'Rehearsal deck', '900000001,900000001,900000002', 1, 1)"
OWNER="$(adb shell stat -c %u:%g /data/data/$APP | tr -d '\r')"; adb shell "chown -R $OWNER /data/data/$APP/databases; restorecon -R /data/data/$APP/databases"
deck
# Android 9 is API 28: before it, a system reads no handing over and goes on trusting the old key.
if [ "$API" -ge 28 ]; then OLD=refused; NEW=taken; else OLD=taken; NEW=refused; fi
put 2-rotated.apk taken "The update that brings the new key"
put 3-old-alone.apk $OLD "A newer one by the old key alone"
put 4-rotated.apk taken "The next update by the new key"
put 5-new-alone.apk $NEW "A newer one by the new key with no handing over"
adb uninstall $APP > /dev/null 2>&1
EMPTY=yes put 4-rotated.apk taken "On a device that never had the app"
exit $WRONG
