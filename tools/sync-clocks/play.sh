#!/usr/bin/env bash
# Plays one commit's sync on devices whose clocks do not agree. See README.md.
set -euo pipefail
[ $# -ge 3 ] || { echo "usage: $0 kotlin|rust <commit> <file to write> [plays]"; exit 2; }
half=$1 commit=$2 plays=${4:-200}
mkdir -p "$(dirname "$3")"
out=$(realpath "$3")
rm -f "$out"
here=$(cd "$(dirname "$0")" && pwd)
repository=$(git -C "$here" rev-parse --show-toplevel)
tree=$(mktemp -d)
trap 'git -C "$repository" worktree remove --force "$tree/at"; rmdir "$tree"' EXIT
git -C "$repository" worktree add -q --detach "$tree/at" "$commit"
case $half in
  kotlin)
    to=$tree/at/app/core/src/jvmTest/kotlin/com/kaiharimoto/mastertool/core/sync/SyncClocksPlay.kt
    cp "$here/SyncClocksPlay.kt" "$to"
    # An app from before B900 puts nothing aside.
    grep -q "fun keepAside" "$tree/at/app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/sync/Sync.kt" || sed -i '/\/\/ since B900$/d' "$to"
    # Nor does one from before 1.3.9 wait for the disk by itself.
    grep -q "fun settle" "$tree/at/app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/sync/Sync.kt" || sed -i '/\/\/ since 1.3.9$/d' "$to"
    cd "$tree/at/app"
    # Not from the cache, which does not know how many plays were asked, nor where they are written.
    env -u ANDROID_HOME -u ANDROID_SDK_ROOT OUT="$out" PLAYS="$plays" ./gradlew -q --no-build-cache :core:jvmTest --tests '*SyncClocksPlay'
    ;;
  rust)
    cp "$here/sync_clocks.rs" "$tree/at/rust/crates/neue-core/tests/"
    cd "$tree/at/rust"
    CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$repository/rust/target} CARGO_PROFILE_DEV_OPT_LEVEL=2 OUT="$out" PLAYS="$plays" cargo test -q -p neue-core --test sync_clocks
    ;;
  *) echo "$half is neither kotlin nor rust"; exit 2 ;;
esac
[ -s "$out" ] || { echo "nothing was played"; exit 1; }
