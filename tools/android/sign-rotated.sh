#!/usr/bin/env bash
# Signs an APK with the new key and hands the app over to it from the old one (docs/release/android-key.md).
#
#   tools/android/sign-rotated.sh <in.apk> <out.apk>
#
#   OLD_KS, OLD_ALIAS, OLD_PASS   the key every installed copy knows: the committed one, and public
#   NEW_KS, NEW_ALIAS, NEW_PASS   the new key. Its password is read from the environment and never printed
#   NEW_SHA256                    the print the new certificate must have, or empty in a rehearsal
#
# Android 8 cannot read a handing over, so it goes on seeing the old key; Android 9 and later see the new one.
set -euo pipefail
IN="$1"; OUT="$2"
: "${OLD_KS:?}" "${OLD_ALIAS:?}" "${OLD_PASS:?}" "${NEW_KS:?}" "${NEW_ALIAS:?}" "${NEW_PASS:?}"
export OLD_PASS NEW_PASS
FIRST_ROTATED=28 # Android 9
TOOLS="$(find "$ANDROID_HOME/build-tools" -mindepth 1 -maxdepth 1 | sort -V | tail -1)"
SCRATCH="$(mktemp -d)"; trap 'rm -rf "$SCRATCH"' EXIT

print_of() { keytool -exportcert -keystore "$1" -alias "$2" -storepass:env "$3" 2>/dev/null | sha256sum | cut -d' ' -f1; }
OLD_PRINT="$(print_of "$OLD_KS" "$OLD_ALIAS" OLD_PASS)"
NEW_PRINT="$(print_of "$NEW_KS" "$NEW_ALIAS" NEW_PASS)"
NOTHING="$(sha256sum < /dev/null | cut -d' ' -f1)"
[ "$OLD_PRINT" != "$NOTHING" ] && [ "$NEW_PRINT" != "$NOTHING" ] || { echo "::error::A key could not be opened"; exit 1; }
[ "$OLD_PRINT" != "$NEW_PRINT" ] || { echo "::error::The new key is the old one"; exit 1; }
if [ -n "${NEW_SHA256:-}" ] && [ "$NEW_PRINT" != "$NEW_SHA256" ]; then echo "::error::The new key is not the one expected"; exit 1; fi

# What the old key may still do once the new one has taken over:
#   installed-data  yes: without it Android refuses the update that brings the new key, and the decks with it
#   rollback        no: with it, whoever holds the old key could take the app back
#   shared-uid      no: the app shares its user id with no other app
#   permission      yes: the app declares one permission of its own (AndroidX's, for receivers no other app may call), and
#                   without this Android 10 and later refuse the update for declaring it again (the rehearsal of 2026-12).
#                   What it leaves: an app signed with the old key may be given that one permission
#   auth            no: the app keeps no accounts for others
"$TOOLS/apksigner" rotate --out "$SCRATCH/lineage" \
  --old-signer --ks "$OLD_KS" --ks-key-alias "$OLD_ALIAS" --ks-pass env:OLD_PASS \
    --set-installed-data true --set-rollback false --set-shared-uid false --set-permission true --set-auth false \
  --new-signer --ks "$NEW_KS" --ks-key-alias "$NEW_ALIAS" --ks-pass env:NEW_PASS

"$TOOLS/apksigner" sign --out "$OUT" --lineage "$SCRATCH/lineage" --rotation-min-sdk-version "$FIRST_ROTATED" \
  --v4-signing-enabled false \
  --ks "$OLD_KS" --ks-key-alias "$OLD_ALIAS" --ks-pass env:OLD_PASS \
  --next-signer --ks "$NEW_KS" --ks-key-alias "$NEW_ALIAS" --ks-pass env:NEW_PASS "$IN"

# What each Android will read, asked of the file itself.
seen() { "$TOOLS/apksigner" verify --min-sdk-version "$1" --max-sdk-version "$2" --print-certs "$OUT" | grep -i 'certificate SHA-256' | grep -oE '[0-9a-f]{64}' | sort -u; }
[ "$(seen 26 27)" = "$OLD_PRINT" ] || { echo "::error::Android 8 would not see the old key"; exit 1; }
for api in 28 30 33 36; do [ "$(seen $api $api)" = "$NEW_PRINT" ] || { echo "::error::Android API $api would not see the new key"; exit 1; }; done
"$TOOLS/apksigner" lineage --in "$OUT" --print-certs > "$SCRATCH/said"
# Asked of the finished file too: what the old key, the first in the lineage, may still do.
MAY="$(grep 'capability' "$SCRATCH/said" | sed -n 1,5p | sed -E 's/^Has (.*) capability *: /\1=/' | paste -sd, -)"
[ "$MAY" = "installed data=true,shared UID=false,permission=true,rollback=false,auth=false" ] || { echo "::error::The old key may do something else than it should: $MAY"; exit 1; }
grep -E 'Signer #|SHA-256|capability' "$SCRATCH/said"
echo "Signed: Android 8 sees $OLD_PRINT, Android 9 and later $NEW_PRINT."
