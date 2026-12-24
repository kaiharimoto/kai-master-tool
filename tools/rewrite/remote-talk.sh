#!/usr/bin/env bash
# The phone remote, Kotlin's and Rust's, talking to each other over this machine's loopback, each as the desk and as the phone:
# every kind of message, a forged yes, the feed, and a sealed letter. Needs no Android SDK, and refuses where one would be
# picked up, as neue-tests.sh does. About a minute once both are built.
#
#   tools/rewrite/remote-talk.sh
set -euo pipefail
root="$(git rev-parse --show-toplevel)"
folder="$(mktemp -d)"
trap 'rm -rf "$folder"' EXIT
export NEUE_REMOTE_TALK="$folder"
(cd "$root/rust" && cargo test -q --locked -p neue-net --test remote_kotlin --no-run)
# Built first, so that neither waits for the other's compiler.
"$root/tools/rewrite/neue-tests.sh" '*RemoteTlsTest' > "$folder/kotlin.log" 2>&1 || { cat "$folder/kotlin.log" >&2; exit 1; }
"$root/tools/rewrite/neue-tests.sh" '*RemoteExchangeTest' > "$folder/kotlin.log" 2>&1 &
kotlin=$!
(cd "$root/rust" && cargo test -q --locked -p neue-net --test remote_kotlin -- --ignored) || { cat "$folder/kotlin.log" >&2; exit 1; }
wait "$kotlin" || { cat "$folder/kotlin.log" >&2; exit 1; }
echo "Kotlin's phone and Rust's desk, and Rust's phone and Kotlin's desk: all said and done."
