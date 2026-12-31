#!/usr/bin/env bash
# What of the Rust app the Android library reaches, beside the desk's program, without Android's SDK or NDK.
#
#   tools/release/uncalled-android.sh > desk-only.txt
#
# The library is made only to be read, and can never run: Rust's own Android target compiles all of ours, every C source is an empty object, and
# the linker leaves open what C and the system would give. Told are the functions of our crates that the desk's program reaches and the library
# does not. Most are the desk's by design. What was judged of them: docs/rust/handoff/uncalled.md. It wants clang, lld and libclang, ten minutes
# and 4 GB, on Linux, and once `rustup target add x86_64-linux-android`.
set -euo pipefail
cd "$(dirname "$0")/../../rust"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 LC_ALL=C
at="$(mktemp -d)"
trap 'rm -rf "$at"' EXIT

cat > "$at/cc" <<'CC'
#!/usr/bin/env bash
out=; makes=; before=
for a in "$@"; do
    [ "$before" = -o ] && out=$a
    case $a in
        -o?*) out=${a#-o} ;;
        -c) makes=1 ;;
        -E | --version | -dumpmachine | -print* | -v) exec clang --target=x86_64-linux-android26 "$@" ;;
    esac
    before=$a
done
[ -n "$makes" ] && [ -n "$out" ] && { echo | clang --target=x86_64-linux-android26 -x c -c -o "$out" -; exit; }
exit 1
CC
cat > "$at/link" <<'LINK'
#!/usr/bin/env bash
args=()
for a in "$@"; do
    case $a in -l* | -Wl,* | --no-undefined* | --as-needed | --strip-debug | -Bdynamic) ;; *) args+=("$a") ;; esac
done
exec ld.lld -m elf_x86_64 --unresolved-symbols=ignore-all "${args[@]}"
LINK
chmod +x "$at/cc" "$at/link"

names() {
    { nm --defined-only -C "$1" 2>/dev/null || true; } | cut -d' ' -f3- | sed -E 's/\[[0-9a-f]{16}\]//g' |
        grep -E '^<?neue_' | grep -vE '\{closure|drop_glue|^<.* as |\{shim|\.o:$' | sort -u
}
cargo build --locked -p neue-app --features switched
names target/debug/neue-preview > "$at/desk"
CC_x86_64_linux_android="$at/cc" CXX_x86_64_linux_android="$at/cc" AR_x86_64_linux_android="$(command -v llvm-ar || command -v ar)" \
    CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$at/link" AWS_LC_SYS_CMAKE_BUILDER=0 \
    BINDGEN_EXTRA_CLANG_ARGS_x86_64_linux_android="--target=x86_64-linux-gnu" \
    cargo build --locked -p neue-android --lib --features switched --target x86_64-linux-android
names target/x86_64-linux-android/debug/libneue_android.so > "$at/android"
[ "$(wc -l < "$at/android")" -gt 10000 ] || { echo "uncalled-android: the library's names were not read" >&2; exit 1; }
comm -23 "$at/desk" "$at/android"
