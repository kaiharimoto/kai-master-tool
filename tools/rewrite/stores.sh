#!/usr/bin/env bash
# The round trip of every store through the app itself (docs/release/DATA.md): the Kotlin app writes a made-up folder with one of
# each, the Rust app opens it, changes one thing in each its pages reach and closes, and the Kotlin app reads it again.
#
#   tools/rewrite/stores.sh <folder>    <folder>/home as Kotlin wrote it, <folder>/back as the Rust app left it, and
#                                       <folder>/back.said.tsv: what became of each store, a line each
#   tools/rewrite/stores.sh --home <folder>    the first step alone: a made-up Kotlin folder at <folder>/home, for an installer
#   tools/rewrite/stores.sh --words <folder>   a word a later version may write put in each place of each store in turn, and what
#                                       the Rust app does with it: <folder>/words.said.tsv (tools/rewrite/later_words.py), some 15 minutes
#   tools/rewrite/stores.sh --sync <folder>    a made-up desk and a tablet sync in Kotlin, the Rust app goes on with the desk, and
#                                       Kotlin syncs the tablet again and then the desk, put back
#
# Everything in it is made up. Nobody's own folder is ever read. No Android SDK is needed (tools/rewrite/neue-tests.sh).
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
only=no
words=no
sync=no
if [ "${1:-}" = "--home" ]; then only=yes; shift; fi
if [ "${1:-}" = "--words" ]; then only=yes; words=yes; shift; fi
if [ "${1:-}" = "--sync" ]; then sync=yes; shift; fi
[ $# = 1 ] || { sed -n '2,14p' "$0"; exit 2; }
mkdir -p "$1"
at="$(cd "$1" && pwd)"

if [ $sync = yes ]; then
    [ -z "$(ls -A "$at")" ] || { echo "stores: $at is not empty" >&2; exit 1; }
    export NEUE_STORES_SYNC="$at"
    "$root/tools/rewrite/neue-tests.sh" '*SyncedStoresTest.aDeskAndATabletSyncBeforeTheSwitch'
    (cd "$root/rust" && cargo test -p neue-pages --lib over_the_switch)
    "$root/tools/rewrite/neue-tests.sh" '*SyncedStoresTest.theTabletAndTheDeskSyncAfterTheSwitch'
    echo "stores: the desk and the tablet hold the same, before the switch, after it and on the way back"
    exit 0
fi
[ ! -e "$at/home" ] && [ ! -e "$at/back" ] || { echo "stores: $at holds a round already" >&2; exit 1; }

export NEUE_STORES_HOME="$at/home"
"$root/tools/rewrite/neue-tests.sh" '*EveryStoreTest'
[ $words = no ] || exec python3 -I "$root/tools/rewrite/later_words.py" "$at"
[ "$only" = no ] || exit 0
export NEUE_STORES_BACK="$at/back"
(cd "$root/rust" && cargo test -p neue-app --test every_store)
# What Kotlin was in the middle of, gone on with on the folder the app just left: the crews' work, then the messages.
(cd "$root/rust" && cargo test -p neue-ai --test swarm what_kotlin_left)
(cd "$root/rust" && cargo test -p neue-operator --test center what_kotlin_left)
"$root/tools/rewrite/neue-tests.sh" '*EveryStoreTest.whatTheRustAppLeftIsAllThereAndReads'
cat "$at/back.said.tsv"
