#!/usr/bin/env bash
# The .deb of the Rust app in the Kotlin app's place: package.sh <the built program> <version> <the .deb to write> <FFmpeg's folder>.
# Its menu entry is a file of the package's, under the very name the Kotlin package's own script registers, so that
# neither leaves a second one behind.
set -euo pipefail
exe=$1 version=$2 out=$3 ffmpeg=$4
here=$(cd "$(dirname "$0")" && pwd)
repository=$(cd "$here/../../../.." && pwd)
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 755 "$root"
test -x "$ffmpeg/ffmpeg"
install -Dm755 "$exe" "$root/opt/neue-master-tool/bin/NeueMasterTool"
install -Dm644 "$repository/app/neue/icons/neue-ai.png" "$root/opt/neue-master-tool/lib/NeueMasterTool.png"
install -Dm644 "$repository/LICENSE" "$root/usr/share/doc/neue-master-tool/copyright"
install -Dm644 "$repository/rust/packaging/THIRD-PARTY.txt" "$root/usr/share/doc/neue-master-tool/THIRD-PARTY.txt"
mkdir -p "$root/opt/neue-master-tool/bin/ffmpeg"
cp "$ffmpeg"/* "$root/opt/neue-master-tool/bin/ffmpeg/"
chmod -R u=rwX,go=rX "$root/opt/neue-master-tool"
for text in "$repository"/rust/packaging/licenses/*.txt; do install -Dm644 "$text" "$root/usr/share/doc/neue-master-tool/${text##*/}"; done
install -Dm644 "$here/neue-master-tool-NeueMasterTool.desktop" \
  "$root/usr/share/applications/neue-master-tool-NeueMasterTool.desktop"
# The oldest C library the program starts on, read from the program: without it the package installs on an older system and
# the app never opens. FFmpeg's files are read with it. What they can do without (WEAK) is not asked for.
libc=$(readelf -VW "$exe" "$ffmpeg"/* | grep 'Name: GLIBC_2' | grep -v 'Flags: WEAK' | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1)
libc=${libc#GLIBC_}
[ -n "$libc" ] || { echo "The C library $exe asks for could not be read." >&2; exit 1; }
mkdir "$root/DEBIAN"
sed "s/@VERSION@/$version/; s/@LIBC@/$libc/" "$here/control" > "$root/DEBIAN/control"
echo "Installed-Size: $(du -sk "$root" --exclude=DEBIAN | cut -f1)" >> "$root/DEBIAN/control"
dpkg-deb --root-owner-group --build "$root" "$out"
