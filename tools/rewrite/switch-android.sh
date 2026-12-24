#!/usr/bin/env bash
# The switch on Android, on an emulator (docs/release/INSTALLERS.md):
#   switch-android.sh <the Kotlin .apk> <the Rust .apk under its id> <a report to write>
# It removes Neue and every deck in it first, so it runs only on an emulator made to be thrown away: NEUE_THROWAWAY=1, and the
# device says that it is one.
set -euo pipefail
[ "${NEUE_THROWAWAY:-}" = 1 ] || { echo "NEUE_THROWAWAY=1 says this device may be changed"; exit 2; }
kotlin=$1 rust=$2 report=$3
id=com.kaiharimoto.mastertool

say() { echo "$*"; echo "- $*" >> "$report"; }
fail() { say "**FAILED: $***"; exit 1; }
of() { adb shell dumpsys package "$id" | tr -d '\r' | sed -n "s/^ *$1=\([^ ]*\).*/\1/p" | head -1; }
since() { adb shell dumpsys package "$id" | tr -d '\r' | sed -n 's/^ *firstInstallTime=//p' | head -1; }
front() { adb shell cmd package resolve-activity --brief -c android.intent.category.LAUNCHER "$id" | tr -d '\r' | tail -1; }

adb wait-for-device
[ "$(adb shell getprop ro.kernel.qemu | tr -d '\r')" = 1 ] || [ "$(adb shell getprop ro.boot.qemu | tr -d '\r')" = 1 ] ||
  { echo "This is no emulator: nothing was done to it."; exit 2; }
adb uninstall "$id" > /dev/null 2>&1 || true
adb install "$kotlin" > /dev/null
door=$(front) first=$(since) code=$(of versionCode)
say "Kotlin installed: version code $code, opened by \`$door\`"
adb shell am start -W -n "$door" > /dev/null
sleep 20
adb shell am force-stop "$id"

adb install -r "$rust" > /dev/null || fail "Android refused the Rust app over the Kotlin one"
[ "$(since)" = "$first" ] || fail "it was installed anew, and not over the old one: the data is gone"
[ "$(of versionCode)" -gt "$code" ] || fail "its version code is $(of versionCode)"
[ "$(front)" = "$door" ] || fail "it is opened by $(front): an icon on a home screen is lost"
say "The Rust app over it: version code $(of versionCode), the same installation and data, the same launcher entry"
adb logcat -c
adb shell am start -W -n "$door" > /dev/null
sleep 10
adb shell pidof "$id" > /dev/null || fail "the Rust app did not stay open: $(adb logcat -d -b crash | head -20)"
say "The Rust app opens"
# The emulator's own system lets its shell see an app's files; a person's device lets nobody.
adb root > /dev/null; adb wait-for-device
at=/data/data/$id
for _ in $(seq 60); do
  by=$(adb shell cat "$at/files/backups/taken-by.txt" 2> /dev/null | tr -d '\r' || true)
  [ -n "$by" ] && break
  sleep 1
done
rust_is=$(of versionName)
[ "$by" = "$rust_is" ] || { adb logcat -d -s NeueStart | tail -20; adb shell find "$at/files" "$at/databases" | head -60; fail "the Rust app did not take the Kotlin app's data over (${by:-nothing said})"; }
adb shell ls "$at/databases/kai_master_tool.db" > /dev/null || fail "the library is not where the Kotlin app kept it"
kept=$(adb shell find "$at/files/backups" -name kai_master_tool.db | tr -d '\r' | head -1)
[ -n "$kept" ] || fail "no copy of the library was made first"
[ -z "$(adb shell find "$at/files" -name 'neue-rs-*' | tr -d '\r')" ] || fail "the preview's own files are among them"
say "It opened the Kotlin app's own data where Android keeps it, a copy made first: \`${kept#"$at/"}\`"

if out=$(adb install -r "$kotlin" 2>&1); then fail "Android let an older version over a newer one"; fi
say "The Kotlin APK over it is refused, as expected: \`$(echo "$out" | grep -o 'INSTALL_FAILED[A-Z_]*' | head -1)\`"
