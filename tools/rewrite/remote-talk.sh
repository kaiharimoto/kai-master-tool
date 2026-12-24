#!/usr/bin/env bash
# The phone remote, Kotlin's and Rust's, talking to each other over this machine's loopback, each as the desk and as the phone:
# every kind of message, a forged yes, the feed, and a sealed letter. Needs what the studio needs (tools/rewrite/studio-setup.sh)
# and ANDROID_HOME set. About a minute once both are built.
#
#   tools/rewrite/remote-talk.sh
set -euo pipefail
root="$(git rev-parse --show-toplevel)"
folder="$(mktemp -d)"
trap 'rm -rf "$folder"' EXIT
export NEUE_REMOTE_TALK="$folder"
(cd "$root/rust" && cargo test -q --locked -p neue-net --test remote_kotlin --no-run)
(cd "$root/app" && ./gradlew -q -Pmastertool.android=true :neue:jvmTestClasses)
(cd "$root/app" && ./gradlew -Pmastertool.android=true :neue:jvmTest --tests '*RemoteExchangeTest' --rerun > "$folder/kotlin.log" 2>&1) &
kotlin=$!
(cd "$root/rust" && cargo test -q --locked -p neue-net --test remote_kotlin -- --ignored) || { cat "$folder/kotlin.log" >&2; exit 1; }
wait "$kotlin" || { cat "$folder/kotlin.log" >&2; exit 1; }
grep -q "BUILD SUCCESSFUL" "$folder/kotlin.log"
echo "Kotlin's phone and Rust's desk, and Rust's phone and Kotlin's desk: all said and done."
