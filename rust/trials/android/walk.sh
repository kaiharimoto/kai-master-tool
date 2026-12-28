#!/usr/bin/env bash
# The trial's walk on a running emulator, and nothing else: install, launch, tap the page and the field, type, go Home and come
# back, with a screenshot at each step. Every step is run and judged by the app's own log lines (src/logcat.rs: fixed
# tags, each line numbered), read after a mark taken before the step, so a line from an earlier step never counts for a
# later one. Fails at the end when a step's line did not come, when the app crashed or panicked, or when it is gone.
# Two steps after those checks are reported and never failed: Back, and the activity destroyed and made anew in the
# same process.
#
#   walk.sh <apk> <out-folder>
#
# Writes into <out-folder>: one picture a step, the whole log, the crash buffer, the trial's own lines, the input
# method's state after the tap, the app's memory, and summary.md (also added to the run's summary on GitHub).
set -u
ANDROID_SERIAL=$("$(dirname "${BASH_SOURCE[0]}")/../../../tools/android/emulator-only.sh") || exit 2
export ANDROID_SERIAL

apk=${1:?apk}
out=${2:?out folder}
pkg=trial.rustskia.gameactivity
activity=$pkg/trial.rustskia.TrialActivity
tags="TrialStart TrialLife TrialSurface TrialFrame TrialTouch TrialKey TrialIme TrialPanic"
mkdir -p "$out"
summary="$out/summary.md"
: > "$summary"
failed=0

note() { echo "$*" | tee -a "$summary"; }
pass() { note "- ok: $*"; }
fail() { note "- **failed: $***"; failed=1; }

# The trial's own lines, as `I/<tag>: #<n> +<ms>ms <words>`.
lines() { adb logcat -d -v tag -s $tags 2>/dev/null | tr -d '\r'; }
# The highest line number so far: the mark a step's lines must come after.
mark() { lines | sed -n 's/^[A-Z]\/[A-Za-z]*: #\([0-9]*\) .*/\1/p' | sort -n | tail -1 | grep . || echo 0; }
# Lines under <tag> numbered after <since>.
after() {
  lines | awk -v since="$1" -v tag="$2" '
    index($0, "/" tag ":") == 2 && match($0, /#[0-9]+ /) { if (substr($0, RSTART + 1, RLENGTH - 2) + 0 > since) print }'
}
# Waits up to <seconds> for a line under <tag> after <since> matching the extended regex <pattern>.
wait_for() {
  local since=$1 tag=$2 pattern=$3 seconds=$4 end=$((SECONDS + $4))
  while [ "$SECONDS" -lt "$end" ]; do
    after "$since" "$tag" | grep -E -q -- "$pattern" && return 0
    sleep 1
  done
  return 1
}
# Expects a line, saying which step it proves.
expect() {
  local since=$1 tag=$2 pattern=$3 seconds=$4 what=$5
  if wait_for "$since" "$tag" "$pattern" "$seconds"; then
    pass "$what: $(after "$since" "$tag" | grep -E -- "$pattern" | head -1 | cut -c1-220)"
  else
    fail "$what (no $tag line matching /$pattern/ within ${seconds}s)"
  fi
}
# Expects a touch to start where `input tap` made it, within 2 pixels, on <what> (the field or the page).
expect_tap() {
  local since=$1 x=$2 y=$3 what=$4 line got_x got_y
  if ! wait_for "$since" TrialTouch "started at [0-9]+,[0-9]+ pointer [0-9]+ on the " 10; then
    fail "tap at $x,$y: no touch reached the app"
    return
  fi
  line=$(after "$since" TrialTouch | grep -E 'started at ' | head -1)
  got_x=$(echo "$line" | sed -n 's/.*started at \([0-9]*\),\([0-9]*\) .*/\1/p')
  got_y=$(echo "$line" | sed -n 's/.*started at \([0-9]*\),\([0-9]*\) .*/\2/p')
  got_x=${got_x:-999999}
  got_y=${got_y:-999999}
  if [ $(( (got_x - x) * (got_x - x) )) -le 4 ] && [ $(( (got_y - y) * (got_y - y) )) -le 4 ] && echo "$line" | grep -q "on the $what"; then
    pass "tap at $x,$y landed at $got_x,$got_y on the $what"
  else
    fail "tap at $x,$y on the $what: the app saw ${line#*: }"
  fi
}
shot() { adb exec-out screencap -p > "$out/$1.png" 2>/dev/null || fail "screenshot $1"; }
alive() { [ -n "$(adb shell pidof "$pkg" 2>/dev/null | tr -d '\r')" ]; }

# The screen: its size in pixels and its density, the override where one is set.
size=$(adb shell wm size | tr -d '\r' | tail -1 | sed 's/.*: //')
width=${size%x*}
height=${size#*x}
dpi=$(adb shell wm density | tr -d '\r' | tail -1 | sed 's/.*: //')
px() { awk -v dp="$1" -v dpi="$dpi" 'BEGIN { printf "%d", dp * dpi / 160 + 0.5 }'; }
note "## The trial on $(adb shell getprop ro.product.model | tr -d '\r'), API $(adb shell getprop ro.build.version.sdk | tr -d '\r'), ${width}x${height} at ${dpi} dpi"
note ""

# The scene's places, in dp (src/scene.rs): the status bar's 48, the specimen's 336, then the field, 48 high, 24 in.
page_x=$(px 144); page_y=$(px 198)
field_x=$(px 84); field_y=$(px 408)

adb logcat -G 8M >/dev/null 2>&1
adb logcat -b all -c
# Show the soft keyboard even when the emulator reports a hardware keyboard.
adb shell settings put secure show_ime_with_hard_keyboard 1
if adb install -r -g "$apk" > "$out/install.txt" 2>&1; then pass "installed $(basename "$apk")"; else fail "install: $(tail -1 "$out/install.txt")"; fi

# 1. Launch: the library loads, a GL context and surface are made, and the first frame reads back right from the GPU.
m=$(mark)
adb shell am start -W -n "$activity" > "$out/launch.txt" 2>&1
note "- launch: $(grep -E 'TotalTime|WaitTime' "$out/launch.txt" | tr -d '\r' | tr '\n' ' ')"
expect "$m" TrialStart 'android_main: GameActivity' 30 "android_main ran"
expect "$m" TrialStart 'kit: Instrument Sans read' 30 "the kit's fonts and the specimen read"
expect "$m" TrialSurface 'GL made: ' 30 "GLES context"
expect "$m" TrialSurface 'surface 1 made' 30 "first surface"
expect "$m" TrialFrame 'surface 1 frame 1 drawn: .*readback 5/5 right' 30 "first frame drawn on the GPU and read back"
sleep 2
shot 1-launched

# 2. A tap on the page, away from the field: it lands where it was made.
m=$(mark)
adb shell input tap "$page_x" "$page_y"
expect_tap "$m" "$page_x" "$page_y" page
expect "$m" TrialTouch 'ended at .* on the page' 10 "tap on the page ended"
sleep 1
shot 2-tapped-page

# 3. A tap on the field: focus, the keyboard asked for, and the input method shows it.
m=$(mark)
adb shell input tap "$field_x" "$field_y"
expect_tap "$m" "$field_x" "$field_y" field
expect "$m" TrialIme 'keyboard asked for' 10 "the keyboard asked for"
# The input method may start cold: its state is read for up to 20 seconds before the step fails.
shown=""
for _ in $(seq 1 20); do
  adb shell dumpsys input_method > "$out/input-method-after-tap.txt" 2>&1
  shown=$(grep -E -o 'mInputShown=true|mWindowVisible=true' "$out/input-method-after-tap.txt" | sort -u | tr '\n' ' ')
  [ -n "$shown" ] && break
  sleep 1
done
if [ -n "$shown" ]; then pass "the soft keyboard is shown ($shown)"; else fail "the soft keyboard is not shown (input-method-after-tap.txt)"; fi
shot 3-keyboard

# 4. Typing: `input text` sends key events; whether they reach the app as key events or through the input method is
# what the two tags tell apart. A Delete and one more letter check editing, not only adding.
# Each part takes its own mark: a frame drawn halfway through "neue" already says "neu".
typing=$(mark)
m=$typing
adb shell input text neue
expect "$m" TrialFrame 'typed "neue"' 15 "typed neue"
sleep 1
m=$(mark)
adb shell input keyevent KEYCODE_DEL
expect "$m" TrialFrame 'typed "neu"' 15 "Delete took a letter off"
sleep 1
m=$(mark)
adb shell input text e
expect "$m" TrialFrame 'typed "neue"' 15 "typed it back"
keys=$(after "$typing" TrialKey | grep -c 'pressed')
states=$(after "$typing" TrialIme | grep -c 'state: ')
note "- typing arrived as $keys key events and $states input method states"
sleep 1
shot 4-typed

# 5. Home: the window and its surface go.
m=$(mark)
adb shell input keyevent KEYCODE_HOME
expect "$m" TrialLife 'suspended: the window is going; typed so far "neue"' 15 "suspended at Home"
expect "$m" TrialSurface 'surface 1 let go' 15 "the surface let go"
sleep 3
shot 5-home

# 6. Back again: a new surface on the same GL and Skia contexts, the same activity, and the text still there.
m=$(mark)
adb shell am start -W -n "$activity" > "$out/return.txt" 2>&1
expect "$m" TrialLife 'resumed' 15 "resumed"
expect "$m" TrialSurface 'surface 2 made: .*kept from before' 15 "a second surface on the kept contexts"
expect "$m" TrialFrame 'surface 2 frame 1 drawn: .*typed "neue".*readback 5/5 right' 15 "first frame after the return, text kept"
if after "$m" TrialStart | grep -q 'android_main'; then fail "android_main ran again: the activity was made anew"; else pass "the same android_main carried on"; fi
sleep 2
shot 6-back

# The end: still running, no panic, nothing in the crash buffer.
if alive; then pass "still running"; else fail "the app is gone"; fi
lines > "$out/trial.txt"
adb logcat -d > "$out/logcat.txt" 2>&1
adb logcat -d -b crash > "$out/crash.txt" 2>&1
adb shell dumpsys meminfo "$pkg" > "$out/meminfo.txt" 2>&1
if grep -q 'TrialPanic' "$out/trial.txt"; then fail "panicked: $(grep TrialPanic "$out/trial.txt" | head -1)"; else pass "no panic"; fi
if [ -n "$(tr -d '[:space:]' < "$out/crash.txt")" ]; then fail "the crash buffer is not empty (crash.txt)"; else pass "the crash buffer is empty"; fi
if grep -E -A3 'FATAL EXCEPTION|Fatal signal' "$out/logcat.txt" | grep -q "$pkg"; then
  fail "a fatal error names the app (logcat.txt)"
fi
note "- renderer: $(grep -h -o 'GL made: .*' "$out/trial.txt" | head -1)"
note "- memory: $(grep -E 'TOTAL PSS|TOTAL:' "$out/meminfo.txt" | head -1 | tr -s ' ')"

# 7 and 8. Reported, never failed, and run after the checks above, so nothing here can fail them.
#
# 7. Back: GameActivity's glue hands Back to the app (its key filter passes it), so the activity should stay.
note ""
note "### Back (reported only)"
m=$(mark)
before=$(adb shell pidof "$pkg" 2>/dev/null | tr -d '\r')
adb shell input keyevent KEYCODE_BACK
sleep 3
shot 7-back-pressed
after "$m" TrialKey | grep -E 'BrowserBack' | head -1 | sed 's/^/- the app was handed Back: /' | cut -c1-200 | tee -a "$summary"
after "$m" TrialLife | grep -E 'suspended|resumed' | sed 's/^/- /' | cut -c1-200 | tee -a "$summary"
note "- the activity in front: $(adb shell dumpsys activity activities | tr -d '\r' | grep -E -m1 'topResumedActivity|mResumedActivity' | sed 's/^ *//' | cut -c1-160)"

# 8. The activity made anew in the same process, as Android may do at any time: with "Don't keep activities" on, Home
# destroys it and a launch makes a new one. winit 0.30 keeps its first event loop and refuses a second, so this is
# where R5's shell has to do something of its own.
note ""
note "### Destroyed and made anew in one process (reported only)"
adb shell am start -W -n "$activity" > /dev/null 2>&1
sleep 2
adb shell settings put global always_finish_activities 1
m=$(mark)
adb shell input keyevent KEYCODE_HOME
sleep 3
adb shell am start -W -n "$activity" > "$out/relaunch.txt" 2>&1
sleep 5
shot 8-made-anew
adb shell settings put global always_finish_activities 0
after_pid=$(adb shell pidof "$pkg" 2>/dev/null | tr -d '\r')
note "- process before ${before:-none}, after ${after_pid:-none}"
if after "$m" TrialStart | grep -q 'android_main'; then note "- android_main ran again"; else note "- android_main did not run again"; fi
after "$m" TrialLife | grep -E 'event loop refused|resumed|suspended|ended|failed' | sed 's/^/- /' | cut -c1-200 | tee -a "$summary"
if after "$m" TrialFrame | grep -q 'drawn'; then note "- a frame was drawn after the relaunch"; else note "- no frame was drawn after the relaunch"; fi
adb logcat -d > "$out/logcat-after-relaunch.txt" 2>&1
adb logcat -d -b crash > "$out/crash-after-relaunch.txt" 2>&1
if grep -q "ANR in $pkg" "$out/logcat-after-relaunch.txt"; then note "- the system reported the app not responding"; fi
if [ -n "$(tr -d '[:space:]' < "$out/crash-after-relaunch.txt")" ]; then note "- the crash buffer has an entry (crash-after-relaunch.txt)"; fi
lines > "$out/trial-after-relaunch.txt"

[ -n "${GITHUB_STEP_SUMMARY:-}" ] && cat "$summary" >> "$GITHUB_STEP_SUMMARY"
if [ "$failed" -ne 0 ]; then echo "The walk failed."; exit 1; fi
echo "The walk passed."
