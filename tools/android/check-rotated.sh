#!/usr/bin/env bash
# What each Android will read of a release signed with both keys, asked of the file itself (docs/release/android-key.md).
#
#   tools/android/check-rotated.sh <the apk> <the version it must be>
#
#   OLD_SHA256, NEW_SHA256   the prints of the two certificates
#
# Android 8 goes by the old key, Android 9 and later by the new one. An APK that says anything else cannot go over an installed
# copy, or could be replaced by anybody's.
set -euo pipefail
apk=$1 version=$2 app=com.kaiharimoto.mastertool
for print in "${OLD_SHA256:?}" "${NEW_SHA256:?}"; do
  [[ "$print" =~ ^[0-9a-f]{64}$ ]] || { echo "::error::Not a print, which is 64 small letters and digits with no colons"; exit 1; }
done
[ "$OLD_SHA256" != "$NEW_SHA256" ] || { echo "::error::The new key's print is the old one's"; exit 1; }
[[ "$version" =~ ^([0-9]{1,3})\.([0-9]{1,2})\.([0-9]{1,2})$ ]] || { echo "::error::Not a version: 1.2.3 is"; exit 1; }
code=$((100000 + 10#${BASH_REMATCH[1]} * 10000 + 10#${BASH_REMATCH[2]} * 100 + 10#${BASH_REMATCH[3]}))
tools=$(find "$ANDROID_HOME/build-tools" -mindepth 1 -maxdepth 1 | sort -V | tail -1)
seen() { "$tools/apksigner" verify --min-sdk-version "$1" --max-sdk-version "$1" --print-certs "$apk" | grep 'certificate SHA-256' | grep -oE '[0-9a-f]{64}' | sort -u; }
for api in 26 27 28 29 30 31 32 33 34 35 36 37; do
  if [ "$api" -lt 28 ]; then print=$OLD_SHA256 key=old; else print=$NEW_SHA256 key=new; fi
  # On a line of its own, or a failure of apksigner's after it said the right thing would be lost.
  now=$(seen "$api") || { echo "::error::apksigner does not vouch for it at API $api"; exit 1; }
  [ "$now" = "$print" ] || { echo "::error::API $api would not see the $key key"; exit 1; }
done
said=$("$tools/aapt2" dump badging "$apk" | sed -n 1p)
[[ "$said" == "package: name='$app' versionCode='$code' versionName='$version'"* ]] || { echo "::error::Not the app that was asked for: $said"; exit 1; }
echo "Both keys, $app $version ($code)."
