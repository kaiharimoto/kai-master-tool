#!/usr/bin/env bash
# A Kotlin release held to the Rust app as it is here, before 2.0.0 opens its folder (docs/rust/R8.md, step 6b):
#   tools/release/kotlin-stores.sh <the release's tag or commit> <an empty folder>
# That release's own code writes one of every store, this Rust app opens and changes each, and that release reads all of it back. Then the
# port has to know every key that release stores: a row with one it does not know is never saved over. Everything in it is made up. Some ten
# minutes and 3 GB; no Android SDK (tools/rewrite/neue-tests.sh).
set -euo pipefail
[ $# = 2 ] || { sed -n '2,7p' "$0"; exit 2; }
root="$(cd "$(dirname "$0")/../.." && pwd)"
of="$(git -C "$root" rev-parse --verify "$1^{commit}")"
mkdir -p "$2"
at="$(cd "$2" && pwd)"
[ -z "$(ls -A "$at")" ] || { echo "kotlin-stores: $at is not empty" >&2; exit 1; }
unset ANDROID_HOME ANDROID_SDK_ROOT
unset NEUE_STORES_BACK
export NEUE_STORES_HOME="$at/home"

git -C "$root" worktree add -q --detach "$at/kotlin" "$of"
trap 'git -C "$root" worktree remove --force "$at/kotlin"' EXIT
schema="$at/stored-schema.json"
cp "$at/kotlin/fixtures/parity/stored-schema.json" "$schema"
(cd "$root/rust" && cargo xtask stored --against "$schema")
bash "$at/kotlin/tools/rewrite/neue-tests.sh" '*EveryStoreTest'
export NEUE_STORES_BACK="$at/back"
(cd "$root/rust" && cargo test -p neue-app --test every_store)
(cd "$root/rust" && cargo test -p neue-ai --test swarm what_kotlin_left)
(cd "$root/rust" && cargo test -p neue-operator --test center what_kotlin_left)
bash "$at/kotlin/tools/rewrite/neue-tests.sh" '*EveryStoreTest.whatTheRustAppLeftIsAllThereAndReads'
echo "kotlin-stores: $1 (${of:0:9}) wrote every store, the Rust app went on with them, and it read them all back"
