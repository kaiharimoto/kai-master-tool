#!/bin/bash
# The Rust that only Android compiles, read by the compiler and clippy with no SDK and no NDK: C is not compiled at all (an empty object
# stands for each), so nothing links and nothing runs. Needs `rustup target add x86_64-linux-android`. Run in `rust/`: android_check.sh <a folder>
set -euo pipefail
folder=$(mkdir -p "$1" && cd "$1" && pwd)
cat > "$folder/cc" <<'CC'
#!/bin/bash
out=; prev=; for a in "$@"; do [ "$prev" = -o ] && out=$a; prev=$a; done
case " $* " in
  *" -E "*) for a in "$@"; do [ -f "$a" ] && [[ $a == *.c* ]] && /usr/bin/cc -E "$a"; done; exit 0;;
  *" --version "*) echo "clang version 18.0.0"; exit 0;;
esac
[ -n "$out" ] && echo | /usr/bin/cc -x c -c - -o "$out"; exit 0
CC
chmod +x "$folder/cc"
export CC_x86_64_linux_android="$folder/cc" CXX_x86_64_linux_android="$folder/cc" AR_x86_64_linux_android=/usr/bin/ar
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$folder/cc" BINDGEN_EXTRA_CLANG_ARGS="-I/usr/include/x86_64-linux-gnu" CARGO_TARGET_DIR="$folder/target"
cargo clippy -p neue-android --lib --target x86_64-linux-android -- -D warnings
