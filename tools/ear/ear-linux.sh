#!/usr/bin/env bash
# The app read by Orca, a real screen reader, on a screen of its own: what Orca says is written down and no sound is made
# (tools/ear/orca_says.py). A made-up home, and no network but this computer.
#
#   tools/ear/ear-linux.sh <neue-preview> <data folder> <out> [walk.py and its words]
#
# With a walk it plays that and ends; without one it stays open until <out>/stop is there, for tools/ear/hear.py to press keys in.
# Needs orca, at-spi2-core, xdotool, openbox, Xvfb and dbus-run-session (Ubuntu's packages), and root or sudo for the network.
set -euo pipefail
if [ "${NEUE_EAR_ALONE:-}" != 1 ]; then
  as=(); [ "$(id -u)" = 0 ] || as=(sudo --preserve-env=PATH)
  exec "${as[@]}" unshare --net -- env NEUE_EAR_ALONE=1 dbus-run-session -- "$0" "$@"
fi
python="${ORCA_PYTHON:-/usr/bin/python3}"
"$python" -c 'import fcntl, socket, struct; fcntl.ioctl(socket.socket(), 0x8914, struct.pack("16sH14x", b"lo", 0x49))'
unset HTTP_PROXY HTTPS_PROXY ALL_PROXY http_proxy https_proxy all_proxy
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
app="$(realpath "$1")"; mkdir -p "$2" "$3"; data="$(realpath "$2")"; out="$(realpath "$3")"; shift 3
rm -f "$out/stop" "$out/says.tsv"
export HOME="$out/home" XDG_DATA_HOME="$out/home/.local/share" XDG_CONFIG_HOME="$out/home/.config" XDG_RUNTIME_DIR="$out/run"
mkdir -p "$XDG_DATA_HOME/orca" "$XDG_CONFIG_HOME" "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
export EAR_SAYS="$out/says.tsv" NEUE_RS_DATA_DIR="$data" NO_AT_BRIDGE=0 LANG="${LANG:-C.UTF-8}"
export DISPLAY=:$((90 + RANDOM % 100))
started=()
trap 'kill "${started[@]}" 2>/dev/null || true' EXIT
Xvfb "$DISPLAY" -screen 0 1600x900x24 -nolisten tcp >/dev/null 2>&1 & started+=($!)
sleep 2
openbox >/dev/null 2>&1 & started+=($!)
printf 'DISPLAY=%s\nDBUS_SESSION_BUS_ADDRESS=%s\nEAR_SAYS=%s\n' "$DISPLAY" "$DBUS_SESSION_BUS_ADDRESS" "$EAR_SAYS" >"$out/env"
/usr/libexec/at-spi-bus-launcher --launch-immediately --screen-reader=1 >"$out/bus.txt" 2>&1 & started+=($!)
sleep 1
cp "$here/orca_says.py" "$XDG_DATA_HOME/orca/orca-customizations.py"
"$python" /usr/bin/orca --replace --debug-file "$out/orca-debug.txt" >"$out/orca.txt" 2>&1 & started+=($!)
for _ in $(seq 40); do [ -s "$EAR_SAYS" ] && break; sleep 0.5; done
[ -s "$EAR_SAYS" ] || { echo "Orca did not start"; tail -20 "$out/orca.txt"; exit 1; }
"$app" >"$out/app.txt" 2>&1 & started+=($!)
if [ $# -gt 0 ]; then "$python" "$@"; else while [ ! -e "$out/stop" ]; do sleep 1; done; fi
