#!/usr/bin/env bash
# The Android preview's walk on a running emulator, and on nothing else (docs/rust/R5.md): install, launch seeding the made-up
# scene, check the builder drew, add a card from the pool by a double-tap, drag a card onto the deck, type in the search
# and check the pool narrowed, go Home and come back, open a card and close it with Back, Back again to the system's
# own back, and open the app afresh on the deck it saved. A picture at each step.
#
# R5.2's steps after those: a request to the pool's host through the platform verifier; Import's menu, its file and
# picture entries reaching the system's picker; a deck file and a picture of several codes handed in by the path the
# picker's answer takes, and each opened with its counts; the camera's scanner opened, the camera granted by the walk,
# frames analysed and Back with nothing read; the export written and the share sheet reached; then a Rust panic, a Java
# exception and a native crash, each shown on the next launch by the theme-free crash screen, Share reaching the share
# sheet and Continue clearing it into the builder, each kept in the crash journal.
#
# R5.3's steps between those: the Duel Companion opened from a phone's More and by its shortcut's intent, into a running
# app and from nothing; its clock run on across Home, a total changed and undone, the match kept by a new process; a card
# found by its name, its face leaning as the emulator's sensors move, its words, and Back a step at a time; Standby, with no
# frame drawn for ten seconds; the shortcut asked of the launcher; the screen turned and turned back; a deck file another
# app opens, into a running app and from nothing, and never a second time; and the crash reports' frames named.
#
# R7.7d's step at the end of those: a take recorded over a show with the emulator's camera and microphone, each allowed by the
# walk on Android's own dialog, a chapter marked and the take stopped; made into a video by the phone's encoder; and the video
# handed to the share sheet. The take and its video are kept beside the pictures.
#
# R7.8h's step after it: Ai asked on a made-up model this computer serves (walk-model.py), another app put in front while it
# answers, the service that keeps it alive, the answer whole and told by a notification, and read off the screen.
#
# Every step is judged by the app's own log lines (src/log.rs: fixed tags, each line numbered), read after a mark taken
# before it, so a line from an earlier step never counts for a later one; where the app's controls and cards stand is
# read from its NeueLayout lines, in pixels of the screen, never worked out here. Fails at the end when a step's line
# did not come, when the app crashed or panicked, or when it is gone.
#
#   walk.sh <apk> <out-folder> [<codes.png> <main> <extra> <side>]
#
# <codes.png> is one picture holding every part of a deck's split code, drawn by an encoder that is not ZXing (the
# workflow's qrencode and ImageMagick, from `cargo run -p neue-android --example codes -- --part 200`), and the counts
# the deck it opens must have. Without it the picture's step fails: it never passes silently.
#
# Writes into <out-folder>: one picture a step, the whole log, the crash buffer, the app's own lines, the input
# method's state, the app's memory, and summary.md (also added to the run's summary on GitHub).
set -u
ANDROID_SERIAL=$("$(dirname "${BASH_SOURCE[0]}")/../../../tools/android/emulator-only.sh") || exit 2
export ANDROID_SERIAL

apk=${1:?apk}
out=${2:?out folder}
codes=${3:-}
codes_counts="${4:-} ${5:-} ${6:-}"
pkg=rs.neue.preview
# The front door: a crash kept from last time is shown there, else it opens the builder with the launch's extras.
activity=$pkg/.StartActivity
tags="NeueStart NeueLife NeueSurface NeueFrame NeueLayout NeueTouch NeueKey NeueIme NeueBack NeueSave NeuePanic NeueCrash NeueAsk NeueNet NeueScan NeueCompanion NeueScreen NeueTilt NeueTakes NeueAi"
mkdir -p "$out"
summary="$out/summary.md"
: > "$summary"
failed=0

note() { echo "$*" | tee -a "$summary"; }
pass() { note "- ok: $*"; }
fail() { note "- **failed: $***"; failed=1; }

# The app's own lines, as `I/<tag>: #<n> +<ms>ms <words>`. logcat pads a tag shorter than eight characters with spaces
# before its colon (`I/NeueIme : …`), which the first walk did not read.
lines() { adb logcat -d -v tag -s $tags 2>/dev/null | tr -d '\r'; }
# The highest line number so far: the mark a step's lines must come after. Numbers start again with each process, so
# a step that starts a new one clears the log first (`fresh`).
mark() { lines | sed -n 's/^[A-Z]\/[A-Za-z]* *: #\([0-9]*\) .*/\1/p' | sort -n | tail -1 | grep . || echo 0; }
# Lines under <tag> numbered after <since>.
after() {
  lines | awk -v since="$1" -v tag="$2" '
    $0 ~ ("^[A-Z]/" tag " *: ") && match($0, /#[0-9]+ /) { if (substr($0, RSTART + 1, RLENGTH - 2) + 0 > since) print }'
}
# The log kept so far under <name>, then cleared: what comes next is a new process's, numbered from 1.
fresh() {
  lines > "$out/neue-$1.txt"
  adb logcat -d > "$out/logcat-$1.txt" 2>&1
  adb logcat -b all -c
}
# Waits up to <seconds> for a line under <tag> after <since> matching the extended regex <pattern>.
wait_for() {
  local since=$1 tag=$2 pattern=$3 end=$((SECONDS + $4))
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
    pass "$what: $(after "$since" "$tag" | grep -E -- "$pattern" | head -1 | cut -c1-240)"
  else
    fail "$what (no $tag line matching /$pattern/ within ${seconds}s)"
  fi
}
shot() { adb exec-out screencap -p > "$out/$1.png" 2>/dev/null || fail "screenshot $1"; }
alive() { [ -n "$(adb shell pidof "$pkg" 2>/dev/null | tr -d '\r')" ]; }

# The page's last layout, said in numbered lines (`layout <n>: …`) and closed by `layout <n> ends: form … addable=…`,
# and the middle of the box <name> in it, in pixels of the screen: `x y`, or nothing where it is not on the page.
layout() {
  local all n
  # Since the page was last begun: Android may make the activity again in the same process, as it does its own launcher's
  # just after a new emulator boots, and the layouts are then numbered from one again.
  all=$(lines | awk '/^[A-Z]\/NeueStart *: .*android_main:/ { since = "" } /^[A-Z]\/NeueLayout *: / { since = since $0 "\n" } END { printf "%s", since }')
  n=$(echo "$all" | sed -n 's/.* layout \([0-9]*\) ends: .*/\1/p' | tail -1)
  [ -n "$n" ] && echo "$all" | grep -E " layout $n(:| ends:) "
}
centre() {
  layout | tr ' ' '\n' | grep "^$1=" | head -1 | sed 's/^[^=]*=//' |
    awk -F, '{ printf "%d %d", ($1 + $3) / 2, ($2 + $4) / 2 }'
}
# The form the page is laid out as now.
form_now() { layout | sed -n 's/.* ends: form \(.*\) page .*/\1/p'; }
wait_form() {
  local end=$((SECONDS + $2))
  while [ "$SECONDS" -lt "$end" ]; do
    [ "$(form_now)" = "$1" ] && return 0
    sleep 1
  done
  return 1
}
# The deck's cards in all, and the pool's results shown, from the last frame drawn.
frame() { lines | grep -E '^[A-Z]/NeueFrame *: ' | tail -1; }
total() { frame | sed -n 's/.*deck main \([0-9]*\) extra \([0-9]*\) side \([0-9]*\);.*/\1 \2 \3/p' | awk '{ print $1 + $2 + $3 }'; }
# The open deck's name, which tells two decks of as many cards apart.
named() { frame | sed -n 's/.*; named "\([^"]*\)";.*/\1/p'; }
# Waits up to <seconds> for the deck <named> to be the open one.
wait_deck() {
  local end=$((SECONDS + $2))
  while [ "$SECONDS" -lt "$end" ]; do
    [ "$(named)" = "$1" ] && return 0
    sleep 1
  done
  return 1
}
pool() { frame | sed -n 's/.*; pool \([0-9]*\) of \([0-9]*\) query.*/\1/p'; }
# Waits up to <seconds> for the deck's total to be <want>.
wait_total() {
  local want=$1 end=$((SECONDS + $2))
  while [ "$SECONDS" -lt "$end" ]; do
    [ "$(total)" = "$want" ] && return 0
    sleep 1
  done
  return 1
}

# R5.2's tags are written by Rust and by Java, each numbering its own lines, so a step under them is judged by how many
# of the tag's lines came before it, never by a mark.
count() { lines | grep -c -E "^[A-Z]/$1 *: "; }
# A launch that carries something for the app is a new document's (NEW_TASK and MULTIPLE_TASK): Android takes a second
# plain launch of a running app for a tap on its icon, brings its window to the front and drops what the launch carried.
# The front door then hands the extras to the builder already open, as it is one activity for the whole system.
carrying="-f 0x18000000"
cafter() { lines | grep -E "^[A-Z]/$2 *: " | tail -n +$(( $1 + 1 )); }
cwait() {
  local since=$1 tag=$2 pattern=$3 end=$((SECONDS + $4))
  while [ "$SECONDS" -lt "$end" ]; do
    cafter "$since" "$tag" | grep -E -q -- "$pattern" && return 0
    sleep 1
  done
  return 1
}
cexpect() {
  local since=$1 tag=$2 pattern=$3 seconds=$4 what=$5
  if cwait "$since" "$tag" "$pattern" "$seconds"; then
    pass "$what: $(cafter "$since" "$tag" | grep -E -- "$pattern" | head -1 | cut -c1-240)"
  else
    fail "$what (no $tag line matching /$pattern/ within ${seconds}s; it said: $(cafter "$since" "$tag" | tail -3 | cut -c1-160 | tr '\n' ' '))"
  fi
}
# The activity on top of the screen, as the system names it.
top() { adb shell dumpsys activity activities 2>/dev/null | tr -d '\r' | grep -E 'topResumedActivity|mResumedActivity' | head -1; }
# Waits up to <seconds> for the activity on top to match <pattern>.
wait_top() {
  local pattern=$1 end=$((SECONDS + $2))
  while [ "$SECONDS" -lt "$end" ]; do
    top | grep -E -q -- "$pattern" && return 0
    sleep 1
  done
  return 1
}
# The middle of the box <name> once it is read twice in the same place: the bar moves as *Update* comes into it, some seconds after a
# start, and a list goes on gliding after the finger that drew it. After eight looks, where it was last.
stands() {
  local was now
  was=$(centre "$1")
  for _ in 1 2 3 4 5 6 7 8; do
    sleep 0.7
    now=$(centre "$1")
    [ "$now" = "$was" ] && break
    was=$now
  done
  echo "$now"
}
# A tap in the middle of the box <name> of the page's last layout; fails the step when it is not there. What the bar holds is pressed once
# it stands still (run 53125480558: Update had come in between, and the finger meant for More met it).
tap_name() {
  local x y
  case $1 in
    action:* | shell:* | ai:badge) read -r x y <<< "$(stands "$1")" ;;
    *) read -r x y <<< "$(centre "$1")" ;;
  esac
  if [ -z "${x:-}" ]; then fail "no $1 on the page to tap (layout: $(layout | tr ' ' '\n' | grep -E '^(action|menu):' | tr '\n' ' '))"; return 1; fi
  adb shell input tap "$x" "$y"
}
# The bar's More opened, and its row <name> tapped. More is taller than a phone: a row not on show has no height in the
# layout, one at the foot only a part of its own, so a finger draws the menu up until the row stands whole.
more() {
  local x y n met
  tap_name action:more || return 1
  sleep 2
  for _ in 1 2 3 4 5 6; do
    if [ "$(tall "menu:more:$1")" -ge 80 ]; then break; fi
    # Where More is now: the screen may have turned since it was pressed.
    read -r x y <<< "$(centre action:more)"
    adb shell input swipe "$x" "$(page_at 3 4)" "$x" "$(page_at 1 4)" 600
    sleep 1
  done
  if [ "$(tall "menu:more:$1")" -lt 80 ]; then fail "More's row $1 is not drawn into sight"; return 1; fi
  n=$(count NeueTouch)
  read -r x y <<< "$(stands "menu:more:$1")"
  adb shell input tap "$x" "$y"
  cwait "$n" NeueTouch 'pressed ' 5
  met=$(cafter "$n" NeueTouch | sed -n 's/.* pressed //p' | head -1)
  if [ "$met" != "menu:more:$1" ]; then fail "the finger meant More's row $1 and met ${met:-nothing}"; return 1; fi
}
# How tall the box <name> is on show, in pixels.
tall() { layout | tr ' ' '\n' | grep "^$1=" | head -1 | sed 's/^[^=]*=//' | awk -F, '{ h = $4 - $2 } END { print h + 0 }'; }
# How far down the screen <n> parts in <of> of the page's height are.
page_at() { layout | sed -n 's/.* ends: form .* page [0-9]*x\([0-9]*\) at [0-9]*,\([0-9]*\);.*/\1 \2/p' | awk -v n="$1" -v of="$2" '{ printf "%d", $2 + $1 * n / of }'; }
# A file into the app's own files, as the app's own user writes it: pushed, then copied by run-as.
into_files() {
  adb push "$1" "/data/local/tmp/$2" > /dev/null 2>&1 && adb shell run-as "$pkg" cp "/data/local/tmp/$2" "files/$2"
}
# The middle of the node whose resource id ends `:id/<name>` in the screen's accessibility tree, as `x y`: the
# permission controller's package is Google's on one image and Android's on another, its ids the same. The last look is taken away
# first: one that fails says nothing, and never where a button stood a step ago.
ui_centre() {
  adb shell "rm -f /sdcard/neue-ui.xml; uiautomator dump /sdcard/neue-ui.xml" > /dev/null 2>&1
  adb shell cat /sdcard/neue-ui.xml 2>/dev/null | tr '>' '\n' | grep -E "resource-id=\"[^\"]*:id/$1\"" | head -1 |
    sed -n 's/.*bounds="\[\([0-9]*\),\([0-9]*\)\]\[\([0-9]*\),\([0-9]*\)\]".*/\1 \2 \3 \4/p' |
    awk '{ printf "%d %d", ($1 + $3) / 2, ($2 + $4) / 2 }'
}
# Android's question answered with yes, and a <picture> of it: pressed again, twice at the most, while it stands there and the app has said
# no <heard> under <tag> since <n>. Whether the app hears of the yes is the caller's to judge. Fails where no question came.
press_yes() {
  local n=$1 tag=$2 heard=$3 picture=$4 pressed=0 ax ay
  for _ in 1 2 3 4 5 6 7 8; do
    read -r ax ay <<< "$(ui_centre permission_allow_foreground_only_button)"
    [ -n "${ax:-}" ] || read -r ax ay <<< "$(ui_centre permission_allow_button)"
    [ "$pressed" -gt 0 ] || shot "$picture"
    # Heard while the screen was read: what stands there may be the next question, which is not this one's to answer.
    if [ "$pressed" -gt 0 ] && cwait "$n" "$tag" "$heard" 1; then return 0; fi
    if [ -n "${ax:-}" ] && [ "$pressed" -lt 3 ]; then
      [ "$pressed" -eq 0 ] || note "- Android's question stands there after a yes at $ax,$ay, and is pressed again"
      adb shell input tap "$ax" "$ay"
      pressed=$((pressed + 1))
      cwait "$n" "$tag" "$heard" 5 && return 0
    fi
    sleep 1
  done
  [ "$pressed" -gt 0 ]
}
# Android's questions are a process of its own, frozen while nothing is asked. As it wakes it can believe what was allowed before: it then
# closes its question before anybody can answer it, and the answer is no, for the right is gone (once, on 31 December). Only this shell
# changes a right behind its back, so after it did, that process is ended here and reads what is allowed afresh.
asks_afresh() {
  local asker was
  for asker in $(adb shell pm list packages | tr -d '\r' | sed -n 's/^package:\(.*\.permissioncontroller\)$/\1/p'); do
    was=$(adb shell pidof "$asker" | tr -d '\r')
    adb shell am kill "$asker"
    note "- Android's questions, $asker: process ${was:-none} before, $(adb shell pidof "$asker" | tr -d '\r' | grep . || echo none) after"
  done
}
# A new process's page is laid out before Android gives its window the touches and the keys: one pressed in between is nobody's (run
# 52365141491). Asked after `fresh`, so that the word is this process's.
takes_presses() { wait_for 0 NeueLife 'focus gained' 20 || note "- after 20 s Android has given the app's window no presses"; }
# Import's menu opened from the bar: Import itself on a tablet's full bar, else More, then More's Import.
open_import() {
  if [ -n "$(centre action:import)" ]; then
    tap_name action:import
  else
    more import
  fi
  sleep 2
}

model=$(adb shell getprop ro.product.model | tr -d '\r')
size=$(adb shell wm size | tr -d '\r' | tail -1 | sed 's/.*: //')
dpi=$(adb shell wm density | tr -d '\r' | tail -1 | sed 's/.*: //')
# The form Kotlin's `FormFactor` gives this screen: a phone under 600 dp across its smallest width, upright when taller
# than wide. Both emulators call themselves sdk_gphone64_x86_64, so the model says nothing (the first walk read it).
want_form=$(echo "$size $dpi" | awk -F'[x ]' '{ w = $1 * 160 / $3; h = $2 * 160 / $3; s = (w < h) ? w : h
  if (s >= 600) print "tablet"; else if (h > w) print "phone upright"; else print "phone lying down" }')
note "## Neue (Rust preview) on $model, API $(adb shell getprop ro.build.version.sdk | tr -d '\r'), $size at $dpi dpi"
note ""

adb logcat -G 8M >/dev/null 2>&1
adb logcat -b all -c
# Show the soft keyboard even when the emulator reports a hardware keyboard.
adb shell settings put secure show_ime_with_hard_keyboard 1
# A crash the walk provokes is the app's to show on its next launch, not the system's dialog's to cover the screen with.
adb shell settings put global hide_error_dialogs 1
if adb install -r -g "$apk" > "$out/install.txt" 2>&1; then pass "installed $(basename "$apk")"; else fail "install: $(tail -1 "$out/install.txt")"; fi

# 1. Launch, seeding the made-up scene: the preview's own folder, the scene in its store, GL, and the first frame read
# back from the GPU: the paper where the page's corner is, then the first card's picture in the frame that has it.
m=$(mark)
adb shell am start -W -n "$activity" --ez neue.seed true > "$out/launch.txt" 2>&1
note "- launch: $(grep -E 'TotalTime|WaitTime' "$out/launch.txt" | tr -d '\r' | tr '\n' ' ')"
expect "$m" NeueStart "data folder /data/(user/[0-9]+|data)/$pkg/files/neue-rs-preview" 30 "the preview's own folder"
expect "$m" NeueStart 'seeded the made-up scene: 60 cards, a deck of 70, 60 pictures' 30 "the scene seeded into the store"
expect "$m" NeueStart 'builder: pool 60 cards; deck "deck" main 40 extra 15 side 15' 30 "the builder opened on the scene"
expect "$m" NeueSurface 'GL made: ' 30 "GLES and Skia"
expect "$m" NeueFrame 'surface 1 frame 1 drawn: .*paper read back right' 30 "the first frame drawn on the GPU and read back"
expect "$m" NeueFrame 'surface 1 frame [0-9]+ drawn: .*picture read back right' 30 "the first card's picture drawn"
expect "$m" NeueLayout 'card:main:0=' 30 "the page laid out, its cards where the walk can touch them"
# A layout is said a line at a time, and read in the middle it has no end yet.
wait_form "$want_form" 10
form=$(form_now)
if [ "$form" = "$want_form" ]; then pass "laid out as $form, as $size at $dpi dpi is"; else fail "laid out as $form, where $size at $dpi dpi is $want_form"; fi
# The pictures kept by the seed arrive in the frames after the first.
sleep 3
shot 1-launched

# 2. A tap on a pool card selects it and adds nothing.
start=$(total)
read -r x y <<< "$(centre card:pool:0)"
m=$(mark)
adb shell input tap "$x" "$y"
expect "$m" NeueTouch "finger 0 Up .*: handled; deck $start -> $start;" 10 "a tap on the pool at $x,$y selects and adds nothing"
expect "$m" NeueFrame 'selection Some\(InPool' 10 "the pool's card is selected"
sleep 2
shot 2-tapped
# On a phone a tap opens the card large as well, once no second tap can come (`viewSoon`): Back puts it away, or every step
# after this one lands on it.
if [ "${form%% *}" = phone ]; then
  expect "$m" NeueFrame 'viewing [0-9]+' 10 "a phone's tap opens the card large"
  m=$(mark)
  adb shell input keyevent KEYCODE_BACK
  expect "$m" NeueFrame 'viewing nothing' 10 "Back puts the card away"
fi

# The pool's cards in view a finger can still add to the Main Deck (the app's own word, `addable=` on its layout line):
# the Extra and Side Decks are full in the scene, and a card is held to three copies.
addable() { layout | tr ' ' '\n' | sed -n 's/^addable=//p' | tr ',' ' '; }

# Two taps as one double-tap at <x> <y>, then the shell's <more>. A slow emulator may put them further apart than the app's double-tap
# allows (`DOUBLE_TAP_MS`: 300 from the first finger's lift to the second's touch), which is two taps and opens the card large: the
# app's own log says when each was. Then the card is put away and it is done again, three times at most, and said. Whether they came
# close enough; what came of it is the caller's to judge.
double_tap() {
  local x=$1 y=$2 more=${3:-} try n gap
  for try in 1 2 3; do
    n=$(count NeueTouch)
    adb shell "input tap $x $y; sleep 0.05; input tap $x $y$more"
    cwait "$n" NeueTouch 'finger 0 Up ' 10
    sleep 2
    gap=$(cafter "$n" NeueTouch | sed -n 's/.*finger 0 \(Down\|Up\) .* t \([0-9]*\): .*/\1 \2/p' |
      awk '$1 == "Down" && up != "" { gap = ($2 - up + 100000) % 100000; print gap; exit } $1 == "Up" { up = $2 }')
    if [ -n "$gap" ] && [ "$gap" -le 300 ]; then return 0; fi
    note "- the emulator put the two taps at $x,$y ${gap:-an unknown number of} ms apart, where a double-tap allows 300: try $try of 3"
    [ "$try" = 3 ] && return 1
    # Out of sight already, where <more> is what put it there.
    adb shell am start -W -n "$activity" > /dev/null 2>&1
    sleep 1
    if frame | grep -q -E 'viewing [0-9]+'; then
      adb shell input keyevent KEYCODE_BACK
      sleep 2
    fi
  done
}

# 3. A card added from the pool by a finger: a double-tap. `input` on API 31 and up is `cmd input`, a call to the system,
# yet each still takes 150 ms or more on the emulators (the first walk: 186 ms apart on the tablet, 274 on the phone,
# against the 300 ms a double-tap allows), so the second follows after 50 ms more.
row=$(addable | awk '{ print $1 }')
if [ -z "$row" ]; then
  fail "no pool card in view can be added (layout: $(layout | cut -c1-200))"
else
  read -r x y <<< "$(centre "card:pool:$row")"
  before=$(total)
  m=$(mark)
  double_tap "$x" "$y"
  if wait_total "$((before + 1))" 8; then
    pass "a double-tap on card:pool:$row at $x,$y added it: the deck holds $(total), was $before"
  else
    fail "a double-tap on card:pool:$row at $x,$y added nothing ($before cards): $(after "$m" NeueTouch | grep 'Up ' | cut -c1-200 | tr '\n' ' ')"
  fi
fi
sleep 2
shot 3-added

# 4. A card dragged by a finger: held on a pool card, then drawn across and up onto the Main Deck, where it is let go.
# Held first, so a phone's pool, which scrolls up and down, gives the card to the finger (`NEUE.md` §1d). A finger's
# card is drawn above it and lands where it is drawn (`CarryOffset`), its middle a card's height and more over the
# fingertip, so the finger goes down to the Main Deck's fourth row and the card lands in its second or third.
row=$(addable | awk '{ print ($2 != "" ? $2 : $1) }')
read -r fx fy <<< "$(centre "card:pool:${row:-none}")"
read -r tx ty <<< "$(centre card:main:30)"
before=$(total)
if [ -z "$fx" ] || [ -z "$tx" ]; then
  # Never a gesture with a coordinate missing: a finger left down by it spoils every step after (the first walk).
  fail "the drag has nowhere to go: card:pool:${row:-none} at '${fx:-} ${fy:-}', card:main:30 at '${tx:-} ${ty:-}'"
else
  m=$(mark)
  adb shell "input motionevent DOWN $fx $fy; sleep 0.7; \
    input motionevent MOVE $(( fx + (tx - fx) / 4 )) $(( fy + (ty - fy) / 4 )); \
    input motionevent MOVE $(( fx + (tx - fx) / 2 )) $(( fy + (ty - fy) / 2 )); \
    input motionevent MOVE $(( fx + 3 * (tx - fx) / 4 )) $(( fy + 3 * (ty - fy) / 4 )); \
    input motionevent MOVE $tx $ty; sleep 0.3; input motionevent UP $tx $ty"
  if wait_total "$((before + 1))" 8; then
    pass "card:pool:$row held and dragged from $fx,$fy onto the deck at $tx,$ty: the deck holds $(total), was $before"
  else
    fail "the drag from $fx,$fy to $tx,$ty left the deck at $(total), was $before: $(after "$m" NeueTouch | cut -c1-200 | tr '\n' ' ')"
  fi
  expect "$m" NeueTouch "finger 0 Up .*deck $before -> $((before + 1)); carrying false" 5 "let go where it is drawn"
fi
sleep 2
shot 4-dragged

# 5. Typing in the search: a tap on the field asks for the soft keyboard, and what is typed narrows the pool.
read -r x y <<< "$(centre field:search)"
shown_before=$(pool)
m=$(mark)
adb shell input tap "$x" "$y"
expect "$m" NeueIme 'keyboard asked for' 10 "a tap on the search at $x,$y gives it the keys"
shown=""
for _ in $(seq 1 20); do
  adb shell dumpsys input_method > "$out/input-method.txt" 2>&1
  shown=$(grep -E -o 'mInputShown=true|mWindowVisible=true' "$out/input-method.txt" | sort -u | tr '\n' ' ')
  [ -n "$shown" ] && break
  sleep 1
done
if [ -n "$shown" ]; then pass "the soft keyboard is shown ($shown)"; else fail "the soft keyboard is not shown"; fi
m=$(mark)
adb shell input text lantern
expect "$m" NeueFrame 'query "lantern" \(typing\)' 15 "typed into the search"
sleep 1
narrowed=$(pool)
if [ -n "$narrowed" ] && [ "$narrowed" -lt "${shown_before:-0}" ] && [ "$narrowed" -gt 0 ]; then
  pass "the pool narrowed from $shown_before to $narrowed"
else
  fail "the pool did not narrow: $shown_before before, ${narrowed:-none} after"
fi
states=$(after "$m" NeueIme | grep -c 'said after')
keys=$(after "$m" NeueKey | grep -c '')
note "- typing arrived as $states input method states and $keys key events"
shot 5-searched

# 6. Home: the deck saved as the activity leaves the screen, the surface let go; back again on the kept contexts with
# the deck and the search as they were.
deck_now=$(total)
m=$(mark)
adb shell input keyevent KEYCODE_HOME
expect "$m" NeueLife 'stopped' 15 "stopped at Home"
expect "$m" NeueLife 'out of sight: all is kept' 15 "Android was kept waiting for it (B1435)"
expect "$m" NeueSurface 'surface 1 let go' 15 "the surface let go"
if after "$m" NeueSave | grep -q 'deck saved'; then pass "the deck saved: $(after 0 NeueSave | grep 'deck saved' | tail -1 | cut -c1-200)"; else note "- no save at Home (auto save had saved it: $(after 0 NeueSave | grep 'deck saved' | tail -1 | cut -c1-160))"; fi
sleep 3
shot 6-home
m=$(mark)
adb shell am start -W -n "$activity" > "$out/return.txt" 2>&1
expect "$m" NeueSurface 'surface 2 made: .*kept from before' 15 "a second surface on the kept contexts"
expect "$m" NeueFrame "surface 2 frame 1 drawn: .*query \"lantern\"" 15 "the first frame after the return, the search kept"
if [ "$(total)" = "$deck_now" ]; then pass "the deck kept: $deck_now cards"; else fail "the deck changed across Home: $deck_now, now $(total)"; fi
if after "$m" NeueStart | grep -q 'android_main'; then fail "android_main ran again: the activity was made anew"; else pass "the same android_main carried on"; fi
sleep 2
shot 7-back-from-home

# 7. Back: a card held opens large; Back closes it and the app stays; Back again leaves the
# app for home, with the process and the activity kept.
read -r x y <<< "$(centre card:main:2)"
m=$(mark)
adb shell input swipe "$x" "$y" "$x" "$y" 900
expect "$m" NeueFrame 'viewing [0-9]+' 10 "a card held at $x,$y opens large"
sleep 1
m=$(mark)
adb shell input keyevent KEYCODE_BACK
expect "$m" NeueBack 'put away what was on top' 10 "Back closed the card"
expect "$m" NeueFrame 'viewing nothing' 10 "the card no longer open"
sleep 2
if after "$m" NeueLife | grep -q 'stopped'; then fail "the first Back left the app"; else pass "the app stayed for the first Back"; fi
shot 8-back-closed
m=$(mark)
adb shell input keyevent KEYCODE_BACK
expect "$m" NeueLife 'stopped' 10 "Back with nothing to close: the app left the screen"
sleep 2
if alive; then pass "the process kept"; else fail "the process is gone after Back"; fi
if after "$m" NeueLife | grep -q 'destroyed'; then fail "Back ended the activity: Undo, the place and Ai's answer went with it"; else pass "the activity kept behind"; fi
shot 9-back-home

# 8. Opened afresh: the app's process ended and started again opens on the deck it saved, from its own store.
final=$(total)
adb shell am force-stop "$pkg"
sleep 1
# A new process numbers its lines from 1 again: the log so far is kept and cleared, and the step reads from the start.
fresh before-relaunch
m=0
adb shell am start -W -n "$activity" > "$out/relaunch.txt" 2>&1
expect "$m" NeueStart "builder: pool 60 cards; deck \"deck\" .*saved as made-up-scene" 30 "opened afresh on the deck it saved"
sum=$(after "$m" NeueStart | sed -n 's/.*main \([0-9]*\) extra \([0-9]*\) side \([0-9]*\);.*/\1 \2 \3/p' | head -1 | awk '{ print $1 + $2 + $3 }')
if [ "$sum" = "$final" ]; then pass "the saved deck holds $sum cards, as left"; else fail "the saved deck holds ${sum:-none}, but $final were left"; fi
expect "$m" NeueFrame 'surface 1 frame 1 drawn: .*paper read back right' 30 "drawn again"
expect "$m" NeueFrame 'surface 1 frame [0-9]+ drawn: .*picture read back right' 30 "the first card's picture drawn again, from the folder it was kept in"
sleep 2
shot 10-reopened

# 8b. A field low on a page, over the soft keyboard (B319): Prep opened from a phone's tabs or a tablet's
# index, an event begun, and the field for the check-in pressed where it stands low. As the keyboard comes up, by itself and a
# moment later, the page ends where it begins and the field is brought into sight. Enter ends the field and the keyboard goes;
# in the notes Enter is another line, and the keyboard stays. Back puts it away.
if layout | tr ' ' '\n' | grep -q '^shell:go:prep='; then
  tap_name shell:go:prep
  sleep 2
  tap_name prep:new
  sleep 2
  x=$(centre prep:in:name | cut -d' ' -f1)
  for _ in $(seq 1 12); do
    if [ "$(tall prep:in:check-in)" -ge 60 ]; then break; fi
    adb shell input swipe "$x" "$(page_at 3 4)" "$x" "$(page_at 1 2)" 600
    sleep 1
  done
  if [ "$(tall prep:in:check-in)" -ge 60 ]; then pass "a finger drew the page up to the check-in"; else fail "twelve swipes did not bring the check-in on the page: what follows of this step says nothing of its field"; fi
  m=$(mark)
  tap_name prep:in:check-in
  expect "$m" NeueIme 'keyboard asked for: Page' 10 "a page's own field takes the keys"
  over=0
  for _ in $(seq 1 15); do
    over=$(layout | sed -n 's/.*; keyboard \([0-9]*\); .*/\1/p')
    [ "${over:-0}" -gt 0 ] && break
    sleep 1
  done
  sleep 1
  foot=$(layout | tr ' ' '\n' | grep '^prep:in:check-in=' | head -1 | sed 's/^[^=]*=//' | cut -d, -f4)
  edge=$(($(page_at 1 1) - ${over:-0}))
  if [ "${over:-0}" -gt 0 ] && [ -n "$foot" ] && [ "$(tall prep:in:check-in)" -ge 60 ] && [ "$foot" -le "$edge" ]; then
    pass "the field ends at $foot, over the keyboard's edge at $edge"
  else
    fail "the field ends at ${foot:-nowhere}, the keyboard (${over:-0} px) begins at $edge"
  fi
  shot 10b-field-over-keyboard
  adb shell input text nine
  sleep 1
  # All of it chosen and copied, and put in again after it (B309): the words themselves are never in the log.
  m=$(mark)
  adb shell input keycombination KEYCODE_CTRL_LEFT KEYCODE_A
  adb shell input keycombination KEYCODE_CTRL_LEFT KEYCODE_C
  expect "$m" NeueAsk 'copied' 10 "a field's words went to the clipboard"
  adb shell input keyevent KEYCODE_MOVE_END
  adb shell input keycombination KEYCODE_CTRL_LEFT KEYCODE_V
  expect "$m" NeueAsk "the clipboard's words: 4 characters" 10 "and came back from it"
  sleep 1
  # The soft keyboard's own Enter, which is no key: at the right of a tablet's second row of letters and of a phone's last row,
  # looked for down that side. A letter or a backspace met on the way only changes the word.
  m=$(mark)
  wide=$(layout | sed -n 's/.* ends: form .* page \([0-9]*\)x.*/\1/p')
  for part in 47 60 68 75 81 86; do
    adb shell input tap $((wide * 94 / 100)) $((edge + over * part / 100))
    wait_for "$m" NeueIme "the page's field is done" 2 && break
  done
  expect "$m" NeueIme "the keyboard's own key: .*; the page's field is done" 3 "the soft keyboard's Enter reached the page"
  expect "$m" NeueIme 'keyboard put away: the field let go' 10 "and ended the field"
  sleep 2
  shot 10c-field-ended
  for _ in 1 2 3 4; do
    if [ "$(tall prep:in:notes)" -ge 60 ]; then break; fi
    adb shell input swipe "$x" "$(page_at 3 4)" "$x" "$(page_at 1 2)" 600
    sleep 1
  done
  if [ "$(tall prep:in:notes)" -lt 60 ]; then fail "the notes are not on the page"; fi
  m=$(mark)
  tap_name prep:in:notes
  expect "$m" NeueIme 'keyboard asked for: Page \{ lines: true \}' 10 "the notes take the keys, as many lines"
  sleep 2
  adb shell input text dice
  before=$(tall prep:in:notes)
  for _ in 1 2 3 4; do adb shell input keyevent KEYCODE_ENTER; done
  sleep 2
  if [ "$(tall prep:in:notes)" -gt "$before" ]; then pass "Enter in the notes began another line"; else fail "the notes stay $before tall after four Enters"; fi
  shot 10d-notes
  adb shell input keyevent KEYCODE_BACK
  sleep 2
  adb shell input keyevent KEYCODE_BACK
  sleep 2
  if [ -n "$(centre field:search)" ]; then pass "Back put the keyboard away, then led to the builder"; else fail "not on the builder after Back twice"; fi
else
  fail "no way to Prep on the page (layout: $(layout | tr ' ' '\n' | grep '^shell:' | tr '\n' ' '))"
fi

# 9. The network: one request to the pool's host through rustls and Android's own certificate verifier, said with its
# status; the pool, seeded and so up to date, asked of nobody. An emulator with no network fails here, never passes.
n=$(count NeueNet)
adb shell am start -W $carrying -n "$activity" --es neue.net check > /dev/null 2>&1
# Said as the builder's activity was made, at the relaunch above.
cexpect 0 NeueNet 'the platform verifier is ready' 20 "Android's certificate verifier made ready"
if cwait "$n" NeueNet 'HTTP [0-9]+ through the platform verifier' 90; then
  pass "a request to the pool's host: $(cafter "$n" NeueNet | grep -E 'HTTP [0-9]+' | head -1 | cut -c1-200)"
else
  fail "no answer from the pool's host through the platform verifier: the emulator's network, or the verifier ($(cafter "$n" NeueNet | tail -2 | cut -c1-200 | tr '\n' ' '))"
fi
if after 0 NeueNet | grep -q 'the card pool: up to date, 60 cards'; then pass "the seeded pool is up to date, and nothing was fetched for it"; else note "- the pool said: $(lines | grep -E '^[A-Z]/NeueNet *: .*card pool' | tail -1 | cut -c1-160)"; fi
shot 11-network

# 10. Import's menu, as Kotlin's on a phone or a tablet: a file, the camera, a picture. Its file entry and its picture
# entry each open the system's document picker, which the walk puts away with Back.
for entry in file picture; do
  open_import
  if [ -n "$(centre "menu:import:$entry")" ]; then pass "Import's menu is open: $(layout | tr ' ' '\n' | grep -E '^menu:' | sed 's/=.*//' | tr '\n' ' ')"; fi
  n=$(count NeueAsk)
  tap_name "menu:import:$entry"
  cexpect "$n" NeueAsk "(document|picture): asked" 10 "Import's $entry entry asks the platform"
  if wait_top 'documentsui' 15; then pass "the system's document picker is on top: $(top | cut -c1-160)"; else fail "no document picker on top: $(top | cut -c1-160)"; fi
  shot "12-picker-$entry"
  adb shell input keyevent KEYCODE_BACK
  cexpect "$n" NeueAsk "(document|picture): put away, nothing read" 15 "the picker put away: nothing read"
  sleep 2
done

# 11. A deck file opened: written into the app's own files and handed in by the path the picker's answer takes (the
# picker itself cannot be driven reliably from adb: its folders and its own layout are the system's).
printf '#created by the walk\n#main\n900000001\n900000001\n900000002\n#extra\n!side\n' > "$out/walk-deck.ydk"
into_files "$out/walk-deck.ydk" walk-deck.ydk
n=$(count NeueAsk)
adb shell am start -W $carrying -n "$activity" --es neue.document walk-deck.ydk > /dev/null 2>&1
cexpect "$n" NeueAsk 'document: deck.ydk read, .*Imported 3 cards\. deck "deck" main 3 extra 0 side 0' 20 "a deck file opened in the builder"
if wait_total 3 10; then pass "the builder holds the file's 3 cards"; else fail "the builder holds $(total) cards, not the file's 3"; fi
sleep 2
shot 13-document

# 12. One picture holding every part of a split deck's code, drawn by another encoder, decoded by ZXing's multi reader
# and opened as that deck.
if [ -n "$codes" ] && [ -f "$codes" ]; then
  read -r want_main want_extra want_side <<< "$codes_counts"
  into_files "$codes" walk-codes.png
  n=$(count NeueAsk)
  adb shell am start -W $carrying -n "$activity" --es neue.picture walk-codes.png > /dev/null 2>&1
  cexpect "$n" NeueAsk 'picture: [0-9]+ bytes, [2-9][0-9]* codes in it' 30 "the picture's codes read, more than one"
  cexpect "$n" NeueAsk "codes: a whole deck's code from the picture: Imported .* main $want_main extra $want_extra side $want_side" 30 "the split deck opened from one picture"
  sleep 2
  shot 14-picture
else
  fail "no picture of codes was given to the walk (walk.sh <apk> <out> <codes.png> <main> <extra> <side>)"
fi

# 13. The camera's scanner: the camera taken away, then asked for as the scanner opens; the walk grants it on the
# system's own dialog; frames are analysed; Back puts the scanner away with nothing read. Taking a permission away ends
# the app's process, so the app is opened again first, on a cleared log.
adb shell pm revoke "$pkg" android.permission.CAMERA > /dev/null 2>&1
asks_afresh
adb shell am force-stop "$pkg"
sleep 1
fresh before-camera
adb shell am start -W -n "$activity" > /dev/null 2>&1
expect 0 NeueFrame 'surface 1 frame 1 drawn: .*paper read back right' 30 "opened again after the camera was taken away"
takes_presses
sleep 2
open_import
n=$(count NeueScan)
na=$(count NeueAsk)
tap_name menu:import:camera
cexpect "$na" NeueAsk 'camera: asked' 10 "Import's camera entry asks for the scanner"
cexpect "$n" NeueScan 'the camera is asked for' 15 "the scanner asks for the camera"
if press_yes "$n" NeueScan 'the camera was granted' 15-camera-asked; then
  cexpect "$n" NeueScan 'the camera was granted' 15 "the walk granted the camera on the system's dialog"
else
  fail "the system's camera dialog was not found to answer (uiautomator)"
fi
cexpect "$n" NeueScan 'frame [0-9]+ analysed' 40 "the camera's frames analysed"
sleep 3
shot 16-scanning
adb shell input keyevent KEYCODE_BACK
cexpect "$n" NeueScan 'Back: the scanner closes with nothing read' 15 "Back closes the scanner"
cexpect "$na" NeueAsk 'camera: put away, nothing read' 15 "the builder heard nothing was read"
note "- frames analysed: $(cafter "$n" NeueScan | grep -E -o 'frame [0-9]+ analysed' | tail -1)"
sleep 2

# 14. Export's seam and sharing's: the deck written to a document (handed to a file of the app's, as the picker's
# answer would be), its words a deck file; the deck's code and its file each to the system's share sheet.
n=$(count NeueAsk)
nl=$(count NeueLayout)
adb shell am start -W $carrying -n "$activity" --es neue.export walk-export.ydkx > /dev/null 2>&1
cexpect "$n" NeueAsk 'export: done: walk-export.ydkx' 20 "the deck exported to a document"
# And said to the person on the page, which is what B513 is for: "Exported deck.ydkx", 18 letters.
# The note goes by itself, so it is looked for in every page laid out since.
if cwait "$nl" NeueLayout ' note:exported:18=' 15; then pass "the page says that the deck was exported"; else fail "the page does not say that the deck was exported ($(cafter "$nl" NeueLayout | grep -o 'note:[^ ]*' | tail -1))"; fi
shot 16b-exported
adb shell run-as "$pkg" cat files/walk-export.ydkx > "$out/walk-export.ydkx" 2>/dev/null
if grep -q '^#main' "$out/walk-export.ydkx" && [ "$(grep -c '^9' "$out/walk-export.ydkx")" -gt 0 ]; then
  pass "the export is a deck file: $(grep -c '^9' "$out/walk-export.ydkx") cards, $(grep -c 'ydkx-extended' "$out/walk-export.ydkx") payload"
else
  fail "the export is not a deck file ($out/walk-export.ydkx)"
fi
for how in text file; do
  n=$(count NeueAsk)
  adb shell am start -W $carrying -n "$activity" --es neue.share "$how" > /dev/null 2>&1
  cexpect "$n" NeueAsk "share $how: done" 15 "the deck's $how handed to the share sheet"
  if wait_top 'intentresolver|ChooserActivity|ResolverActivity' 15; then pass "the share sheet is on top: $(top | cut -c1-160)"; else fail "no share sheet on top: $(top | cut -c1-160)"; fi
  shot "17-share-$how"
  adb shell input keyevent KEYCODE_BACK
  sleep 2
done

# The Duel Companion's steps. What it shows is on every frame's line: `companion match clock 49:57 running you 8000 …`.
companion_action=rs.neue.preview.OPEN_COMPANION
# The shortcut's own intent, as the launcher sends it: its action to the front door, with NEW_TASK, which `am start` adds.
shortcut() { adb shell am start -W -n "$activity" -a "$companion_action" > "$out/shortcut.txt" 2>&1; }
said() { frame | sed -n 's/.*; \(companion .*\)/\1/p'; }
# The round clock in seconds, from the last frame (`−0:05` is five past the end).
clock() {
  said | sed -n 's/^companion [a-z]* clock \([^0-9]*\)\([0-9]*\):\([0-9]*\) .*/\1 \2 \3/p' | awk '{
    if (NF == 3) printf "%d", -($2 * 60 + $3); else printf "%d", $1 * 60 + $2 }'
}
frames() { count NeueFrame; }
# Presses the companion's <name> and expects <pattern> in what it then says of itself.
press() {
  local n
  n=$(count NeueCompanion)
  tap_name "$1" || return 1
  cexpect "$n" NeueCompanion "pressed $1: .*$2" 10 "$3"
  sleep 1
}
# Back once, saying <pattern>.
back_says() {
  local n
  n=$(count NeueBack)
  adb shell input keyevent KEYCODE_BACK
  cexpect "$n" NeueBack "$1" 10 "$2"
  sleep 1
}

# 15. The companion opened: from More on a phone, whose bar has it, then by its shortcut into the running app; the round
# clock started and run on across Home; a total changed and undone; the match kept by a new process, opened from nothing.
if [ -n "$(centre action:more)" ] && [ "$form" != tablet ]; then
  n=$(count NeueFrame)
  more companion
  cexpect "$n" NeueFrame 'companion match clock 50:00 paused you 8000 opponent 8000 game 1 changes 0; dialog none' 15 "the companion opened from More on a match just begun"
  sleep 1
  back_says 'closed the companion' "Back closes the companion"
fi
n=$(count NeueCompanion)
shortcut
cexpect "$n" NeueCompanion 'opened by its shortcut: companion match clock 50:00 paused' 20 "the shortcut opens the companion in the running app"
if wait_top 'NeueActivity' 10; then pass "in the activity already open"; else fail "not in the builder's activity: $(top | cut -c1-160)"; fi
sleep 2
shot 21-companion
press c:start 'clock 50:00 running' "the round clock started"
sleep 1
n=$(frames)
sleep 6
drew=$(( $(frames) - n ))
if [ "$drew" -ge 4 ] && [ "$drew" -le 9 ]; then pass "the clock drew $drew frames in some six seconds: one a second"; else fail "the clock drew $drew frames in some six seconds, not one a second"; fi
before=$(clock)
began=$SECONDS
adb shell input keyevent KEYCODE_HOME
sleep 8
n=$(count NeueFrame)
adb shell am start -W -n "$activity" > /dev/null 2>&1
cexpect "$n" NeueFrame 'surface [0-9]+ frame 1 drawn: .*; companion match clock [0-9:]+ running' 15 "back from Home, the companion as it was"
ran=$(( ${before:-0} - $(clock) ))
if [ "$ran" -ge 7 ] && [ "$ran" -le $(( SECONDS - began + 2 )) ]; then pass "the clock ran on away from the screen: $ran seconds"; else fail "the clock moved $ran seconds across Home, of $(( SECONDS - began ))"; fi
press c:me:-1000 'you 7000 opponent 8000 .*changes 1;' "a total changed"
press c:undo 'you 8000 opponent 8000 .*changes 0;' "and undone"
press c:other:half 'you 8000 opponent 4000 .*changes 1;' "the other's halved"
sleep 1
before=$(clock)
adb shell am force-stop "$pkg"
sleep 1
fresh before-companion
shortcut
cexpect 0 NeueCompanion 'the match kept: you 8000 opponent 4000 game 1, 1 changes, the clock running' 30 "the match kept by a new process"
cexpect 0 NeueCompanion 'opened by its shortcut: companion match .* running you 8000 opponent 4000' 30 "the shortcut opens the companion from nothing"
cexpect 0 NeueFrame 'frame 1 drawn: .*; companion match .*running' 15 "its board is the first frame"
if [ "$(clock)" -lt "${before:-0}" ]; then pass "the clock ran on with no process: $before, now $(clock) seconds left"; else fail "the clock did not run on: $before, now $(clock)"; fi
# The task's own intent is the shortcut's now: a second press must reach the app all the same.
back_says 'closed the companion' "Back closes it onto the builder"
n=$(count NeueCompanion)
shortcut
cexpect "$n" NeueCompanion 'opened by its shortcut' 15 "the same shortcut pressed again opens it again"
sleep 2

# 16. Cards: a card found by its name, its face, which leans as the phone is turned, its words, and Back a step at a time.
press c:cards 'companion cards ' "the companion's cards"
sleep 2
shot 22-companion-cards
n=$(count NeueIme)
tap_name c:field:search
cexpect "$n" NeueIme 'keyboard asked for: Companion\(Search\)' 10 "the card search has the keys"
sleep 2
n=$(count NeueFrame)
adb shell input text lantern
cexpect "$n" NeueFrame '; [1-9][0-9]* cards for "lantern"' 15 "a card found by its name"
shot 23-companion-found
# The keyboard's own Back puts it away; the field lets go and what it says stays.
adb shell input keyevent KEYCODE_BACK
sleep 2
found=$(layout | tr ' ' '\n' | sed -n 's/^\(c:card:[0-9]*\)=.*/\1/p' | head -1)
nt=$(count NeueTilt)
press "${found:-c:card:none}" "reading ${found#c:card:} face" "its face alone"
cexpect "$nt" NeueTilt 'listening to android\.sensor\.' 10 "the phone's sensors listened to while the face is on show"
sleep 3
shot 24-companion-face
level=$(said | sed -n 's/.*leaning \(.*\)$/\1/p')
adb emu sensor status > "$out/sensors.txt" 2>&1
n=$(count NeueFrame)
adb emu sensor set gyroscope 0.6:0.6:0 > /dev/null 2>&1
sleep 1
adb emu sensor set gyroscope 0:0:0 > /dev/null 2>&1
adb emu sensor set acceleration 3:7:6 > /dev/null 2>&1
sleep 2
leaned=$(cafter "$n" NeueFrame | sed -n 's/.*leaning \([-0-9.]*,[-0-9.]*\).*/\1/p' | sort -u | grep -v -x -- "${level:-none}" | wc -l)
if [ "$leaned" -ge 2 ]; then pass "the face leaned $leaned ways as the sensors moved: $(cafter "$n" NeueFrame | sed -n 's/.*leaning \([-0-9.]*,[-0-9.]*\).*/\1/p' | sort -u | head -4 | tr '\n' ' ')"; else fail "the face did not lean as the sensors moved (level at ${level:-nothing}; $(tr '\n' ' ' < "$out/sensors.txt" | cut -c1-200))"; fi
shot 25-companion-leaning
# Held still, it settles, and a steady hand draws nothing. The emulator hands a movement on 5 to 12 seconds after it is
# asked, so the stillness is counted from the last frame that leaned further than the one before it: by 14 seconds on, the
# filter's 2.5 have brought 8 degrees back to 0.03, less than a frame is drawn for.
last_push() {
  cafter "$at_rest" NeueFrame | sed -n 's/.* +\([0-9]*\)ms .*leaning \([-0-9.]*\),\([-0-9.]*\).*/\1 \2 \3/p' | awk '
    function size(v) { return v < 0 ? -v : v }
    { if (NR > 1 && (size($2) > size(x) + 0.2 || size($3) > size(y) + 0.2)) at = $1; x = $2; y = $3 } END { print at + 0 }'
}
# Four seconds the emulator moved the phone in are not four seconds held still: they are counted again, twice at the most,
# and the last count stands whatever it is.
at_rest=$n
for count in 1 2 3; do
  pushed=$(last_push)
  still=$SECONDS
  end=$((SECONDS + 60))
  while [ $((SECONDS - still)) -lt 14 ] && [ "$SECONDS" -lt "$end" ]; do
    sleep 1
    if [ "$(last_push)" != "$pushed" ]; then pushed=$(last_push); still=$SECONDS; fi
  done
  n=$(frames)
  sleep 4
  drew=$(( $(frames) - n ))
  moved=$(last_push)
  [ "$moved" = "$pushed" ] && break
  note "- the emulator moved the phone again while it was held still, at ${pushed} ms and then ${moved} ms (count $count of 3)"
done
if [ "$drew" -le 1 ]; then pass "held still, the face draws nothing: $drew frames in four seconds"; else fail "held still, the face still drew $drew frames in four seconds"; fi
adb emu sensor set acceleration 0:9.81:0 > /dev/null 2>&1
nt=$(count NeueTilt)
press c:words 'reading [0-9]+ words' "its words"
cexpect "$nt" NeueTilt 'the sensors let go of' 10 "the sensors let go of under its words"
sleep 1
shot 26-companion-words
back_says 'closed the card shown alone' "Back closes the card"
back_says 'back to the match' "Back goes to the match"

# 17. Standby: the totals alone, dark and still. The clock runs on underneath, and nothing is drawn for ten seconds.
ns=$(count NeueScreen)
press c:standby 'companion standby ' "Standby"
sleep 2
shot 27-companion-standby
n=$(frames)
sleep 10
drew=$(( $(frames) - n ))
if [ "$drew" -eq 0 ]; then pass "Standby drew nothing for ten seconds"; else fail "Standby drew $drew frames in ten seconds"; fi
if lines | grep -E '^[A-Z]/NeueScreen *: ' | grep -q 'the screen stays on'; then fail "the companion kept the screen on"; else pass "the screen is left to sleep by itself"; fi
cexpect "$ns" NeueScreen "the bars' ink is light" 5 "the bars' ink light over the dark"
press c:wake 'companion match ' "a tap brings the board back"

# 18. The shortcut asked of the launcher, whose own dialog asks the person. A launcher that pins none is not offered it.
press c:more 'dialog Options' "the companion's More"
shot 28-companion-more
if [ -n "$(centre c:pin)" ]; then
  n=$(count NeueAsk)
  tap_name c:pin
  cexpect "$n" NeueAsk 'shortcut: the launcher was asked' 15 "the launcher asked to pin the shortcut"
  if wait_top 'AddItemActivity|[Ll]auncher' 15; then pass "the launcher's own dialog is on top: $(top | cut -c1-160)"; else fail "no launcher's dialog on top: $(top | cut -c1-160)"; fi
  sleep 1
  shot 29-companion-pin
  adb shell input keyevent KEYCODE_BACK
  sleep 2
  wait_top 'NeueActivity' 10 || fail "the launcher's dialog did not give the companion back: $(top | cut -c1-160)"
else
  note "- not checked: this emulator's launcher pins no shortcut, and the companion does not offer it"
fi
back_says "closed the companion's dialog" "Back closes the dialog"
back_says 'closed the companion' "Back closes the companion"

# 19. The screen turned and turned back. A phone stands upright until More's Rotate says otherwise: Landscape lays it down
# by itself, Auto follows the system, Portrait stands it up. A tablet lies down whichever way it is held.
adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 0
rotate() {
  local n
  n=$(count NeueScreen)
  more rotate
  cexpect "$n" NeueScreen "asked for: $1 " 10 "More's Rotate asks for $1"
}
turned() {
  if wait_form "$1" 15; then pass "$2: laid out as $1"; else fail "$2: laid out as $(form_now), not $1"; fi
  turned_whole
}
# Android lays its picture of the old screen over the page as it turns, and drops a tap that meets it ("Dropping untrusted touch
# event"); the page is laid out anew before that is gone.
turned_whole() {
  local layers end=$((SECONDS + 15))
  while [ "$SECONDS" -lt "$end" ]; do
    layers=$(adb shell dumpsys SurfaceFlinger --list 2>/dev/null)
    if [ -n "$layers" ] && ! grep -q RotationLayer <<< "$layers"; then
      # What takes the taps hears of it a moment later.
      sleep 0.5
      return
    fi
    sleep 0.3
  done
  note "- after 15 s Android's picture of the turned screen is still there"
}
deck_now=$(total)
if [ "$form" = tablet ]; then
  cexpect 0 NeueScreen 'the screen may turn: landscape' 5 "a tablet lies down by itself"
  adb shell settings put system user_rotation 1
  sleep 4
  note "- held upright, the tablet's page is: $(layout | sed -n 's/.* ends: \(form .*\); addable.*/\1/p')"
  shot 30-turned
  adb shell settings put system user_rotation 0
  turned tablet "the tablet turned back"
else
  cexpect 0 NeueScreen 'the screen may turn: portrait' 5 "a phone stands upright by itself"
  adb shell settings put system user_rotation 1
  sleep 4
  turned "phone upright" "turned by the system, a phone kept upright stays so"
  adb shell settings put system user_rotation 0
  rotate landscape
  turned "phone lying down" "Landscape lays it down"
  sleep 2
  shot 30-turned
  # Under the camera's cutout too, as Kotlin's edge to edge lies: a window beside it is narrower than the screen.
  across=$(frame | sed -n 's/.* drawn: \([0-9]*x[0-9]*\) .*/\1/p')
  if [ "$across" = "${size#*x}x${size%x*}" ]; then pass "lying down, the window covers the whole screen: $across"; else fail "lying down, the window is $across on a screen of $size"; fi
  rotate auto
  turned "phone upright" "Auto follows the system back upright"
  adb shell settings put system user_rotation 1
  turned "phone lying down" "Auto follows the system over"
  adb shell settings put system user_rotation 0
  turned "phone upright" "and back"
  rotate portrait
fi
sleep 2
shot 31-turned-back
if [ "$(total)" = "$deck_now" ]; then pass "the deck kept through the turns: $deck_now cards"; else fail "the deck changed through the turns: $deck_now, now $(total)"; fi

# 20. A deck file opened from another app with Android's own ACTION_VIEW: into the running app, then from nothing, and not
# a second time when Android makes the activity again. The file is the app's own provider's, so no app has to lend it; one
# lent by the shell from the system's own storage comes after, where the shell may lend it.
view() {
  adb shell am start -W -a android.intent.action.VIEW -c android.intent.category.DEFAULT -t text/plain -p "$pkg" \
    -d "content://$pkg.fileprovider/shared/$1" > "$out/view.txt" 2>&1
}
printf '#main\n900000001\n900000001\n900000002\n900000003\n#extra\n!side\n' > "$out/walk-view.ydk"
adb push "$out/walk-view.ydk" /data/local/tmp/walk-view.ydk > /dev/null 2>&1
adb shell "run-as $pkg mkdir -p cache/shared; run-as $pkg cp /data/local/tmp/walk-view.ydk cache/shared/walk-view.ydk"
n=$(count NeueAsk)
view walk-view.ydk
cexpect "$n" NeueAsk 'handed over: walk-view.ydk read, .*Imported 4 cards.* main 4 extra 0 side 0' 20 "a deck file opened with this app while it runs"
sleep 2
shot 32-handed-over
adb shell am force-stop "$pkg"
sleep 1
fresh before-view
view walk-view.ydk
cexpect 0 NeueAsk 'handed over: walk-view.ydk read, .*Imported 4 cards.* main 4 extra 0 side 0' 30 "a deck file opens this app from nothing"
sleep 2
adb shell input keyevent KEYCODE_HOME
sleep 3
adb shell am kill "$pkg"
sleep 2
if alive; then
  fail "the process outlived am kill in the background, so its activity cannot be made again"
else
  fresh before-made-again
  adb shell am start -W -n "$activity" > /dev/null 2>&1
  cexpect 0 NeueFrame 'frame 1 drawn: ' 30 "Android made the activity again in a new process"
  sleep 5
  if cafter 0 NeueAsk | grep -q 'handed over'; then fail "the file was opened a second time: $(cafter 0 NeueAsk | grep 'handed over' | head -1 | cut -c1-200)"; else pass "the file was not opened a second time"; fi
fi
adb push "$out/walk-view.ydk" /sdcard/Download/walk-lent.ydk > /dev/null 2>&1
n=$(count NeueAsk)
adb shell am start -W -a android.intent.action.VIEW -t application/octet-stream --grant-read-uri-permission -p "$pkg" \
  -d "content://com.android.externalstorage.documents/document/primary%3ADownload%2Fwalk-lent.ydk" > "$out/lent.txt" 2>&1
if grep -q -E 'SecurityException|Error' "$out/lent.txt"; then
  note "- not checked: this Android lets no shell lend a document ($(grep -E 'SecurityException|Error' "$out/lent.txt" | head -1 | cut -c1-160))"
else
  cexpect "$n" NeueAsk 'handed over: walk-lent.ydk read, .*Imported 4 cards' 20 "a file lent by another app read through the front door"
fi
sleep 2

# 20b. A take (R7.7d), as `the_walk_on_android_finds_its_way_to_a_take` (neue-pages) goes it: a blank presentation with its camera
# on, Record, the camera and then the microphone allowed on Android's own dialogs, some seconds and a chapter, Stop, the show
# ended, and its take made into a video and shared. Taking a permission away ends the process, so the app is opened again.
# A press on what says <words> on Present's page or its dialogs, drawn up to where a dialog is longer than the screen.
draw_to() {
  local x
  for _ in 1 2 3 4 5 6 7 8; do
    if [ "$(tall "$1")" -ge 40 ]; then return 0; fi
    x=$(layout | sed -n 's/.* ends: form .* page \([0-9]*\)x.*/\1/p' | awk '{ printf "%d", $1 / 2 }')
    adb shell input swipe "$x" "$(page_at 2 3)" "$x" "$(page_at 2 5)" 600
    sleep 1
  done
  return 1
}
# Waits up to <seconds> for the box <name> to be on the page.
wait_named() {
  local end=$((SECONDS + $2))
  while [ "$SECONDS" -lt "$end" ]; do
    [ "$(tall "$1")" -ge 20 ] && return 0
    sleep 1
  done
  return 1
}
# Android's own dialog, the <first|second> of the two, answered with yes.
allow() {
  local n=$1 which=$2 heard='android\.permission\.[A-Z_]+ was allowed'
  if ! press_yes "$n" NeueTakes "$heard" "33-asks-$which"; then fail "Android's $which dialog was not found to answer (on top: $(top | cut -c1-160))"; return 1; fi
  cexpect "$n" NeueTakes "$heard" 15 "the walk's yes on Android's $which dialog"
}
# The take's folder, as the app's own files have it (the star is the app's own user's to read), and how many bytes <file> in it holds.
take_folder() { adb shell "run-as $pkg sh -c 'ls -d files/neue-rs-preview/present/*/takes/*'" 2>/dev/null | tr -d '\r' | tail -1; }
taken() { adb shell run-as "$pkg" stat -c %s "$(take_folder)/$1" 2>/dev/null | tr -d '\r' | grep -E '^[0-9]+$' || echo 0; }

adb shell pm revoke "$pkg" android.permission.CAMERA > /dev/null 2>&1
adb shell pm revoke "$pkg" android.permission.RECORD_AUDIO > /dev/null 2>&1
asks_afresh
adb shell am force-stop "$pkg"
sleep 1
fresh before-take
adb shell am start -W -n "$activity" > /dev/null 2>&1
expect 0 NeueFrame 'surface 1 frame 1 drawn: .*paper read back right' 30 "opened again after the camera and the microphone were taken away"
takes_presses
sleep 2
adb shell input keycombination KEYCODE_CTRL_LEFT KEYCODE_6
if wait_named present:new 20; then pass "Present opened by its key, laid out as $(form_now)"; else fail "Present did not open (layout: $(layout | cut -c1-200 | tr '\n' ' '))"; fi
# Its slides are 16:9, so a phone lies down on it whatever was chosen.
if [ "$form" != tablet ]; then turned "phone lying down" "a phone lies down on Present"; fi
sleep 2
shot 33-present
tap_name present:new
sleep 2
draw_to presentnew:camera || fail "the new presentation's camera is not to be reached"
tap_name presentnew:camera
sleep 1
shot 33-new-presentation
tap_name presentnew:blank
wait_named present:bar:back 15 || fail "the editor did not open"
sleep 2
shot 33-editor
n=$(count NeueTakes)
adb shell input keycombination KEYCODE_CTRL_LEFT KEYCODE_SHIFT_LEFT KEYCODE_R
sleep 2
# The two are asked for one after the other, whichever thread was first.
allow "$n" first
sleep 2
allow "$(count NeueTakes)" second
cexpect "$n" NeueTakes 'camera [0-9]+ is open' 30 "the take's camera open"
cexpect "$n" NeueTakes 'microphone [0-9]+ is open' 30 "the take's microphone open"
# The count-in waits for both, then counts three.
if wait_named present:take:stop 30; then pass "the take records: $(layout | tr ' ' '\n' | grep -E '^say:(Rec|Paus|Mark|Stop)' | sed 's/=.*//' | tr '\n' ' ')"; else fail "no take records"; fi
sleep 8
shot 34-recording
tap_name present:take:mark
sleep 3
tap_name present:take:stop
cexpect "$n" NeueTakes '[0-9]+ was let go of' 15 "the camera and the microphone let go of"
sleep 3
back_says 'put away what was on top' "Back ends the show"
if wait_named say:Render 20; then pass "the show's end shows its take, to be rendered"; else fail "the take is not shown (layout: $(layout | tr ' ' '\n' | grep '^say:' | sed 's/=.*//' | tr '\n' ' '))"; fi
shot 35-takes
adb shell run-as "$pkg" cat "$(take_folder)/take.json" > "$out/take.json" 2>/dev/null
note "- the take: camera.frames $(taken camera.frames) bytes, audio.wav $(taken audio.wav) bytes; $(tr -d '\n ' < "$out/take.json" | cut -c1-300)"
if [ "$(taken camera.frames)" -gt 20000 ]; then pass "the camera's pictures are in the take"; else fail "the take has no pictures of the camera"; fi
if [ "$(taken audio.wav)" -gt 200000 ]; then pass "the microphone's sound is in the take"; else fail "the take has no sound, or too little of eleven seconds"; fi
# A take is finished unless its file says that it is not.
if ! grep -q '"finished": *false' "$out/take.json" && grep -q '"MARK"' "$out/take.json"; then pass "the take is finished, its chapter in it"; else fail "the take is not finished, or has no chapter"; fi

n=$(count NeueTakes)
tap_name say:Render
cexpect "$n" NeueTakes 'video [0-9]+ is written by ' 60 "the phone's encoder writes the video"
sleep 2
shot 36-rendering
# Every frame is drawn and encoded by the emulator's processor.
cexpect "$n" NeueTakes 'video [0-9]+ ended: [1-9][0-9]* pictures *$' 600 "the video is whole"
if wait_named say:Share 30; then pass "the take offers its video"; else fail "no Share on the take"; fi
shot 37-rendered
video=$(adb shell run-as "$pkg" ls "$(take_folder)" 2>/dev/null | tr -d '\r' | grep '\.mp4$' | head -1)
# Its name has a space in it, so the phone's own shell finds it; as letters, which no shell between changes.
adb shell "run-as $pkg sh -c 'base64 $(take_folder)/*.mp4'" 2>/dev/null | base64 -di > "$out/take.mp4" 2>/dev/null
if [ "$(stat -c %s "$out/take.mp4")" -gt 20000 ] && head -c 12 "$out/take.mp4" | grep -q ftyp; then
  pass "the video is an MP4 of $(stat -c %s "$out/take.mp4") bytes"
else
  fail "the video is no MP4: '$video', $(stat -c %s "$out/take.mp4") bytes"
fi
if command -v ffprobe > /dev/null; then
  ffprobe -v error -show_entries stream=codec_name,width,height,nb_frames,duration -of compact "$out/take.mp4" > "$out/take-probe.txt" 2>&1
  if grep -q 'codec_name=h264' "$out/take-probe.txt" && grep -q 'codec_name=aac' "$out/take-probe.txt"; then pass "it holds pictures and sound: $(tr '\n' ' ' < "$out/take-probe.txt")"; else fail "it does not hold both pictures and sound: $(tr '\n' ' ' < "$out/take-probe.txt")"; fi
else
  # Without it, the names of its two tracks' kinds as the file's own index has them.
  if grep -aq avc1 "$out/take.mp4" && grep -aq mp4a "$out/take.mp4"; then pass "it holds pictures and sound (H.264 and AAC)"; else fail "it does not hold both pictures and sound"; fi
fi
n=$(count NeueAsk)
tap_name say:Share
cexpect "$n" NeueAsk 'video: to the share sheet' 20 "the video handed to the share sheet"
if wait_top 'intentresolver|ChooserActivity|ResolverActivity' 15; then pass "the share sheet is on top: $(top | cut -c1-160)"; else fail "no share sheet on top: $(top | cut -c1-160)"; fi
sleep 3
shot 38-share-video
adb shell input keyevent KEYCODE_BACK
sleep 2
adb shell input keyevent KEYCODE_BACK
sleep 2

# 20c. Ai (R7.8h): a question typed in the panel and answered by a made-up model on this computer (the emulator's 10.0.2.2),
# slowly enough that the app is put behind another while it answers. The service holds it alive, the answer comes whole, a
# notification tells of it, and it stands on the screen when the app is back, where the notification is gone.
notices() { adb shell dumpsys notification --noredact 2>/dev/null | tr -d '\r' | grep -E "pkg=$pkg|android\.title=|android\.text="; }
port=8091
: > "$out/model.txt"
python3 "$(dirname "$0")/walk-model.py" "$port" 25 "$out/model.txt" &
model_pid=$!
adb shell am force-stop "$pkg"
sleep 1
fresh before-ai
adb shell am start -W $carrying -n "$activity" --ez neue.seed true --es neue.ai "http://10.0.2.2:$port/v1" > /dev/null 2>&1
expect 0 NeueFrame 'surface 1 frame 1 drawn: .*paper read back right' 30 "opened with Ai on a made-up model"
takes_presses
sleep 2
adb shell input keycombination KEYCODE_CTRL_LEFT KEYCODE_I
if wait_named ai:box 15; then pass "the panel opened by its key"; else fail "the panel did not open (layout: $(layout | tr ' ' '\n' | grep '^ai:' | sed 's/=.*//' | tr '\n' ' '))"; fi
sleep 1
tap_name ai:box
sleep 2
adb shell input text 'How%smany%slanterns'
sleep 1
shot 39-ai-asked
n=$(count NeueAi)
tap_name ai:send
cexpect "$n" NeueAi 'at work' 15 "Ai answers"
sleep 3
if grep -q 'asked with [1-9]' "$out/model.txt"; then pass "the model was asked, and offered the phone's tools: $(tail -1 "$out/model.txt")"; else fail "the model was not asked"; fi
adb shell input keyevent KEYCODE_HOME
sleep 5
adb shell dumpsys activity services "$pkg" > "$out/ai-service.txt" 2>&1
if grep -q 'DeskFollow' "$out/ai-service.txt" && grep -q 'isForeground=true' "$out/ai-service.txt"; then pass "the service holds it alive behind another app"; else fail "no service holds it alive (ai-service.txt)"; fi
if notices | grep -q 'Ai is working'; then pass "a notification says that Ai is working"; else fail "no notification says that Ai is working"; fi
if grep -q 'answered whole' "$out/model.txt"; then fail "the model had answered before the app was behind another: nothing is proved"; fi
cexpect "$n" NeueAi 'answered out of sight' 60 "the answer ended out of sight"
cexpect "$n" NeueAi 'at rest' 10 "and it is let go of"
if grep -q 'answered whole' "$out/model.txt"; then pass "the model was heard to its end"; else fail "the model was cut off: $(tail -1 "$out/model.txt")"; fi
sleep 2
notices > "$out/ai-notices.txt"
if grep -q 'Ai answered' "$out/ai-notices.txt" && grep -q 'Three lanterns, all made up' "$out/ai-notices.txt"; then pass "a notification says what Ai answered"; else fail "no notification of the answer (ai-notices.txt)"; fi
if adb shell dumpsys activity services "$pkg" | grep -q 'isForeground=true'; then fail "the service stays after the answer"; else pass "the service is gone"; fi
adb shell am start -W -n "$activity" > /dev/null 2>&1
sleep 3
shot 40-ai-answered
# The app says where the answer stands by how many letters it has, and none of its words: the made-up one has 28.
if wait_named ai:answer:28 15; then pass "the answer stands on the page: $(layout | tr ' ' '\n' | grep '^ai:answer:' | head -1)"; else fail "the answer is not on the page (layout: $(layout | tr ' ' '\n' | grep '^ai:' | tr '\n' ' '))"; fi
if notices | grep -q 'Ai answered'; then fail "its notification stays with the app in sight"; else pass "its notification is gone with the app in sight"; fi
. "$(dirname "$0")/walk-life.sh"
kill "$model_pid" 2> /dev/null

# The end: still running, no panic, nothing in the crash buffer, nothing written outside the app's own files.
if alive; then pass "still running"; else fail "the app is gone"; fi
lines > "$out/neue.txt"
adb logcat -d > "$out/logcat.txt" 2>&1
adb logcat -d -b crash > "$out/crash.txt" 2>&1
adb shell dumpsys meminfo "$pkg" > "$out/meminfo.txt" 2>&1
adb shell run-as "$pkg" ls -R files > "$out/files.txt" 2>&1
if cat "$out"/neue*.txt | grep -q 'NeuePanic'; then fail "panicked: $(grep NeuePanic "$out/neue.txt" | head -1)"; else pass "no panic"; fi
if [ -n "$(tr -d '[:space:]' < "$out/crash.txt")" ]; then fail "the crash buffer is not empty (crash.txt)"; else pass "the crash buffer is empty"; fi
if cat "$out"/logcat*.txt | grep -E -A3 'FATAL EXCEPTION|Fatal signal' | grep -q "$pkg"; then fail "a fatal error names the app (logcat*.txt)"; fi
if grep -q 'neue-rs-preview.json' "$out/files.txt" && grep -q 'neue-rs-store.db' "$out/files.txt"; then
  pass "the store is in the preview's own folder: $(tr '\n' ' ' < "$out/files.txt" | cut -c1-200)"
else
  fail "the preview's folder is not as written (files.txt)"
fi

# 21. Crashes, each kept and shown on the next launch by the theme-free screen: Share reaches the share sheet, Continue
# clears it and opens the builder, and the crash journal holds it. A Rust panic first; then a Java exception, which ends
# the process; then a native crash (abort), which Android reports on the next launch (ApplicationExitInfo, API 30 and up),
# with its own trace (API 31 and up). A panic's frames and a native crash's are named, and each fingerprint is made of them.
crashed() {
  local how=$1 shows=$2 kept=$3
  fresh "crash-$how-before"
  adb shell am start -W $carrying -n "$activity" --es neue.crash "$how" > /dev/null 2>&1
  local was now
  was=$(adb shell pidof "$pkg" 2>/dev/null | tr -d '\r')
  cexpect 0 NeueCrash "$kept" 30 "a $how crash kept"
  sleep 3
  # The process that crashed is gone: none runs, or another does. (`was` is empty where it ended before it was asked.)
  now=$(adb shell pidof "$pkg" 2>/dev/null | tr -d '\r')
  if [ -z "$now" ] || [ "$now" != "$was" ]; then
    pass "the $how crash ended the process (was ${was:-gone already}, now ${now:-none})"
  else
    fail "the process outlived the $how crash (still $now)"
  fi
  adb shell am start -W -n "$activity" > /dev/null 2>&1
  cexpect 0 NeueCrash "the crash screen shows: .*$shows" 20 "the next launch shows the $how crash, theme-free"
  shot "41-crash-$how"
  adb shell run-as "$pkg" cat files/neue-rs-preview/last-crash.txt > "$out/crash-$how.txt" 2>/dev/null
  local places share keep sx sy cx cy
  cwait 0 NeueCrash "the crash screen's places" 10
  places=$(cafter 0 NeueCrash | grep "the crash screen's places" | tail -1)
  share=$(echo "$places" | sed -n 's/.*share=\([0-9,]*\).*/\1/p')
  keep=$(echo "$places" | sed -n 's/.*continue=\([0-9,]*\).*/\1/p')
  read -r sx sy <<< "$(echo "$share" | awk -F, '{ printf "%d %d", ($1 + $3) / 2, ($2 + $4) / 2 }')"
  read -r cx cy <<< "$(echo "$keep" | awk -F, '{ printf "%d %d", ($1 + $3) / 2, ($2 + $4) / 2 }')"
  if [ -z "${sx:-}" ] || [ -z "${cx:-}" ]; then fail "the crash screen said no places ($places)"; return; fi
  adb shell input tap "$sx" "$sy"
  cexpect 0 NeueCrash 'the share sheet asked for, with the trace' 10 "Share on the crash screen"
  if wait_top 'intentresolver|ChooserActivity|ResolverActivity' 15; then pass "the share sheet is on top with the report"; else fail "no share sheet on top: $(top | cut -c1-160)"; fi
  adb shell input keyevent KEYCODE_BACK
  sleep 2
  adb shell input tap "$cx" "$cy"
  cexpect 0 NeueCrash 'dismissed: the crash cleared; the builder opens' 10 "Continue clears the crash"
  cexpect 0 NeueFrame 'frame 1 drawn: .*paper read back right' 30 "the builder drew again after the crash screen"
  cexpect 0 NeueCrash "the journal: [0-9]+ entries; the newest $4" 30 "the crash journal holds it"
  sleep 2
  shot "42-after-$how"
}
crashed rust 'panic: a made-up panic the walk asked for' 'a panic kept: last-crash.txt and the journal' 'caught [0-9a-f]+ \(panic @ com\.kaiharimoto\.rs\.neue_android\.shell\(shell\.rs\) > com\.kaiharimoto\.rs\.neue_android\.shell\.'
crashed java 'java.lang.IllegalStateException: A made-up exception the walk asked for' 'a Java exception kept in the journal' 'caught [0-9a-f]+ \(java\.lang\.IllegalStateException'
crashed native 'The app ended in native code' 'the walk provoked Abort' 'native [0-9a-f]+ \(native SIGABRT @ com\.kaiharimoto\.rs\.neue_android\.shell\.'
# Android's own report of the native end, read by the launch after it, and adopted into the journal by the builder. Asked before the next crash,
# which begins the log afresh.
if cafter 0 NeueCrash | grep -q 'a native crash kept to show'; then pass "the native end read from Android's exit reasons"; else fail "the native end was not read from Android's exit reasons"; fi
if cafter 0 NeueCrash | grep -q 'a native end adopted into the journal'; then pass "the native end adopted into the journal"; else fail "the native end was not adopted into the journal"; fi
# A deck nobody saved, Auto save off, and then a panic with the deck half changed: it is copied as it last stood whole, the next start
# names the copy, and Open brings it back with all its cards (B996). The deck in the library is another, and stays.
had=$(total)
crashed unsaved 'panic: a made-up panic the walk asked for' 'a panic kept: last-crash.txt and the journal' 'caught [0-9a-f]+ \(panic @ com\.kaiharimoto\.rs\.neue_android\.shell'
cexpect 0 NeueCrash 'the last run left: Your unsaved deck was kept as Lantern Parade [0-9]{8}-[0-9]{6}\.ydkx in the recovered folder\.' 10 "the next start names the copy"
copy=$(adb shell run-as "$pkg" ls files/neue-rs-preview/recovered 2>/dev/null | tr -d '\r')
if echo "$copy" | grep -E -q '^Lantern Parade [0-9]{8}-[0-9]{6}\.ydkx$'; then pass "one copy of the deck nobody saved: $copy"; else fail "the recovered folder holds: ${copy:-nothing}"; fi
shot "43-the-copy-offered"
# The library's deck has as many cards, so the count alone says nothing of the press: the two are told apart by their names.
library=$(named)
if [ "$library" = deck ]; then pass "the library's own deck is open before it: $library"; else fail "the deck open before the copy is ${library:-nothing}, and not the library's"; fi
if tap_name shell:note; then
  if [ -n "$had" ] && [ "$had" -gt 0 ] && wait_named shell:toast 15 && wait_deck "Lantern Parade" 15 && wait_total "$had" 15; then
    pass "Open brings the copy in whole: $(named), $had cards"
  else
    fail "Open did not bring the copy in: $(named), $(total) cards, and $had before the crash"
  fi
  sleep 2
  if adb shell run-as "$pkg" ls files/neue-rs-preview/operator/guard-restart.txt > /dev/null 2>&1; then fail "the word was answered, and is there still"; else pass "answered, the word is let go of"; fi
  shot "44-the-copy-opened"
fi
# The frames named on the device: a function of the preview's in the panic's report, and in Android's trace of the abort.
if grep -q 'at com\.kaiharimoto\.rs\.neue_android\.shell\.run' "$out/crash-rust.txt"; then pass "the panic's frames are named, down to the app's own loop: $(grep -c 'at com.kaiharimoto' "$out/crash-rust.txt") of the preview's own"; else fail "the panic's frames are not named (crash-rust.txt)"; fi
if grep -q '^signal: SIGABRT' "$out/crash-native.txt" && grep -E -q '^ +#[0-9]+ pc .*neue_android' "$out/crash-native.txt" && grep -q 'BuildId: ' "$out/crash-native.txt"; then
  pass "the native crash's report holds its signal and its frames: $(grep -E '^ +#[0-9]+ pc .*neue_android::' "$out/crash-native.txt" | head -1 | sed 's/.* (\(.*\)) (BuildId.*/\1/')"
else
  fail "the native crash's report holds no signal or no frames (crash-native.txt)"
fi
lines > "$out/neue-crashes.txt"
adb logcat -d > "$out/logcat-crashes.txt" 2>&1
if alive; then pass "running after the crashes"; else fail "the app is gone after the crashes"; fi

note "- renderer: $(cat "$out"/neue*.txt | grep -o 'GL made: .*' | head -1)"
note "- memory: $(grep -E 'TOTAL PSS|TOTAL:' "$out/meminfo.txt" | head -1 | tr -s ' ')"

# The text input's own classes wrote every field's words here, a key's and a password's too; its calls are taken out as the APK is packed
# (apk/build.gradle.kts). Their tags all begin with "gti.".
told=$(cat "$out"/logcat*.txt | grep -c ' gti\.')
looked=$(cat "$out"/logcat*.txt | wc -l)
if [ "$looked" -gt 1000 ] && [ "$told" -eq 0 ]; then
  pass "no word of a field's by the text input's own classes, in $looked lines of the device's log"
else
  fail "the text input's own classes wrote $told of $looked lines of the device's log (logcat*.txt)"
fi

[ -n "${GITHUB_STEP_SUMMARY:-}" ] && cat "$summary" >> "$GITHUB_STEP_SUMMARY"
if [ "$failed" -ne 0 ]; then echo "The walk failed."; exit 1; fi
echo "The walk passed."
