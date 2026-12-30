#!/usr/bin/env bash
# kai's computer switched and the tablet not (docs/rust/R8.md): two made-up devices, one on the Rust app and one on Kotlin's, sync in one
# folder for rounds of edits from a seed, and the same rounds are played by two Kotlin devices to compare (fortnight.py, which says
# what is asked of every round). Linux, with a JDK and gcc. Everything in it is made up; nobody's own folder is ever read.
#
#   tools/rewrite/fortnight.sh <empty folder> [fortnight.py's own: --seeds 1-10 --rounds 15 --pairs kk,rk,mid,rr --cuts]
#
# WALK=day_five.py plays day 5 of kai's week instead, with three devices (that file says how, and what it takes). KOTLIN=<a checkout of the
# repository> has the Kotlin devices from there, as a release was.
#
# A seed of 15 rounds takes about eight seconds a pair, after two minutes of building.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
[ $# -ge 1 ] && [ -z "$(ls -A "$1" 2>/dev/null)" ] || { sed -n '2,12p' "$0"; exit 2; }
kotlin="${KOTLIN:-$root}"
mkdir -p "$1"
at="$(cd "$1" && pwd -P)"; shift
for name in ANDROID_HOME ANDROID_SDK_ROOT ANDROID_NDK_HOME ANDROID_NDK_ROOT; do
    [ -z "${!name:-}" ] || { echo "fortnight: $name is set, so Gradle would use that SDK. Without it: env -u $name $0 ..." >&2; exit 1; }
done

"$kotlin/tools/rewrite/stores.sh" --home "$at/kotlin"
# The test program's own class path, so that a device is one Java and no Gradle.
cat >"$at/path.init.gradle.kts" <<'K'
allprojects {
    if (path == ":neue") afterEvaluate {
        tasks.register("printTestClasspath") {
            val tests = tasks.named<Test>("jvmTest")
            dependsOn("jvmTestClasses")
            doLast { println("CLASSPATH " + tests.get().classpath.asPath) }
        }
    }
}
K
(cd "$kotlin/app" && ./gradlew --no-daemon --max-workers="${WORKERS:-2}" -Pmastertool.android=true -Pmastertool.web=false \
    -I "$at/path.init.gradle.kts" :neue:printTestClasspath) >"$at/gradle.txt" 2>&1 || { tail -40 "$at/gradle.txt" >&2; exit 1; }
sed -n 's/^CLASSPATH //p' "$at/gradle.txt" >"$at/classpath"
[ -s "$at/classpath" ] || { echo "fortnight: Gradle did not say the class path" >&2; exit 1; }
gcc -shared -fPIC -O1 -o "$at/cut.so" "$root/tools/rewrite/rename_cut.c" -ldl
rust="$(cd "$root/rust" && cargo test -p neue-pages --lib --no-run --message-format=json 2>"$at/cargo.txt" |
    python3 -c 'import json,sys; print([e for l in sys.stdin for e in [json.loads(l).get("executable")] if e][-1])')" ||
    { tail -n 60 "$at/cargo.txt" >&2; echo "fortnight: the Rust app's tests were not built" >&2; exit 1; }
# What it takes and no more, for power-cut-batch.sh.
if [ "${1:-}" = "--build" ]; then echo "$rust" >"$at/rust"; exit 0; fi
python3 "$root/tools/rewrite/${WALK:-fortnight.py}" "$at" --home "$at/kotlin/home-plain" --classpath "$at/classpath" --rust "$rust" --cut "$at/cut.so" "$@"
