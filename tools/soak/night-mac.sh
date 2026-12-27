#!/usr/bin/env bash
# A night of the Rust app on a Mac (night.py): in a bundle of its own, as it is installed, and kept from every network but this
# computer, so the app's made-up library is never replaced by the real one.
#
#   tools/soak/night-mac.sh <neue-preview> <night> <out> [minutes] [library]
#
# Needs Python with tkinter and pyobjc-framework-Quartz, leave to press keys, and `sudo` without a question for `vmmap`.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
app="$1"; shift
place="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/neue-night-app.XXXXXX")"
inside="$place/Neue Rust Preview.app/Contents"
mkdir -p "$inside/MacOS"
sed 's/@VERSION@/0.0.0/' "$here/../../rust/packaging/macos/Info.plist" > "$inside/Info.plist"
cp "$app" "$inside/MacOS/neue-preview"
chmod +x "$inside/MacOS/neue-preview" "$1"
# Each word gives its place to the next, so the app has the number that is looked at.
cat > "$place/kept-in" <<EOF
#!/bin/bash
exec /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network-outbound (remote ip "*:*"))(allow network-outbound (remote ip "localhost:*"))' "$inside/MacOS/neue-preview"
EOF
chmod +x "$place/kept-in"
# The screen stays on, as somebody's who watches it.
caffeinate -dimsu &
awake=$!
trap 'kill $awake 2>/dev/null || true; rm -rf "$place"' EXIT
"${PYTHON:-python3}" "$here/night.py" run "$place/kept-in" "$@"
