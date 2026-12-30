#!/usr/bin/env bash
# Has both apps' releases sign with the new Android key as well as the old one: both patches go in, with the print of kai's key in them, or
# neither does (docs/release/android-key.md). It changes the working tree and commits nothing.
#
#   tools/android/take-new-key.sh <the print of the new key, as keytool or the check's run shows it>
#
# The print is public. The key and its password are asked for by nothing here.
set -euo pipefail
cd "$(dirname "$0")/../.."
print=$(tr -d ': ' <<< "${1:?the print of the new key}" | tr 'A-F' 'a-f')
[[ "$print" =~ ^[0-9a-f]{64}$ ]] || { echo "take-new-key: a print is 64 letters and digits, with or without colons" >&2; exit 1; }
[ "$print" != 0bb9cc076e3ac23330e27c87711ec34ca917d8c2471385c6a6b550e1301cb22c ] || { echo "take-new-key: that is the old key's" >&2; exit 1; }
patches=() workflows=()
for patch in docs/release/release-yml.patch docs/release/rust-release-sign.patch; do
  [ -e "$patch" ] || { echo "take-new-key: $patch is not there: the new key is in already?" >&2; exit 1; }
  workflow=$(sed -n 's#^+++ b/\(\.github/.*\)#\1#p' "$patch")
  # Once the Kotlin app is out of the tree there is one release left to teach.
  [ -e "$workflow" ] || { echo "take-new-key: no $workflow any more, so its patch goes unused"; continue; }
  patches+=("$patch") workflows+=("$workflow")
done
# The key's own patch ends the start by a tag, in the same lines.
by_hand=docs/release/release-by-hand.patch
if [ -e "$by_hand" ] && git apply --check -R "$by_hand" 2> /dev/null; then git apply -R "$by_hand"; fi
both=$(mktemp)
trap 'rm -f "$both"' EXIT
sed "s/KAIS-PRINT-IN-SMALL-LETTERS-WITHOUT-COLONS/$print/" "${patches[@]}" > "$both"
git apply --check "$both"
git apply "$both"
rm -f docs/release/release-yml.patch docs/release/rust-release-sign.patch "$by_hand"
! grep -n 'KAIS-PRINT' "${workflows[@]}" || { echo "take-new-key: a place for the print is left" >&2; exit 1; }
# The release has a job more, which has to have passed in its trial (tools/release/passed.py).
python3 -I tools/release/passed-try.py --write
echo "take-new-key: in, with the print $print. Look at git diff, run cargo test -p xtask, and commit it all as one."
