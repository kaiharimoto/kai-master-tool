#!/usr/bin/env bash
# Kotlin's tests of `:neue` on the desktop, on a machine with no Android SDK: nothing of Android's is installed, asked for or
# accepted. What Gradle fetches are libraries and plugins from Google's public Maven server and Maven Central.
#
#   tools/rewrite/neue-tests.sh '*CliQueueTest'                    one class of tests, or several, a pattern each
#   tools/rewrite/neue-tests.sh --all                              all of them (long)
#   NEUE_TOOLS_WRITE=1 tools/rewrite/neue-tests.sh '*ToolsFixtureTest'    a fixture written again
#
# It runs `:neue:jvmTest`, and with it `:core`, `:builder` and `:table` for the desktop. `:guest` (the browser's page) is left
# out whole. `:androidApp`, and the Android half of the others, are read by Gradle and never built: those builds do need an SDK.
#
# The studio needs no SDK either: tools/rust/page_shots.py draws as it is on such a machine, without studio-setup.sh.
#
# It refuses to start where an SDK would be picked up, since its licence is kai's to accept (docs/harness/DECISIONS.md,
# 2026-12-24), and says so if a build put one on the machine.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"

[ $# -gt 0 ] || { sed -n '2,8p' "$0"; exit 2; }

for name in ANDROID_HOME ANDROID_SDK_ROOT ANDROID_NDK_HOME ANDROID_NDK_ROOT; do
    if [ -n "${!name:-}" ]; then
        echo "neue-tests: $name is set, so Gradle would use that SDK. Without it: env -u $name $0 ..." >&2
        exit 1
    fi
done
if grep -qsE '^[[:space:]]*(sdk|ndk|android)\.dir' "$root/app/local.properties"; then
    echo "neue-tests: app/local.properties names an SDK. Take its line out first." >&2
    exit 1
fi

tests=()
if [ "$1" != "--all" ]; then
    for pattern in "$@"; do tests+=(--tests "$pattern"); done
fi

out="$(mktemp)"
trap 'rm -f "$out"' EXIT
cd "$root/app"
code=0
./gradlew --no-daemon --max-workers="${WORKERS:-2}" -Pmastertool.android=true -Pmastertool.web=false \
    :neue:jvmTest "${tests[@]}" --rerun 2>&1 | tee "$out" | grep -vE '^(> Task|Picked up|w: |$)' || code=$?

# A piped exit code is not to be trusted: Gradle's own word, and the tests' own results.
if grep -qiE 'licen[cs]e.*accept|Preparing "Install' "$out"; then
    echo "neue-tests: Gradle spoke of an SDK's licence or put one in. Stop, and tell the lead." >&2
    exit 1
fi
grep -q '^BUILD SUCCESSFUL' "$out" || { echo "neue-tests: the build or a test failed" >&2; exit 1; }
python3 - "$root/app/neue/build/test-results/jvmTest" <<'P'
import glob, sys, xml.etree.ElementTree as tree
ran = [tree.parse(f).getroot() for f in glob.glob(sys.argv[1] + "/*.xml")]
total = {k: sum(int(r.get(k, 0)) for r in ran) for k in ("tests", "failures", "errors", "skipped")}
print("neue-tests:", ", ".join(f"{n} {k}" for k, n in total.items()))
sys.exit(1 if not total["tests"] or total["failures"] or total["errors"] else 0)
P
