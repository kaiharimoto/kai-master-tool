#!/usr/bin/env bash
# What Kotlin's studio needs of the Android SDK, so that any machine can draw the reference pictures (tools/rust/page_shots.py).
# Google's own files, each held to its SHA-256; about 190 MB, a minute, once a machine. Android's SDK licence is kai's to accept:
# this only runs where it has been accepted already, and never accepts it itself (docs/harness/DECISIONS.md, 2026-12-24).
#
#   tools/rewrite/studio-setup.sh
set -euo pipefail
sdk="${ANDROID_HOME:-$HOME/android-sdk}"
if [[ ! -s "$sdk/licenses/android-sdk-license" ]]; then
  echo "Android's SDK licence is not accepted on this machine, and only kai accepts it. Draw with CI, or ask the lead." >&2
  exit 1
fi
keep="$(mktemp -d)"
trap 'rm -rf "$keep"' EXIT

take() { # take <file> <sha256> <folder inside the zip> <where it goes>
  if [[ -d "$sdk/$4" ]]; then echo "$4: here already"; return; fi
  curl -fsS --retry 4 --retry-delay 5 -o "$keep/$1" "https://dl.google.com/android/repository/$1"
  echo "$2  $keep/$1" | sha256sum --check --quiet || { echo "$1 is not the file expected" >&2; exit 1; }
  unzip -q "$keep/$1" -d "$keep/out"
  mkdir -p "$(dirname "$sdk/$4")"
  mv "$keep/out/$3" "$sdk/$4"
  rm -rf "$keep/out" "$keep/${1:?}"
  echo "$4: in"
}

take platform-36_r02.zip 37607369a28c5b640b3a7998868d45898ebcb777565a0e85f9acf36f29631d2e android-36 platforms/android-36
take build-tools_r36_linux.zip 5d9ac77fb6ff43d9da518a337b4fcf8f9097113df531d99ccefe80ef7ce8250b android-16 build-tools/36.0.0
take build-tools_r35_linux.zip bd3a4966912eb8b30ed0d00b0cda6b6543b949d5ffe00bea54c04c81e1561d88 android-15 build-tools/35.0.0
echo "Set ANDROID_HOME=$sdk, then: tools/rust/page_shots.py <page> --out <an empty folder>"
