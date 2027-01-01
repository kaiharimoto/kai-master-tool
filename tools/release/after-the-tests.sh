#!/usr/bin/env bash
# What `rust.yml` asks on Linux after the tests and the lanes, which no test holds: the licences, the keys, the notices, the engine's trace of
# whole games, and the pictures of the type specimen, the kit's page and the builder's page. A build for debugging answers the same.
#
#   tools/release/after-the-tests.sh           some five minutes once the workspace is built
#   tools/release/after-the-tests.sh --long    and what wants the optimised build: four hundred whole duels, their hands, and the
#                                              Mapper at its own budgets. Before a hash is named for a run, as `rust.yml` asks them too
#
# It goes on after a failure, ends with the names of what failed, and with 1 if anything did. A step that `rust.yml` gains after its tests is a
# line here. Left to it: the lanes optimised, the random inputs, the slow computer (tools/rewrite/slow.sh) and the Lounge in its browsers.
set -uo pipefail
case "${1:-}" in "" | --long) ;; *) sed -n '2,12p' "$0"; exit 2 ;; esac
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root/rust"
# As `every-test.py` builds: without these it asks for 20 GB more.
export CARGO_INCREMENTAL="${CARGO_INCREMENTAL:-0}" CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-0}" CARGO_PROFILE_TEST_DEBUG="${CARGO_PROFILE_TEST_DEBUG:-0}"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
failed=()
asks() {
    local name="$1" began=$SECONDS
    shift
    if "$@" > "$out/said" 2>&1; then echo "ok: $name ($((SECONDS - began)) s)"; else
        echo "FAILED: $name"
        tail -25 "$out/said"
        failed+=("$name")
    fi
}
xtask() { cargo run --quiet --locked --package xtask -- "$@"; }
unpacks() { mkdir -p "$out/$1"; for file in "${@:2}"; do gzip -dc "../fixtures/whole/$1/$file.gz" > "$out/$1/$file" || return 1; done; }

keys() { (cd "$root" && python3 -I tools/release/no-keys.py --planted && python3 -I tools/release/no-keys.py); }
trace() { unpacks trace trace.jsonl kotlin.txt && xtask trace-gate --trace "$out/trace"; }
# On Linux, whose text the reference is, the kit draws the committed pictures byte for byte.
specimen() {
    xtask specimen --brief "$out/brief" &&
        cargo run --quiet --locked --package neue-kit --example specimen -- --brief "$out/brief" --out "$out/kit" &&
        diff <(cd ../fixtures/ui/bound/compose-settings && sha256sum ./*.png) <(cd "$out/kit" && sha256sum ./*.png) &&
        xtask specimen --candidate "$out/kit" --require bounded
}
kit_page() { cargo run --quiet --locked --package neue-kit --example kit_page -- --out "$out/kit-page" && xtask kit-page --candidate "$out/kit-page"; }
builder_page() {
    cargo run --quiet --locked --package neue-pages --example builder_page -- "$out/builder-page" &&
        xtask builder-page --candidate "$out/builder-page"
}
duels() { cargo run --quiet --locked --release --package xtask -- duel-gate --to 400; }
hands() { cargo run --quiet --locked --release --package xtask -- duel-gate --hands; }
mapper() { unpacks mapper cases.jsonl kotlin.txt && cargo run --quiet --locked --release --package xtask -- mapper-gate --trace "$out/mapper"; }

asks "no file holds a key or somebody's address" keys
asks "licences, one network client, names of its own" xtask deps
asks "the notices are of what the app is built with" xtask notices --check
asks "the engine against the trace of whole games" trace
asks "the specimen's controls" xtask specimen --controls
asks "the kit's specimen" specimen
asks "the kit's page" kit_page
asks "the builder's page" builder_page
if [ "${1:-}" = --long ]; then
    asks "four hundred whole duels" duels
    asks "the hands those duels are dealt" hands
    asks "the Mapper at its own budgets" mapper
fi
[ ${#failed[@]} = 0 ] || { printf 'after-the-tests: FAILED\n'; printf '  %s\n' "${failed[@]}"; exit 1; }
echo "after-the-tests: all of it holds."
