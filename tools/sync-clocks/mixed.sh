#!/usr/bin/env bash
# Plays this tree's sync on devices of which some run the engine of another commit. See README.md.
set -euo pipefail
[ $# -ge 3 ] || { echo "usage: $0 <commit of before> <file to write> <who, as 010> [plays]"; exit 2; }
commit=$1 who=$3 plays=${4:-150}
mkdir -p "$(dirname "$2")"
out=$(realpath "$2")
here=$(cd "$(dirname "$0")" && pwd)
repository=$(git -C "$here" rev-parse --show-toplevel)
tree=$(mktemp -d)
trap 'cd "$repository"; for one in at kotlin; do [ -e "$tree/$one" ] && git worktree remove --force "$tree/$one"; done; rm -rf "$tree"' EXIT
git -C "$repository" worktree add -q --detach "$tree/at" "$commit"
# Two of one name and version cannot be in one program.
sed -i '0,/version.workspace = true/s//version = "0.0.1-old"/' "$tree/at/rust/crates/neue-core/Cargo.toml"
mkdir -p "$tree/mixed/src"
cp "$here/mixed.rs" "$tree/mixed/src/main.rs"
# An engine from before B1236 does not ask for the copy of a deck: it goes out at the next sync.
grep -q "fn copied" "$tree/at/rust/crates/neue-core/src/sync/sync.rs" || sed -i '/mixed.sh takes this line out/d' "$tree/mixed/src/main.rs"
cp "$repository/rust/rust-toolchain.toml" "$repository/rust/Cargo.lock" "$tree/mixed/"
cat > "$tree/mixed/Cargo.toml" <<TOML
[package]
name = "mixed"
version = "0.1.0"
edition = "2024"
[dependencies]
new = { package = "neue-core", path = "$repository/rust/crates/neue-core" }
old = { package = "neue-core", path = "$tree/at/rust/crates/neue-core" }
[workspace]
TOML
CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$repository/rust/target} cargo build -q --release --manifest-path "$tree/mixed/Cargo.toml"
play="${CARGO_TARGET_DIR:-$repository/rust/target}/release/mixed"
case $who in
  *[4-68]*)
    # The Kotlin app's own engine is one of them: its test starts the play and answers it.
    git -C "$repository" worktree add -q --detach "$tree/kotlin" "${KOTLIN_AT:-neue-v1.3.9}"
    cp "$here/SyncClocksServe.kt" "$tree/kotlin/app/core/src/jvmTest/kotlin/com/kaiharimoto/mastertool/core/sync/"
    rm -f "$out"
    cd "$tree/kotlin/app"
    env -u ANDROID_HOME -u ANDROID_SDK_ROOT PLAY="$(printf '%s\n%s\n%s\n%s' "$play" "$out" "$plays" "$who")" \
      ./gradlew -q --no-daemon --no-build-cache :core:jvmTest --tests '*SyncClocksServe'
    [ -s "$out" ] || { echo "nothing was played"; exit 1; }
    ;;
  *) "$play" "$out" "$plays" "$who" ;;
esac
