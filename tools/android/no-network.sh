#!/usr/bin/env bash
# The emulator without a network, or an end with 1:
#   no-network.sh          before the Kotlin app is opened where pictures of it are kept
#   no-network.sh back     as it was
# With a network the app fetches every card there is, and the pictures of a walk are where anybody can fetch them: they are to hold
# nothing but what is made up. It is Android that says whether a network is left, not a ping, which an emulator may drop either way.
# Whoever calls it has asked emulator-only.sh first, and holds adb to what that let through.
set -uo pipefail
: "${ANDROID_SERIAL:?emulator-only.sh is asked first}"
if [ "${1:-}" = back ]; then
  adb shell 'svc wifi enable; svc data enable; su 0 svc wifi enable; su 0 svc data enable' > /dev/null 2>&1
  exit 0
fi
for _ in $(seq 15); do
  # Android 8's shell may not switch Wi-Fi off (CHANGE_WIFI_STATE, runs 52994907657 and 53005370780): there it is the emulator's own root.
  adb shell 'svc wifi disable; svc data disable; su 0 svc wifi disable; su 0 svc data disable' > /dev/null 2>&1
  if adb shell dumpsys connectivity 2> /dev/null | tr -d '\r' | grep -q '^ *Active default network: none *$'; then echo "no network"; exit 0; fi
  sleep 2
done
echo "Android still has a network: $(adb shell dumpsys connectivity 2> /dev/null | tr -d '\r' | grep -m1 'Active default network')" >&2
exit 1
