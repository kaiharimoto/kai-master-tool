#!/usr/bin/env bash
# The FFmpeg an installer carries beside the app (README.md, licenses/NOTICE-FFmpeg.txt):
#   ffmpeg.sh <linux-x86_64|windows-x86_64|macosx-arm64|macosx-x86_64> <a folder to make>
# bytedeco's build from Maven Central, the one the Kotlin app ships, held to the sum written here and thrown away when it is
# another. Its programs and their libraries go in one folder, since each finds the rest beside itself, and are run once: so this
# is for the system the installer is for, and no other.
set -euo pipefail
version=8.1.2-1.5.14
system=${1:?a system} into=${2:?a folder to make}
case $system in
  linux-x86_64) expected=6d0f000c4ddede3b669aa7c5c585e9b71f69b7f621fed7ab28ec01045dc336d0 ;;
  windows-x86_64) expected=67ebc3e6940add83b1b8a9dfd337a5c67556f2b72cb3225efe91a26874445c8e ;;
  macosx-arm64) expected=af57468c0bb7b2e9c8c93547e6d599e2b4faa4117118555be92675850972420c ;;
  macosx-x86_64) expected=b5a8f5124fb2d04412bd01eb5ca469d153d1c396fd0c67a33d3f9a1501c94c0c ;;
  *) echo "ffmpeg.sh: no FFmpeg for $system" >&2; exit 2 ;;
esac
# A folder of its own, so that nothing is run but what came out of the jar.
[ ! -e "$into" ] || { echo "ffmpeg.sh: $into is there already" >&2; exit 2; }
work=$(mktemp -d)
done=
trap 'rm -rf "$work"; [ -n "$done" ] || rm -rf "$into"' EXIT

jar="$work/ffmpeg.jar"
curl -sSfL --retry 5 --retry-delay 20 --retry-all-errors -o "$jar" \
  "${NEUE_MAVEN:-https://repo1.maven.org/maven2}/org/bytedeco/ffmpeg/$version/ffmpeg-$version-$system.jar"
sum=$( (sha256sum "$jar" 2> /dev/null || shasum -a 256 "$jar") | cut -d' ' -f1 | tr -d '\\')
[ "$sum" = "$expected" ] || { echo "ffmpeg.sh: the jar for $system is $sum, and not the one that was looked at" >&2; exit 1; }

# The files of that one folder of the jar: none of a folder in it, and none of the bridges to Java.
mkdir -p "$into"
folder="org/bytedeco/ffmpeg/$system/"
if command -v unzip > /dev/null; then
  names() { unzip -Z1 "$jar"; }
  bytes() { unzip -p "$jar" "$1"; }
else
  # Windows has no unzip, and a tar of its own that reads a zip; the tar of Git's bash does not.
  tar=${SYSTEMROOT:-/c/Windows}/System32/tar.exe
  names() { "$tar" -tf "$jar"; }
  bytes() { "$tar" -xOf "$jar" "$1"; }
fi
names | tr -d '\r' | while IFS= read -r name; do
  own=${name#"$folder"}
  case $own in "$name" | '' | */* | *jni*) continue ;; esac
  printf '%s\n' "$name"
done > "$work/names"
[ -s "$work/names" ] || { echo "ffmpeg.sh: nothing for $system in the jar" >&2; exit 1; }
while IFS= read -r name; do bytes "$name" < /dev/null > "$into/${name##*/}"; done < "$work/names"

# bytedeco's Linux libraries lean on the system's, and do not look beside themselves for the ones that are there: the packages'
# Depends name them all, and tools/rewrite/ffmpeg-linux.sh holds the packages to it.
if [ "$system" = linux-x86_64 ]; then
  chmod 755 "$into/ffmpeg"
  missing=$(ldd "$into/ffmpeg" | awk '/not found/ { print $1 }' | sort -u | tr '\n' ' ')
  [ -z "$missing" ] || { echo "ffmpeg.sh: this system has no $missing(the packages: rust/packaging/app/linux/control)" >&2; exit 1; }
fi

# A jar does not say what may be run.
end=; [ "$system" != windows-x86_64 ] || end=.exe
for program in ffmpeg ffprobe; do
  chmod 755 "$into/$program$end"
  "$into/$program$end" -version > "$work/said"
  sed -n 1p "$work/said"
  grep -q "^$program version ${version%%-*}" "$work/said" || { echo "ffmpeg.sh: that is not $program ${version%%-*}" >&2; exit 1; }
  if grep -qE -- '--enable-(gpl|nonfree)' "$work/said"; then echo "ffmpeg.sh: $program is not under the LGPL" >&2; exit 1; fi
done
done=yes
