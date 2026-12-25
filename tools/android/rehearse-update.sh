#!/usr/bin/env bash
# The new key taken the way a person takes it: the app sees an update, fetches it and hands it to Android
# (docs/release/android-key.md). On this one emulator GitHub's names lead to update-server.py, whose certificate the
# emulator is made to trust for the run.
#
#   rehearse-update.sh <folder with today.apk, 1-old.apk, 2-rotated.apk, names.sed> <version of the rotated one> <from>
#
#   from  today  the app released today, unchanged
#         mended this branch's own build, which must not let Android ask which app is to open the update
#         always the same, on a device where today's app was once chosen "Always" for opening one
#         today-unsaved, mended-unsaved
#               those two, with Auto save off and three things half done as the update is pressed: a deck renamed, a web's
#               note and a message to Ai written on (B1092, B790). The first is 1.5.12 and must lose the deck's name,
#               or the walk proves nothing; this branch's must keep all three
#         mended-crash
#               no update: this branch's app ends in a crash with a deck renamed and not saved, and the next start must offer its
#               copy, open it, and leave the library's own as it was (B996)
set -uo pipefail
DIR="$1"; VERSION="$2"; FROM="${3%%-*}"; UNSAVED= CRASH=; case "$3" in *-unsaved) UNSAVED=yes ;; *-crash) CRASH=yes ;; esac; [ "$FROM" = mended ] && FIRST=1-old.apk || FIRST=today.apk; HERE="$(cd "$(dirname "$0")" && pwd)"; APP=com.kaiharimoto.mastertool
DB=/data/data/$APP/databases/kai_master_tool.db; SAID="$DIR/said-update.txt"; SHOTS="$DIR/update"; mkdir -p "$SHOTS"
say() { echo "$*" | tee -a "$SAID"; }
sql() { adb shell "sqlite3 $DB \"$1\"" 2>&1 | tr -d '\r'; }
code() { adb shell dumpsys package $APP | tr -d '\r' | grep -m1 -oE 'versionCode=[0-9]+'; }
shot() { adb exec-out screencap -p > "$SHOTS/$1.png"; }
fail() { say "FAILED: $1"; shot failed; adb shell cat /sdcard/ui.xml > "$SHOTS/failed.xml"; adb logcat -d | tail -400 > "$SHOTS/logcat.txt"; exit 1; }
# What stands on the screen now, into ui.xml. The last look is taken away first: one that fails is no look at an older screen.
look() { adb shell "rm -f /sdcard/ui.xml; uiautomator dump /sdcard/ui.xml > /dev/null 2>&1; touch /sdcard/ui.xml"; }
tap() { # <what its words or id match> <what it is>: pressed once it is on the screen
  local at
  for _ in $(seq 1 40); do
    look
    at="$(adb shell cat /sdcard/ui.xml | python3 -c '
import re, sys, xml.etree.ElementTree as E
try: root = E.fromstring(sys.stdin.read())
except E.ParseError: sys.exit()
for n in root.iter("node"):
    # Some installers give their button no id: then it is known by its word, on their own screen alone.
    named = "button1" in sys.argv[1] and "packageinstaller" in (n.get("package") or "") and re.fullmatch("(?i)update|install", n.get("text") or "")
    # A field with nothing in it says nothing of itself, not even the words that stand in it for a person.
    named = named or sys.argv[1] == "an empty field" and (n.get("class") or "").endswith("EditText") and not n.get("text")
    if named or any(re.fullmatch(sys.argv[1], n.get(k) or "") for k in ("text", "content-desc", "resource-id")):
        a = list(map(int, re.findall(r"-?\d+", n.get("bounds"))))
        if a[2] > a[0] and a[3] > a[1]: print((a[0] + a[2]) // 2, (a[1] + a[3]) // 2); break
' "$1")"
    [ -z "$CRASH" ] && adb shell cat /sdcard/ui.xml | grep -q 'crashed last time it ran' && fail "the app crashed: $(adb shell cat /sdcard/ui.xml | grep -oE 'java[a-zA-Z.]*(Error|Exception)[^&]{0,160}' | head -1)"
    if [ -n "$at" ]; then shot "$2"; say "   pressed: $2"; adb shell input tap $at; return 0; fi
    sleep 3
  done
  fail "$2 never came"
}

adb root > /dev/null; adb wait-for-device; sleep 3
# An app's memory is what Android was told as it started, and 16 MB when it was told nothing. An emulator says it late now and
# then, and the app dies of it: "growth limit 16777216", twice on Android 10 in run 51439904126, 1.5.7 as well as this branch's
# build. No device sold has so little, so it is said here, Android is started again, and what it was told is written down.
WAS="$(adb shell getprop dalvik.vm.heapsize | tr -d '\r')/$(adb shell getprop dalvik.vm.heapgrowthlimit | tr -d '\r')"
adb shell "setprop dalvik.vm.heapsize 512m; setprop dalvik.vm.heapgrowthlimit 256m; setprop sys.boot_completed 0; stop; start"
for _ in $(seq 1 60); do [ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1 ] && adb shell pm path android > /dev/null 2>&1 && break; sleep 3; done
[ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1 ] || { echo "Android did not start again"; exit 1; }
sleep 15; adb shell input keyevent 82 > /dev/null; adb shell settings put global hide_error_dialogs 1
say "Android $(adb shell getprop ro.build.version.release | tr -d '\r'), by the app's own updater, from: $FROM${UNSAVED:+, with work unsaved}${CRASH:+, a crash with a deck unsaved, and no update}"
say "   an app's memory: $(adb shell getprop dalvik.vm.heapgrowthlimit | tr -d '\r') of $(adb shell getprop dalvik.vm.heapsize | tr -d '\r'), was: $WAS"

# A certificate for GitHub's names, made here and trusted by this emulator alone.
W="$(mktemp -d)"
openssl req -x509 -newkey rsa:2048 -nodes -keyout "$W/ca.key" -out "$W/ca.pem" -days 2 -subj "/CN=Rehearsal" 2> /dev/null
openssl req -newkey rsa:2048 -nodes -keyout "$W/leaf.key" -out "$W/leaf.csr" -subj "/CN=github.com" 2> /dev/null
printf 'subjectAltName=DNS:github.com,DNS:api.github.com\n' > "$W/ext"
openssl x509 -req -in "$W/leaf.csr" -CA "$W/ca.pem" -CAkey "$W/ca.key" -CAcreateserial -days 2 -extfile "$W/ext" -out "$W/leaf.pem" 2> /dev/null
cat "$W/leaf.pem" "$W/leaf.key" > "$W/both.pem"
python3 "$HERE/update-server.py" "$DIR/2-rotated.apk" "$VERSION" "$W/both.pem" > "$DIR/server.txt" 2>&1 &
sleep 2; adb reverse tcp:443 tcp:8443 > /dev/null && kill -0 $! || fail "GitHub's stand-in did not start: $(tail -1 "$DIR/server.txt")"
HASH="$(openssl x509 -subject_hash_old -noout -in "$W/ca.pem")"
adb push "$W/ca.pem" /data/local/tmp/$HASH.0 > /dev/null
adb shell "printf '127.0.0.1 localhost\n127.0.0.1 github.com\n127.0.0.1 api.github.com\n' > /data/local/tmp/hosts
  mkdir -p /data/local/tmp/certs && cp /system/etc/security/cacerts/* /data/local/tmp/certs/ && cp /data/local/tmp/$HASH.0 /data/local/tmp/certs/
  mount -t tmpfs tmpfs /system/etc/security/cacerts && cp /data/local/tmp/certs/* /system/etc/security/cacerts/
  chown root:root /system/etc/security/cacerts/* && chmod 644 /system/etc/security/cacerts/* /data/local/tmp/hosts
  chcon u:object_r:system_file:s0 /system/etc/security/cacerts/* /data/local/tmp/hosts
  mount -o bind /data/local/tmp/hosts /system/etc/hosts"
# From Android 14 on the certificates are read elsewhere, in each program's own view of the disk: the one every app is born with.
adb shell 'if [ -d /apex/com.android.conscrypt/cacerts ]; then
  mount --bind /system/etc/security/cacerts /apex/com.android.conscrypt/cacerts
  for z in $(pidof zygote zygote64); do nsenter --mount=/proc/$z/ns/mnt -- /system/bin/mount --bind /system/etc/security/cacerts /apex/com.android.conscrypt/cacerts; done
fi'

adb install -r "$DIR/$FIRST" | grep -q Success || fail "the first app would not install"
adb shell appops set $APP REQUEST_INSTALL_PACKAGES allow
adb shell monkey -p $APP -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1; sleep 25
for _ in $(seq 1 30); do [ "$(sql "select count(*) from deckEntity")" = 0 ] && break; sleep 3; done
adb shell am force-stop $APP
SAIDSQL="$(sql "insert into deckEntity(id, name, main, createdAtEpochMs, updatedAtEpochMs) values ('rehearsal', 'Rehearsal deck', '900000001,900000001,900000002', 1, 1)")"; [ -z "$SAIDSQL" ] || fail "the deck did not go in: $SAIDSQL"
# As someone who has been through the setup already.
sql "insert or replace into preferenceEntity(prefKey, prefValue) values ('neue.ui', '{\\\"start\\\":{\\\"seen\\\":\\\"999.0.0\\\"}}')"
if [ -n "$UNSAVED$CRASH" ]; then
  # Auto save off; a web with a note; and Ai with a connection to nowhere, so that its box is there to write in.
  sql "insert or replace into preferenceEntity(prefKey, prefValue) values ('neue.ui', '{\\\"start\\\":{\\\"seen\\\":\\\"999.0.0\\\"},\\\"autoSaveOn\\\":false,\\\"ai\\\":{\\\"enabled\\\":true,\\\"connections\\\":[{\\\"id\\\":\\\"one\\\",\\\"provider\\\":\\\"compatible\\\",\\\"label\\\":\\\"Paper Lamp\\\",\\\"model\\\":\\\"lamp\\\",\\\"baseUrl\\\":\\\"http://127.0.0.1:9/v1\\\"}],\\\"active\\\":\\\"one\\\"}}')"
  sql "insert or replace into preferenceEntity(prefKey, prefValue) values ('neue.webs', '{\\\"webs\\\":[{\\\"id\\\":\\\"lamps\\\",\\\"name\\\":\\\"Lamps\\\",\\\"notes\\\":\\\"Room of lamps\\\"}]}')"
fi
OWNER="$(adb shell stat -c %u:%g /data/data/$APP | tr -d '\r')"; adb shell "chown -R $OWNER /data/data/$APP/databases; restorecon -R /data/data/$APP/databases"
say "The app it begins with: $(code)"
adb shell monkey -p $APP -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1
asks() { look; adb shell cat /sdcard/ui.xml | grep -q 'android:id/resolver_list\|android:id/button_once'; }
handed() { # the file has come and something of Android's is on the screen over the app
  for _ in $(seq 1 60); do
    look
    adb shell cat /sdcard/ui.xml | grep -qE 'package="(android|com\.(google\.)?android\.packageinstaller)"' && return 0
    sleep 2
  done
  fail "nothing took the file"
}
if [ "$FROM" = always ]; then
  tap 'Update([ …].*)?' "0-update"; tap 'Download' "0-download"; handed; asks || fail "Android did not ask"
  tap 'Neue Master Tool' "0-neue-chosen"; tap 'android:id/button_always' "0-always"; sleep 5
  adb shell am force-stop $APP; adb install -r "$DIR/1-old.apk" | grep -q Success || fail "this branch's build would not install"
  say "This branch's build over it: $(code)"
  adb shell monkey -p $APP -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1
fi
keys() { adb shell input keycombination KEYCODE_CTRL_LEFT "$1"; sleep 3; }
written() { # <what it stands in> <its words> <what it is> <what stands there then>: written at its end, and the keyboard put away
  tap "$1" "$3"; sleep 2; adb shell input keyevent KEYCODE_MOVE_END; adb shell input text "$2"; sleep 2; adb shell input keyevent KEYCODE_BACK; sleep 2
  local _; for _ in 1 2 3; do look; adb shell cat /sdcard/ui.xml | grep -qF "text=\"$4\"" && return 0; sleep 2; done
  fail "$3: \"$4\" does not stand there"
}
deck() { sql "select name || ' ' || main from deckEntity where id = 'rehearsal'"; }
note() { sql "select prefValue from preferenceEntity where prefKey = 'neue.webs'" | python3 -c 'import json, sys; print(json.load(sys.stdin)["webs"][0]["notes"])' 2> /dev/null; }
half() { adb shell cat /data/data/$APP/files/ai/run/unsent.json 2> /dev/null | tr -d '\r'; }
CARDS=900000001,900000001,900000002
if [ -n "$CRASH" ]; then
  AT=/data/data/$APP/files
  kept() { adb shell "ls $AT/recovered 2> /dev/null" | tr -d '\r'; }
  word() { adb shell "cat $AT/operator/guard-restart.txt 2> /dev/null" | tr -d '\r'; }
  pid() { adb shell pidof $APP | tr -d '\r'; }
  # The app is not left: that would save the deck.
  written 'Rehearsal deck' '%sred' "1-the-deck-renamed" "Rehearsal deck red"
  [ "$(deck)" = "Rehearsal deck $CARDS" ] || fail "the deck was saved before the crash: $(deck)"
  [ -z "$(kept)$(word)" ] || fail "a copy was there before the crash: $(kept) $(word)"
  WAS="$(pid)"; [ -n "$WAS" ] || fail "the app is not open"
  adb logcat -b crash -c; adb shell am crash $APP
  for _ in $(seq 1 15); do [ "$(pid)" != "$WAS" ] && break; sleep 2; done
  [ "$(pid)" != "$WAS" ] || fail "the app did not end"
  adb logcat -d -b crash | grep "Process: $APP" > /dev/null || fail "the app ended, and Android names no crash of it"
  say "   it crashed: $(adb logcat -d -b crash | tr -d '\r' | grep -oE 'android\.app\.[A-Za-z$]+(Exception|Error).*' | head -1)"
  NAME="$(kept)"
  grep -qxE 'Rehearsal deck red [0-9]{8}-[0-9]{6}\.ydkx' <<< "$NAME" || fail "no copy of the deck, or more than it: ${NAME:-nothing}"
  [ "$(word)" = "Your unsaved deck was kept as $NAME in the recovered folder." ] || fail "the next start is told: $(word)"
  [ "$(deck)" = "Rehearsal deck $CARDS" ] || fail "the library's deck is not as it was: $(deck)"
  say "   kept beside the library: $NAME"
  adb shell monkey -p $APP -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1
  tap 'CONTINUE' "2-what-crashed"
  # The note, and Open beside it: it stands for a minute.
  for _ in $(seq 1 20); do look; adb shell cat /sdcard/ui.xml | grep -qF "kept as $NAME in the recovered folder" && break; sleep 1; done
  adb shell cat /sdcard/ui.xml | grep -qF "kept as $NAME in the recovered folder" || fail "the next start does not say what was kept"
  say "   the next start says so"
  tap 'Open' "3-the-note"; sleep 3; look; shot 4-opened
  adb shell cat /sdcard/ui.xml | grep -qF 'text="Rehearsal deck red"' || fail "the copy is not on the builder"
  # The library still has the old one alone; saved, the copy is a deck of its own, with its cards.
  [ "$(sql "select count(*) from deckEntity")" = 1 ] || fail "opened, the copy was written into the library already"
  keys KEYCODE_S; OWN=
  for _ in $(seq 1 10); do OWN="$(sql "select name || ' ' || main from deckEntity where id != 'rehearsal'")"; [ -n "$OWN" ] && break; sleep 1; done
  shot 5-saved
  [ "$OWN" = "Rehearsal deck red $CARDS" ] || fail "saved, the copy is: ${OWN:-nothing}"
  [ "$(deck)" = "Rehearsal deck $CARDS" ] || fail "the library's own deck was changed: $(deck)"
  [ -z "$(word)" ] || fail "the word was answered, and is said again at the next start: $(word)"
  say "   opened and saved it is a deck of its own: $OWN"
  say "   the library's own is as it was: $(deck)"
  exit 0
fi
if [ -n "$UNSAVED" ]; then
  written 'Rehearsal deck' '%sred' "1a-the-deck-renamed" "Rehearsal deck red"
  keys KEYCODE_4; written 'Room of lamps' '%sblue' "1b-a-note" "Room of lamps blue"
  keys KEYCODE_I; written 'an empty field' 'Half%sa%squestion' "1c-half-a-message" "Half a question"
  shot 1d-half-done; adb shell input keyevent KEYCODE_BACK; sleep 2; keys KEYCODE_1
  # Written down already, the deck would prove nothing.
  [ "$(deck)" = "Rehearsal deck $CARDS" ] || fail "the deck was saved before the update was pressed: $(deck)"
  say "   half done: the deck renamed and not saved, a note and a message to Ai written on"
  # These two may be written by themselves before the press, and then it is the deck alone that says what the update does.
  say "   on the disk before the update is pressed: the note \"$(note)\", the message \"$(half)\""
fi
tap 'Update([ …].*)?' "1-update"
tap 'Download' "2-download"
handed
if asks; then
  say "   Android asks which app is to open it"; [ "$FROM" = today ] || fail "Android asked"
  tap 'Package installer' "3a-package-installer"; tap 'android:id/button_once' "3b-just-once"
fi
tap 'android:id/button1|com\.(google\.)?android\.packageinstaller:id/(ok_button|install_button)' "3-androids-own-install"
for _ in $(seq 1 30); do [ "$(code)" = versionCode=119902 ] && break; sleep 3; done
[ "$(code)" = versionCode=119902 ] || fail "the update did not go in: $(code)"
say "After it: $(code)"
say "   certificate: $(adb shell dumpsys package $APP | tr -d '\r' | grep -m1 'signatures=PackageSignatures' | sed -f "$DIR/names.sed" | sed -E 's/^ *signatures=PackageSignatures\{[^ ]* //; s/\}$//')"
# Its own screen finished and put away first: an app opened while it still works is closed again.
sleep 10; adb shell input keyevent KEYCODE_HOME; adb shell am force-stop $APP; adb logcat -b all -c; sleep 3
adb shell monkey -p $APP -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1; sleep 25; shot 4-after
if [ -z "$(adb shell pidof $APP | tr -d '\r')" ]; then
  # A slow device shows the new version at once and goes on compiling it, and closes the app when the new files take the old
  # ones' place. Seen on Android 10 in run 51437020472, 23 December, the update pressed at 21:12:21 and the app opened at 21:12:38:
  #   21:13:03.518 dex2oat : dex2oat took 41.023s
  #   21:13:03.562 ActivityManager: Force stopping com.kaiharimoto.mastertool appid=10146 user=0: pkg removed
  #   21:13:03.562 ActivityManager: Killing 7367:com.kaiharimoto.mastertool/u0a146 (adj 0): stop com.kaiharimoto.mastertool
  # Only where the system says so itself is the app opened again, as a person would. Closed for any other reason, it fails.
  adb logcat -d -b crash | grep -q "$APP" && fail "it crashes: $(adb logcat -d -b crash | grep -E 'Error|Exception' | head -1)"
  WHY="$(adb logcat -d | tr -d '\r' | grep -E "Force stopping $APP .*(pkg removed|installPackageLI|replace)" | tail -1)"
  [ -n "$WHY" ] || fail "it is not open, and Android does not say why"
  say "   closed once by Android as the install ended, opened again: $WHY"; sleep 30
  adb shell monkey -p $APP -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1; sleep 25; shot 4-after
fi
[ -n "$(adb shell pidof $APP | tr -d '\r')" ] || fail "it does not open"
if [ -n "$UNSAVED" ]; then
  # Ai's box as a person finds it, the panel opened where the app did not open with it.
  box() { look; adb shell cat /sdcard/ui.xml | grep -qF 'text="Half a question"'; }
  BOX=; for _ in 1 2 3; do box && { BOX="Half a question"; break; }; done
  [ -n "$BOX" ] || { keys KEYCODE_I; for _ in 1 2 3 4 5; do box && { BOX="Half a question"; break; }; sleep 2; done; }
  shot 5-ais-box
fi
say "   it opens"; adb shell am force-stop $APP
if [ -n "$UNSAVED" ]; then
  lost=
  is() { if [ "$2" = "$3" ]; then say "   $1 is there: $2"; else say "   $1 IS GONE: ${2:-nothing} stands there"; lost="$lost$1, "; fi; }
  is "the deck, by its new name and with its cards" "$(deck)" "Rehearsal deck red $CARDS"
  DECK="$lost"
  is "the note" "$(note)" "Room of lamps blue"
  is "the half message on the disk" "$(half | grep -o 'Half a question' | head -1)" "Half a question"
  is "the half message in Ai's box" "$BOX" "Half a question"
  say "   what the screen says then: $(adb shell cat /sdcard/ui.xml | grep -oE 'text="[^"]+"' | sed 's/^text="//; s/"$//' | paste -sd'|' | cut -c1-400)"
  if [ "$FROM" = today ]; then
    # The version it begins with is one known to lose the deck's name. Where it does not, this walk does not show what it is for,
    # and the other one's yes is worth nothing.
    [ -n "$DECK" ] || fail "the version before the mend kept the deck's name too, so the two prove nothing"
    [ "$(deck)" = "Rehearsal deck $CARDS" ] || fail "more than the new name is gone: $(deck)"
  else
    [ -z "$lost" ] || fail "this branch's app lost what was half done: ${lost%, }"
  fi
  exit 0
fi
KEPT="$(sql "select name || ' ' || main from deckEntity where id = 'rehearsal'")"
[ "$KEPT" = "Rehearsal deck 900000001,900000001,900000002" ] || fail "the deck is not there: $KEPT"
say "   the deck is there"
