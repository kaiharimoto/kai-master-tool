#!/usr/bin/env bash
# Whether what `adb` reaches is an emulator, which every walk asks before anything else: they install over the app, give it every
# permission, type in it and change the system's settings. A person's own phone or tablet is refused, and nothing takes that off.
# Both are asked: the name adb knows it by, and what the device says of itself. No answer, or two devices, is a refusal.
#
# It says the name of the one it let through, and whoever asks holds adb to that name from then on:
#   ANDROID_SERIAL=$(…/emulator-only.sh) || exit 2; export ANDROID_SERIAL
# An emulator can end in the middle of a walk, and adb would hand what follows to whatever else is there.
refuse() {
  echo "Refused: $1. These walks install, type and change settings, so they run on an emulator alone. Nothing was done to it." >&2
  exit 2
}
serial=$(adb get-serialno 2> /dev/null | tr -d '\r\n')
case $serial in
  emulator-[0-9]*) ;;
  *) refuse "adb reaches '${serial:-nothing it can name}', which is no emulator's name" ;;
esac
export ANDROID_SERIAL=$serial
for named in ro.kernel.qemu ro.boot.qemu; do
  [ "$(adb shell getprop "$named" 2> /dev/null < /dev/null | tr -d '\r\n')" = 1 ] && { echo "$serial"; exit 0; }
done
refuse "$serial does not say of itself that it is an emulator"
