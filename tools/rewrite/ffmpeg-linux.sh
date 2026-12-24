#!/usr/bin/env bash
# The Linux package alone on a bare Ubuntu: ffmpeg-linux.sh <the .deb> [<a report to write>]
# It is installed with nothing but what its Depends name, and then the app's FFmpeg starts from where it was installed, finds every
# library and draws a second of video. It installs packages, so it runs only as root on a machine made to be thrown away (a
# container), and asks for that to be said: NEUE_THROWAWAY=1.
set -euo pipefail
[ "${NEUE_THROWAWAY:-}" = 1 ] || { echo "NEUE_THROWAWAY=1 says this machine may be changed"; exit 2; }
deb=$(realpath "$1") report=${2:-/dev/null}
export DEBIAN_FRONTEND=noninteractive
say() { echo "$*" | tee -a "$report"; }
fail() { say "FAILED: $*"; exit 1; }
system=$(. /etc/os-release && echo "$PRETTY_NAME")

apt-get update -q > /dev/null
apt-get install -y -q --no-install-recommends "$deb" > /dev/null || fail "the package does not install on $system"
package=$(dpkg-deb -f "$deb" Package)
folder=$(dpkg -L "$package" | sed -n 's#/ffmpeg/ffmpeg$#/ffmpeg#p')
[ -n "$folder" ] || fail "the package holds no FFmpeg"
missing=$(ldd "$folder/ffmpeg" | grep 'not found' | sort -u || true)
[ -z "$missing" ] || fail "on $system the package does not ask for: $missing"
for program in ffmpeg ffprobe; do
  "$folder/$program" -version > /tmp/said 2>&1 || { cat /tmp/said; fail "$program does not start on $system"; }
done
"$folder/ffmpeg" -v error -f lavfi -i testsrc=duration=1:size=320x240:rate=10 -c:v libvpx-vp9 -y /tmp/drawn.mp4 || fail "FFmpeg draws nothing on $system"
[ -s /tmp/drawn.mp4 ] || fail "FFmpeg draws nothing on $system"
say "- The package alone on a bare $system: installed, and its FFmpeg starts and draws"
