#!/usr/bin/env bash
# The Rust app's own page of a guide, opened in real browsers (docs/guide/FORMAT.md §13). The app writes the pages from made-up
# guides (neue-pages, tests/guide_walk.rs), walk.js opens each as a reader does, and tools/harness/guide.cjs asks what it always
# asked of Kotlin's. Pictures and prints land in shots/guide-rust.
#
#   tools/guide/walk.sh                    every browser that is here
#   tools/guide/walk.sh chromium webkit    these, each of which has to be here
#
# GUIDE_KOTLIN names a folder of Kotlin's pages (app/neue/build/guide-browser, from GuideBrowserTest): each is then held to the
# Rust app's, byte for byte.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
pages="${CARGO_TARGET_DIR:-$root/rust/target}/guide-walk"
shots="$root/shots/guide-rust"
kotlin="${GUIDE_KOTLIN:+$(cd "$GUIDE_KOTLIN" && pwd)}"
mkdir -p "$pages" "$shots"
(cd "$root/rust" && NEUE_GUIDE_WALK="$pages" cargo test --locked -p neue-pages --test guide_walk -- --ignored --exact write_the_pages_for_a_browser)
if [ -n "$kotlin" ]; then
  python3 "$here/beside.py" "$kotlin" "$pages"
fi
node "$here/walk.js" --prove "$pages" "$shots" ${1:+"$1"}
node "$here/walk.js" "$pages" "$shots" "$@"
if [ "$#" = 0 ] || [[ " $* " == *" chromium "* ]]; then
  GUIDE_PAGES="$pages" node "$root/tools/harness/guide.cjs"
fi
echo "The guide's pages work in a browser"
