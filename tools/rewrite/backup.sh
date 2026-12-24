#!/usr/bin/env bash
# A backup made by the Rust app, restored by the Kotlin app (docs/rust/R8.md): the Rust app puts back a backup the Kotlin app made,
# makes one of its own of it, and Kotlin's own BackupCenter restores that one and is held to what the first one held, a Heavy Swarm
# campaign that must wait for its person among it.
#
#   tools/rewrite/backup.sh [folder]    <folder>/rust-wrote.nmtbackup, the Rust app's; a temporary folder where none is named
#
# Everything in it is made up. No Android SDK is needed (tools/rewrite/neue-tests.sh, which must not run twice at once).
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
if [ $# = 0 ]; then
    at="$(mktemp -d)"
    trap 'rm -rf "$at"' EXIT
elif [ $# = 1 ]; then
    mkdir -p "$1"
    at="$(cd "$1" && pwd)"
else
    sed -n '2,8p' "$0"
    exit 2
fi

(cd "$root/rust" && cargo xtask backup-out "$at")
export NEUE_BACKUP_IN="$at/rust-wrote.nmtbackup"
said="$at/kotlin.said"
rm -f "$said"
export NEUE_BACKUP_SAID="$said"
"$root/tools/rewrite/neue-tests.sh" '*BackupRoundTripTest.aBackupTheRustPreviewMade'
# The test does nothing where it is not told of a backup, and passes: what it says is what counts.
[ -s "$said" ] || { echo "backup: Kotlin restored nothing" >&2; exit 1; }
cat "$said"
