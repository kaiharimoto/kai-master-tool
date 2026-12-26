#!/usr/bin/env bash
# The emulator with no way out, for a walk that opens the Kotlin app, or the Rust one in its place, and keeps pictures. With a network
# either fetches every card there is, and their names and art are then on pictures this public repository keeps. Asked before the app is first
# opened. `adb` itself, and what `adb reverse` lends, go on working.
#
# It ends well only where Android itself says that it has no network. A ping says nothing here: an emulator passes none on.
set -u
adb shell "svc wifi disable; svc data disable" > /dev/null 2>&1
for _ in $(seq 20); do
  adb shell dumpsys connectivity 2> /dev/null < /dev/null | tr -d '\r' | grep -qE '^ *Active default network: none' && exit 0
  sleep 1
done
echo "The emulator still has a network, so real cards would be on this walk's pictures: it is not begun." >&2
exit 1
