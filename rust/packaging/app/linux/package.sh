#!/usr/bin/env bash
# The .deb of the Rust app in the Kotlin app's place: package.sh <the built program> <version> <the .deb to write>.
# Its menu entry is a file of the package's, under the very name the Kotlin package's own script registers, so that
# neither leaves a second one behind.
set -euo pipefail
exe=$1 version=$2 out=$3
here=$(cd "$(dirname "$0")" && pwd)
repository=$(cd "$here/../../../.." && pwd)
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 755 "$root"
install -Dm755 "$exe" "$root/opt/neue-master-tool/bin/NeueMasterTool"
install -Dm644 "$repository/app/neue/icons/neue-ai.png" "$root/opt/neue-master-tool/lib/NeueMasterTool.png"
install -Dm644 "$repository/LICENSE" "$root/usr/share/doc/neue-master-tool/copyright"
install -Dm644 "$here/neue-master-tool-NeueMasterTool.desktop" \
  "$root/usr/share/applications/neue-master-tool-NeueMasterTool.desktop"
mkdir "$root/DEBIAN"
sed "s/@VERSION@/$version/" "$here/control" > "$root/DEBIAN/control"
echo "Installed-Size: $(du -sk "$root" --exclude=DEBIAN | cut -f1)" >> "$root/DEBIAN/control"
dpkg-deb --root-owner-group --build "$root" "$out"
