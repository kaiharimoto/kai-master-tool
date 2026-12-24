#!/usr/bin/env bash
# The round trip of every store through the app itself (docs/release/DATA.md): the Kotlin app writes a made-up folder with one of
# each, the Rust app opens it, changes one thing in each its pages reach and closes, and the Kotlin app reads it again.
#
#   tools/rewrite/stores.sh <folder>    <folder>/home as Kotlin wrote it, <folder>/back as the Rust app left it, and
#                                       <folder>/back.said.tsv: what became of each store, a line each
#   tools/rewrite/stores.sh --home <folder>    the first step alone: a made-up Kotlin folder at <folder>/home, for an installer
#
# Everything in it is made up. Nobody's own folder is ever read. No Android SDK is needed (tools/rewrite/neue-tests.sh).
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
only=no
if [ "${1:-}" = "--home" ]; then only=yes; shift; fi
[ $# = 1 ] || { sed -n '2,10p' "$0"; exit 2; }
mkdir -p "$1"
at="$(cd "$1" && pwd)"
[ ! -e "$at/home" ] && [ ! -e "$at/back" ] || { echo "stores: $at holds a round already" >&2; exit 1; }

export NEUE_STORES_HOME="$at/home"
"$root/tools/rewrite/neue-tests.sh" '*EveryStoreTest'
[ "$only" = no ] || exit 0
export NEUE_STORES_BACK="$at/back"
(cd "$root/rust" && cargo test -p neue-host --test every_store)
"$root/tools/rewrite/neue-tests.sh" '*EveryStoreTest.whatTheRustAppLeftIsAllThereAndReads'
cat "$at/back.said.tsv"
