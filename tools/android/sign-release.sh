#!/usr/bin/env bash
# The one step of a release that opens the new key: what the build handed over, looked at, signed with both keys, and looked at
# again (docs/release/android-key.md). rust-release.yml's `sign` job runs it, and the rehearsal, which is why it is a script.
#
#   tools/android/sign-release.sh <the folder the build handed over> <the version> <the apk to write>
#
#   BUILT        the SHA-256 the build said of its APK
#   KEYSTORE     the new key's file, as base64; NEW_PASS its password. Neither is printed, and the file is gone at the end
#   NEW_SHA256   the print of the new key, as kai's own computer said it
#
# The build ran code from many places. What it made is only a file to be signed: the folder must hold one APK and nothing else, of
# the sum it said, before the key is opened.
set -euo pipefail
umask 077
in=$1 version=$2 out=$3 root=$(cd "$(dirname "$0")/../.." && pwd)
[[ "${NEW_SHA256:-}" =~ ^[0-9a-f]{64}$ ]] || { echo "::error::The new key's print is not filled in"; exit 1; }
name="kai-master-tool-$version.apk"
[ "$(find "$in" -mindepth 1 -printf '%y %P\n')" = "f $name" ] || { echo "::error::The build handed over something other than $name"; exit 1; }
[[ "${BUILT:-}" =~ ^[0-9a-f]{64}$ ]] || { echo "::error::The build said no sum"; exit 1; }
sha256sum --check --strict <<< "$BUILT  $in/$name"
[ -n "${KEYSTORE:-}" ] && [ -n "${NEW_PASS:-}" ] || { echo "::error::The new key is not in the environment android-signing"; exit 1; }

keys=$(mktemp -d)
trap 'rm -rf "$keys"' EXIT
printf '%s' "$KEYSTORE" | base64 -d > "$keys/new.p12" || { echo "::error::ANDROID_NEW_KEYSTORE is not the file's base64"; exit 1; }
unset KEYSTORE
export NEW_PASS
keytool -list -keystore "$keys/new.p12" -storepass:env NEW_PASS -alias neue-android > /dev/null 2>&1 || { echo "::error::The new key could not be opened: its password, or its name neue-android"; exit 1; }
export NEW_KS="$keys/new.p12" NEW_ALIAS=neue-android NEW_PASS NEW_SHA256
export OLD_KS="$root/app/androidApp/keystore/kai-master-tool.jks" OLD_ALIAS=kai-master-tool
OLD_PASS=$(sed -n 's/^mastertool.storePassword=//p' "$root/app/gradle.properties")
export OLD_PASS
"$root/tools/android/sign-rotated.sh" "$in/$name" "$keys/$name"
OLD_SHA256=0bb9cc076e3ac23330e27c87711ec34ca917d8c2471385c6a6b550e1301cb22c "$root/tools/android/check-rotated.sh" "$keys/$name" "$version"
# Written only now: what stands at <the apk to write> has passed.
install -m644 "$keys/$name" "$out"
