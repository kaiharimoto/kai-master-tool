#!/usr/bin/env bash
# One installer of the preview, as release-rust-preview.yml makes it: the same files in the same places, made by the same tools. For what
# is tried on machines made to be thrown away; the release itself is packed by that workflow's own steps.
#
#   pack-preview.sh <linux|windows|macos> <the program> <version> <the installer to write> <ffmpeg's folder>
set -euo pipefail
[ $# = 5 ] || { sed -n "2,6p" "$0"; exit 2; }
system=$1 program=$2 version=$3 out=$4 ffmpeg=$5
packaging="$(cd "$(dirname "$0")/../.." && pwd)/rust/packaging"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$(dirname "$out")"
case "$system" in
    linux)
        root="$work/deb"
        mkdir -p "$root/DEBIAN" "$root/opt/neue-rs-preview" "$root/usr/share/applications"
        sed "s/@VERSION@/$version/" "$packaging/linux/control" > "$root/DEBIAN/control"
        cp "$program" "$root/opt/neue-rs-preview/neue-preview"
        cp -R "$ffmpeg" "$root/opt/neue-rs-preview/ffmpeg"
        cp "$packaging"/licenses/*.txt "$root/opt/neue-rs-preview/ffmpeg/"
        chmod -R u=rwX,go=rX "$root/opt/neue-rs-preview"
        cp "$packaging/linux/neue-rs-preview.desktop" "$root/usr/share/applications/"
        dpkg-deb --build --root-owner-group "$root" "$out"
        ;;
    macos)
        app="$work/dmg/Neue Rust Preview.app"
        mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
        cp -R "$ffmpeg" "$app/Contents/Resources/ffmpeg"
        cp "$packaging"/licenses/*.txt "$app/Contents/Resources/ffmpeg/"
        sed "s/@VERSION@/$version/g" "$packaging/macos/Info.plist" > "$app/Contents/Info.plist"
        cp "$program" "$app/Contents/MacOS/neue-preview"
        room=$(($(du -sm "$work/dmg" | cut -f1) + 100))
        hdiutil create -size "${room}m" -volname "Neue (Rust preview)" -srcfolder "$work/dmg" -ov -format UDZO "$out"
        ;;
    windows)
        # WiX v3, on the 2022 image. A word that begins with `/` would be taken for a path by Git's shell; none of these does.
        at() { cygpath -w "$1"; }
        # The program keeps its name in the package.
        mkdir "$work/program"
        cp "$program" "$work/program/neue-preview.exe"
        wix="$(cygpath -u "$WIX")bin"
        "$wix/candle.exe" -nologo "-dVersion=$version" "-dExe=$(at "$work/program/neue-preview.exe")" -out "$(at "$work/preview.wixobj")" "$(at "$packaging/windows/neue-preview.wxs")"
        pwsh "$(at "$packaging/windows/ffmpeg.ps1")" -FFmpeg "$(at "$ffmpeg")" -Parent INSTALLFOLDER -Guid '4C2E8A17-60D5-4F3B-8B0A-71D9F5E2C386' -Key 'Software\NeueRsPreview' -Out "$(at "$work/ffmpeg.wxs")"
        "$wix/candle.exe" -nologo -out "$(at "$work/ffmpeg.wixobj")" "$(at "$work/ffmpeg.wxs")"
        "$wix/light.exe" -nologo -out "$(at "$(dirname "$out")")\\$(basename "$out")" -pdbout "$(at "$work/preview.wixpdb")" "$(at "$work/preview.wixobj")" "$(at "$work/ffmpeg.wixobj")"
        ;;
    *) echo "pack-preview: no system called $system" >&2; exit 2 ;;
esac
test -s "$out"
