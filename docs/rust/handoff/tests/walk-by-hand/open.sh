#!/bin/bash
# open.sh <an empty folder> <room, as 1920x1080>: a window walked by hand from here on. NEUE names the program, and WK a folder for
# what is asked and answered. Linux with xvfb, openbox, xdotool, iproute2, at-spi2-core and gir1.2-atspi-2.0, and a python that has gi.
here=$(cd "$(dirname "$0")" && pwd); export OUT=$1 ROOM=$2 WK NEUE WW="$here/../../../../../tools/rewrite/window-walk.py"
: "${WK:?}" "${NEUE:?}"; mkdir -p "$OUT" "$WK"; cp "$here"/{serve,up}.py "$WK"; rm -f "$WK"/{ready,cmd.py,ans.txt}
nohup setsid python3.12 "$WK/up.py" > "$WK/up.log" 2>&1 < /dev/null &
for i in $(seq 1 40); do [ -f "$WK/ready" ] && exit; sleep 0.5; done; cat "$WK/up.log" "$OUT/bus.txt"
