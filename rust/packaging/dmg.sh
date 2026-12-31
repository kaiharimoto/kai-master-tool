#!/usr/bin/env bash
# A .dmg of all that a folder holds: dmg.sh <the folder> <the volume's name> <the .dmg to write>.
# GitHub's Macs look a new image over while it is made, and `hdiutil` then ends with "Resource busy" now and then (actions/runner-images,
# issue 7522). That alone is tried again, six times in all. Whatever else it says ends this at once.
set -euo pipefail
folder=$1 name=$2 out=$3
# Its own guess of the room can be too small ("No space left on device"); what is left empty takes none in the file.
room=$(( $(du -sm "$folder" | cut -f1) + 100 ))
said=$(mktemp)
trap 'rm -f "$said"' EXIT
for pause in 10 20 40 60 90 0; do
  if hdiutil create -size "${room}m" -volname "$name" -srcfolder "$folder" -ov -format UDZO "$out" 2>&1 | tee "$said"; then exit 0; fi
  grep -q "Resource busy" "$said" || exit 1
  [ "$pause" = 0 ] || { echo "The Mac was busy with the image: again in $pause seconds."; sleep "$pause"; }
done
exit 1
