#!/usr/bin/env bash
# One package of a release installed and opened on its own system, as a person does it, before anything is published
# (docs/release/rust-release.md):
#   start.sh <linux|macos|windows|android> <the version> <the package>
# The app is to stay open, keep a library, and write the version it was released as in its log. It installs Neue and opens it on
# the data folder there is, so it runs only on a machine made to be thrown away: NEUE_THROWAWAY=1.
set -euo pipefail
[ "${NEUE_THROWAWAY:-}" = 1 ] || { echo "NEUE_THROWAWAY=1 says this machine may be changed"; exit 2; }
system=$1 version=$2 package=$3
fail() { echo "::error::$system: $*"; exit 1; }

waits() { # <the app's data folder>
  local data=$1
  for _ in $(seq 60); do
    if [ -f "$data/logs/neue.log" ] && ls "$data"/*.db > /dev/null 2>&1; then break; fi
    sleep 1
  done
  [ -f "$data/logs/neue.log" ] || fail "no log after a minute: the app never began"
  ls "$data"/*.db > /dev/null 2>&1 || { cat "$data/logs/neue.log"; fail "the app kept no library in a minute"; }
  grep -qF " $version " "$data/logs/neue.log" || { cat "$data/logs/neue.log"; fail "the app does not say it is $version"; }
  # A folder with an update's or a crash's remains is no clean start.
  [ ! -s "$data/crash.txt" ] || { cat "$data/crash.txt"; fail "it crashed"; }
}

case $system in
  linux)
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -q > /dev/null
    # The package's own dependencies and an X server, and nothing recommended: what it forgets to ask for is missing here.
    apt-get install -y -q --no-install-recommends "$(realpath "$package")" xvfb xauth procps > /dev/null
    exe=/opt/neue-master-tool/bin/NeueMasterTool
    home=$(mktemp -d)
    env XDG_DATA_HOME="$home/.local/share" HOME="$home" timeout -k 5 150 xvfb-run -a "$exe" > "$home/said.txt" 2>&1 &
    waits "$home/.local/share/neue-master-tool" || { cat "$home/said.txt"; exit 1; }
    sleep 10
    pgrep -f "^$exe" > /dev/null || { cat "$home/said.txt"; fail "it did not stay open"; }
    pkill -f "^$exe" || true
    wait || true ;;
  macos)
    at=$(mktemp -d)
    hdiutil attach -quiet -nobrowse -readonly -mountpoint "$at" "$package"
    ditto "$at/NeueMasterTool.app" /Applications/NeueMasterTool.app
    hdiutil detach -quiet "$at"
    codesign --verify --strict /Applications/NeueMasterTool.app
    open /Applications/NeueMasterTool.app
    waits "$HOME/Library/Application Support/NeueMasterTool"
    sleep 10
    pgrep -f /Applications/NeueMasterTool.app/Contents/MacOS/ > /dev/null || fail "it did not stay open"
    pkill -f /Applications/NeueMasterTool.app/Contents/MacOS/ || true ;;
  windows)
    # The two slashes keep Git's shell from reading an option as a path.
    msiexec //i "$(cygpath -w "$package")" //qn //norestart || fail "the installer ended with $?"
    exe="$(cygpath "$LOCALAPPDATA")/NeueMasterTool/NeueMasterTool.exe"
    [ -f "$exe" ] || fail "no program where the shortcuts lead"
    "$exe" &
    waits "$(cygpath "$APPDATA")/NeueMasterTool"
    sleep 10
    tasklist //FI "IMAGENAME eq NeueMasterTool.exe" | grep NeueMasterTool > /dev/null || fail "it did not stay open"
    taskkill //F //IM NeueMasterTool.exe > /dev/null || true ;;
  android)
    id=com.kaiharimoto.mastertool
    adb wait-for-device
    [ "$(adb shell getprop ro.kernel.qemu | tr -d '\r')" = 1 ] || [ "$(adb shell getprop ro.boot.qemu | tr -d '\r')" = 1 ] || fail "this is no emulator"
    adb install "$package" > /dev/null
    # Read to its end: a grep that is content early ends the pipe, and with pipefail that counts as a failure.
    is=$(adb shell dumpsys package "$id" | tr -d '\r' | sed -n 's/^ *versionName=//p' | sort -u)
    [ "$is" = "$version" ] || fail "installed as ${is:-nothing}, not $version"
    adb logcat -c
    adb shell am start -W -n "$(adb shell cmd package resolve-activity --brief -c android.intent.category.LAUNCHER "$id" | tr -d '\r' | tail -1)" > /dev/null
    sleep 30
    adb shell pidof "$id" > /dev/null || { adb logcat -d -b crash | head -40; fail "it did not stay open"; } ;;
  *) fail "no such system" ;;
esac
echo "$system: $version installed, opened and stayed open"
