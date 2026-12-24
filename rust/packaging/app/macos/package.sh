#!/usr/bin/env bash
# The .dmg of the Rust app in the Kotlin app's place: package.sh <the built program> <version> <the .dmg to write> <FFmpeg's folder>.
# The bundle is sealed with no identity ("ad hoc"), as the Kotlin one is: a Mac with Apple's processor runs nothing unsealed.
set -euo pipefail
exe=$1 version=$2 out=$3 ffmpeg=$4
here=$(cd "$(dirname "$0")" && pwd)
repository=$(cd "$here/../../../.." && pwd)
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
app="$root/NeueMasterTool.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
sed "s/@VERSION@/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
install -m755 "$exe" "$app/Contents/MacOS/NeueMasterTool"
cp "$repository/app/neue/icons/neue-ai.icns" "$app/Contents/Resources/NeueMasterTool.icns"
cp "$repository/LICENSE" "$app/Contents/Resources/LICENSE.txt"
cp "$repository/rust/packaging/THIRD-PARTY.txt" "$app/Contents/Resources/THIRD-PARTY.txt"
test -x "$ffmpeg/ffmpeg"
cp -R "$ffmpeg" "$app/Contents/Resources/ffmpeg"
cp "$repository"/rust/packaging/licenses/*.txt "$app/Contents/Resources/"
codesign --force --sign - "$app"
codesign --verify --strict --verbose=2 "$app"
ln -s /Applications "$root/Applications"
# Its own guess of the room can be too small ("No space left on device"); what is left empty takes none in the file.
room=$(( $(du -sm "$root" | cut -f1) + 100 ))
hdiutil create -size "${room}m" -volname NeueMasterTool -srcfolder "$root" -ov -format UDZO "$out"
