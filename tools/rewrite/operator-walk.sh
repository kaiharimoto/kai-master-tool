#!/usr/bin/env bash
# Claude at your desk, walked in the two apps as they really run, and their answers laid side by side (operator-walk.py): every tool, the
# door through a pretend tunnel, a turn with Ai on a pretend model, a crew, and a restart. It
# needs Linux with xvfb and libxkbcommon-x11-0, no Android SDK, and leads nowhere out of this machine but for what Gradle and Cargo fetch.
#
#   tools/rewrite/operator-walk.sh               both apps: a minute and a half, once they are built (Kotlin's the first time: seven)
#   tools/rewrite/operator-walk.sh --rust-only   the Rust app alone
#   tools/rewrite/operator-walk.sh --show        and every answer of Rust's
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
kotlin=1
more=()
for word in "$@"; do
    case "$word" in
        --rust-only) kotlin= ;;
        --show) more+=(--show) ;;
        *) sed -n "2,8p" "$0"; exit 2 ;;
    esac
done
command -v xvfb-run > /dev/null || { echo "operator-walk: it needs Xvfb" >&2; exit 1; }
command -v openssl > /dev/null && command -v keytool > /dev/null || { echo "operator-walk: it needs openssl and Java's keytool" >&2; exit 1; }

built="$(mktemp -d)"
trap 'rm -rf "$built"' EXIT
(cd "$root/rust" && cargo build --locked -p neue-app)
if [ -n "$kotlin" ]; then
    # As neue-tests.sh has it: nothing of Android's is picked up here, since its licence is not a script's to accept.
    for name in ANDROID_HOME ANDROID_SDK_ROOT ANDROID_NDK_HOME ANDROID_NDK_ROOT; do
        [ -z "${!name:-}" ] || { echo "operator-walk: $name is set, so Gradle would use that SDK. Unset it first." >&2; exit 1; }
    done
    if grep -qsE '^[[:space:]]*(sdk|ndk|android)\.dir' "$root/app/local.properties"; then
        echo "operator-walk: app/local.properties names an SDK. Take its line out first." >&2
        exit 1
    fi
    cat > "$built/classpath.gradle" <<'G'
allprojects {
    if (path == ":neue") afterEvaluate {
        tasks.register("operatorWalkClasspath") {
            dependsOn("jvmMainClasses")
            def main = kotlin.targets.getByName("jvm").compilations.getByName("main")
            doLast { new File(System.getenv("NEUE_WALK_CLASSPATH")).text = (main.output.allOutputs + main.runtimeDependencyFiles).files.join(":") }
        }
    }
}
G
    (cd "$root/app" && NEUE_WALK_CLASSPATH="$built/classpath" ./gradlew --no-daemon --max-workers="${WORKERS:-2}" \
        -Pmastertool.android=true -Pmastertool.web=false -I "$built/classpath.gradle" :neue:operatorWalkClasspath) > "$built/gradle.log" 2>&1 \
        || { tail -40 "$built/gradle.log" >&2; exit 1; }
    [ -s "$built/classpath" ] || { tail -40 "$built/gradle.log" >&2; echo "operator-walk: Gradle gave no class path" >&2; exit 1; }
    more+=(--kotlin "$built/classpath")
fi
xvfb-run -a -s "-screen 0 1600x1000x24" python3 "$root/tools/rewrite/operator-walk.py" \
    --rust "${CARGO_TARGET_DIR:-$root/rust/target}/debug/neue-preview" "${more[@]}"
