#!/bin/bash
# The whole gate at the commit checked out here, failing closed: each step by its exit code, Kotlin's by BUILD SUCCESSFUL
# and its result files. It takes 40 to 60 minutes on four cores. Commit first, and change nothing while it runs.
#   tools/rewrite/gate.sh [lane whose wrong ports to run]...
#   KOTLIN_AT=<commit>  Kotlin already answered there, and app/ and fixtures/parity are the same here.
#   GATE_LOGS=<folder>  where the logs go (default: the system's temporary folder, "rewrite-gate").
# The last line is always "gate-finished". "FAILED: ..." before it names the step.
set -u
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=0
W=$(git rev-parse --show-toplevel) || exit 2
L=${GATE_LOGS:-${TMPDIR:-/tmp}/rewrite-gate}
mkdir -p "$L"
fail() { echo "FAILED: $1"; echo gate-finished; exit 1; }
cd "$W" && echo "at $(git rev-parse --short HEAD)"
[ -z "$(git status --porcelain)" ] || fail "the tree is not clean"
if [ -n "${KOTLIN_AT:-}" ]; then
  git diff --quiet "$KOTLIN_AT" HEAD -- app fixtures/parity || fail "app or fixtures/parity moved since $KOTLIN_AT"
  echo "kotlin: answered at $KOTLIN_AT, app and fixtures unchanged since"
else
  cd "$W/app" && rm -rf core/build/test-results/jvmTest
  ./gradlew --console=plain -Pmastertool.android=false :core:jvmTest --tests '*ParityFixturesTest' --rerun > "$L/kotlin.log" 2>&1 || fail "kotlin (exit)"
  grep -q "BUILD SUCCESSFUL" "$L/kotlin.log" || fail "kotlin (no BUILD SUCCESSFUL)"
  ls core/build/test-results/jvmTest/*.xml > /dev/null 2>&1 || fail "kotlin (no result files)"
  grep -l "<failure" core/build/test-results/jvmTest/*.xml && fail "kotlin (a failure)"
  echo "kotlin: the committed fixtures are what Kotlin answers"
  ./gradlew --stop > /dev/null 2>&1
fi
cd "$W/rust" || exit 2
cargo fmt --all --check > "$L/fmt.log" 2>&1 || fail "fmt"
# neue-android needs the Android toolchain; it has a step of its own below.
cargo clippy -q --workspace --all-targets --locked -- -D warnings > "$L/clippy.log" 2>&1 || fail "clippy (see $L/clippy.log)"
echo "fmt and clippy: clean"
cargo test -q --locked -p neue-lanes --test stale --test coverage > "$L/quick.log" 2>&1 || fail "stale or coverage (see $L/quick.log)"
if [ -n "${ANDROID_NDK_HOME:-}" ]; then
  cargo ndk --platform 26 -t x86_64 clippy --locked -p neue-android -- -D warnings > "$L/android.log" 2>&1 || fail "android clippy (see $L/android.log)"
  echo "android clippy: clean"
else
  echo "android clippy: NOT RUN (no ANDROID_NDK_HOME)"
fi
cargo test -q --workspace --locked --no-fail-fast > "$L/test.log" 2>&1 || fail "tests (see $L/test.log)"
echo "tests: $(grep -c 'test result: ok' "$L/test.log") ok"
# Where the fixtures are is built into this one: in a build folder two worktrees share it may be the other's.
cargo clean -q -p neue-parity
cargo xtask parity > "$L/parity.log" 2>&1 || fail "parity (see $L/parity.log)"
grep -E "^parity:|negative" "$L/parity.log"
# A lane that differs here holds a last digit that is each system's own: hold it near, or move the case off its edge.
"$W/tools/rewrite/ulp.sh" > "$L/ulp.log" 2>&1 || { grep -E "^lane .*differ" "$L/ulp.log"; fail "on another system's maths (see $L/ulp.log)"; }
echo "on another system's maths: $(grep -E '^parity:' "$L/ulp.log")"
cargo xtask deps > "$L/deps.log" 2>&1 || fail "deps (see $L/deps.log)"
tail -1 "$L/deps.log"
# Two and a half minutes after the first time, which builds everything the Lounge's page is made of.
cargo xtask guest > "$L/guest.log" 2>&1 || fail "guest: the app is in the Lounge's page (see $L/guest.log)"
tail -1 "$L/guest.log"
{ cargo run --quiet --locked --release --package neue-pages --example builder_page -- "$L/pages" && cargo xtask builder-page --candidate "$L/pages"; } > "$L/builder.log" 2>&1 || fail "builder-page (see $L/builder.log)"
tail -3 "$L/builder.log"
for lane in "$@"; do
  cargo xtask mutants --lane "$lane" > "$L/mutants.log" 2>&1 || { grep -E "SURVIVED|stale|does not build|No space" "$L/mutants.log"; fail "mutants $lane"; }
  grep -E "^mutants:" "$L/mutants.log"
done
rm -rf "$W/rust/target/mutants"
echo gate-finished
