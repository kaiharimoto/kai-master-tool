#!/usr/bin/env bash
# Builds the Lounge's page in Rust (docs/rust/LOUNGE-PAGE.md) into rust/target/lounge-page: index.html, page.js, heard.js, guest.js and
# guest.wasm. The app takes them inside itself when it is built with NEUE_LOUNGE_PAGE naming that folder.
# Needs emsdk 4.0.23's environment (emcc, EMSDK) and the target wasm32-unknown-emscripten.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
rust="$here/../../rust"
command -v emcc >/dev/null || { echo "emcc is not here: source emsdk_env.sh first"; exit 1; }
target="${CARGO_TARGET_DIR:-$rust/target}"
export CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_LINKER="$here/link/emcc.sh"
export CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUSTFLAGS="-Cpanic=abort \
-Clink-arg=-sEXPORTED_FUNCTIONS=_main,_room,_tell,_gives,_asks,_long,_frame,_wakes \
-Clink-arg=-sEXPORTED_RUNTIME_METHODS=HEAPU8 -Clink-arg=-sALLOW_MEMORY_GROWTH=1 -Clink-arg=-sENVIRONMENT=web \
-Clink-arg=-sSTACK_SIZE=4194304 -Clink-arg=-sFILESYSTEM=0"
(cd "$rust" && cargo build --locked --profile page --package neue-guest --target wasm32-unknown-emscripten)
built="$target/wasm32-unknown-emscripten/page"
page="$target/lounge-page"
rm -rf "$page" && mkdir -p "$page"
cp "$rust/crates/neue-guest/web/index.html" "$rust/crates/neue-guest/web/page.js" "$rust/crates/neue-guest/web/heard.js" "$page/"
cp "$built/neue-guest.js" "$page/guest.js"
# The script names the module it loads.
sed -i.bak 's/neue[-_]guest\.wasm/guest.wasm/g' "$page/guest.js" && rm "$page/guest.js.bak"
cp "$built/neue_guest.wasm" "$page/guest.wasm"
# How long it is unpacked, for the page to say how much of it has come.
sed -i.bak "s/data-long=\"0\"/data-long=\"$(wc -c < "$page/guest.wasm" | tr -d ' ')\"/" "$page/index.html" && rm "$page/index.html.bak"
grep -q 'data-long="[1-9]' "$page/index.html" || { echo "The page does not know how long it is"; exit 1; }
sent=$(cat "$page"/* | gzip -9 | wc -c)
echo "The page: $(cat "$page"/* | wc -c) bytes, $sent as sent"
# No more than Kotlin's page (docs/rust/LOUNGE-PAGE.md).
[ "$sent" -le 5000000 ] || { echo "That is over its limit of 5,000,000"; exit 1; }
