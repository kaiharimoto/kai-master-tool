#!/usr/bin/env bash
# The words of a release's page, which are the update window's too: what is new first, how to install it last.
#   notes.sh <desk|android> <the version> [the file that says what is new]
# One line a paragraph: GitHub breaks a release's lines where they are broken here. On standard output. `release-neue.yml` and `rust-release.yml` write a page by it.
set -euo pipefail
track=$1 version=$2 new=${3:-}
case $track in desk | android) ;; *) echo "desk or android, not $track" >&2; exit 2 ;; esac

if [ -n "$new" ]; then
  [ -s "$new" ] || { echo "no notes in $new" >&2; exit 1; }
  # A comment is for whoever writes them. The update window would show it.
  if grep -q '<!--' "$new"; then echo "$new still has a comment in it" >&2; exit 1; fi
  cat "$new"
  # Whether or not the file ends its last line, an empty one stands between.
  printf '\n'
else
  printf 'Neue Master Tool %s.\n\n' "$version"
fi

if [ "$track" = android ]; then
  cat <<END

## Installing

If you have Neue already, it offers you this version itself. Otherwise open \`kai-master-tool-$version.apk\` on the phone or tablet. Android asks once whether the app you open it from may install others.
END
  exit
fi

cat <<END

## Installing

If you have Neue already, it offers you this version itself. Otherwise:

- **Windows:** \`neue-master-tool-$version.msi\`. It installs for you alone and asks for no administrator. It is not signed, so Windows may say "Windows protected your PC". Press More info, then Run anyway.
- **Mac:** \`neue-master-tool-$version-arm64.dmg\` for Apple silicon (M1 and later), \`neue-master-tool-$version-x64.dmg\` for Intel. Drag it into Applications and open it once. Apple has not checked it, so macOS stops it. Press Done, then go to System Settings, Privacy & Security, and press Open Anyway. On macOS 14 or older, right-click the app instead and choose Open.
- **Linux:** \`neue-master-tool-$version.deb\`.

GitHub calls this a pre-release on purpose: the Android app looks for the newest release that is not one, and this keeps the two apart.
END
