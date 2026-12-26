#!/usr/bin/env bash
# A night of the Rust app on Linux (night.py), on a screen of its own and with no network but this computer: a network of its
# own holds nothing but itself, so the app's made-up library is never replaced by the real one.
#
#   tools/soak/night-linux.sh <neue-preview> <night> <out> [minutes] [library]
#
# Needs Xvfb, openbox, xdotool, python3-tk, and root or sudo for the network.
set -euo pipefail
if [ "${NEUE_NIGHT_ALONE:-}" != 1 ]; then
  as=(); [ "$(id -u)" = 0 ] || as=(sudo --preserve-env=PATH)
  exec "${as[@]}" unshare --net -- env NEUE_NIGHT_ALONE=1 "$0" "$@"
fi
# Its own computer is in reach once the loopback is up (SIOCSIFFLAGS): `ip` is not on every machine.
"${PYTHON:-/usr/bin/python3}" -c 'import fcntl, socket, struct; fcntl.ioctl(socket.socket(), 0x8914, struct.pack("16sH14x", b"lo", 0x49))'
unset HTTP_PROXY HTTPS_PROXY ALL_PROXY http_proxy https_proxy all_proxy
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export DISPLAY=:$((90 + RANDOM % 100))
Xvfb "$DISPLAY" -screen 0 1600x900x24 -nolisten tcp >/dev/null 2>&1 &
screen=$!
# What root wrote is given to whoever asked for the night: the app's log folder is its owner's alone.
out="$3"
trap 'kill $screen 2>/dev/null || true; [ -z "${SUDO_UID:-}" ] || chown -R "$SUDO_UID:$SUDO_GID" "$out" || true' EXIT
sleep 2
openbox >/dev/null 2>&1 &
sleep 1
"${PYTHON:-/usr/bin/python3}" "$here/night.py" run "$@"
