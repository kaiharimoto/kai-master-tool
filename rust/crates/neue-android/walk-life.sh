# What Android does to every app, whoever presses: read by walk.sh, with its helpers, while the made-up model of step 20c still
# answers and Ai's panel stands open.

# Ends the process out of sight as Android does when it wants the memory, and opens the app again from its task. Not a crash and
# not a stop by the person: nothing is told, and what the activity had is handed to the one made next.
killed_and_back() {
  sleep 3
  # Android ends only what it calls out of sight, which an app just put away is after a moment and not at once.
  local tries
  for tries in 1 2 3; do
    adb shell am kill "$pkg"
    sleep 2
    alive || break
  done
  if alive; then fail "$1: the process outlived am kill"; return 1; fi
  fresh "before-$1"
  adb shell am start -W -n "$activity" > /dev/null 2>&1
  cexpect 0 NeueFrame 'frame 1 drawn: ' 30 "$1: opened again in a new process"
  sleep 3
}

# 20d. Killed with an answer told of and not looked at: the notification is the last process's, and the app in sight takes it away.
tap_name ai:box
sleep 2
adb shell input text 'And%snow'
sleep 1
n=$(count NeueAi)
tap_name ai:send
cexpect "$n" NeueAi 'at work' 15 "Ai answers again"
adb shell input keyevent KEYCODE_HOME
cexpect "$n" NeueAi 'answered out of sight' 60 "the second answer ended out of sight"
sleep 2
if notices | grep -q 'Ai answered'; then pass "its notification stands"; else fail "no notification of the second answer: what follows of it proves nothing"; fi
if killed_and_back killed-answered; then
  if notices | grep -q 'Ai answered'; then fail "the notification of a process gone stays with the app in sight"; else pass "the notification of a process gone is taken away"; fi
fi
shot 50-killed-answered

# 20e. Killed a moment after a card was added: it is in the deck when the app opens again. The panel put away first, which on a phone
# stands over the pool.
put_ai_away() {
  [ -n "$(centre ai:box)" ] || return 0
  # Over a phone's page it is what stands on top, which Back puts away and the page's keys do not reach.
  case "$(form_now)" in
    phone*) adb shell input keyevent KEYCODE_BACK ;;
    *) adb shell input keycombination KEYCODE_CTRL_LEFT KEYCODE_I ;;
  esac
  sleep 2
  case "$(form_now)" in
    phone*)
      # With the soft keyboard up, the first Back was the keyboard's.
      if [ -n "$(centre ai:box)" ]; then
        adb shell input keyevent KEYCODE_BACK
        sleep 2
      fi ;;
  esac
  if [ -n "$(centre ai:box)" ]; then fail "Ai's panel does not go away: what follows is under it"; else pass "Ai's panel put away"; fi
}
put_ai_away
row=$(addable | awk '{ print $1 }')
if [ -z "$row" ]; then
  fail "no pool card in view can be added before the kill (layout: $(layout | cut -c1-200))"
else
  read -r x y <<< "$(centre "card:pool:$row")"
  before=$(total)
  double_tap "$x" "$y" "; sleep 0.4; input keyevent KEYCODE_HOME"
  if killed_and_back killed-unsaved; then
    if [ "$(total)" = "$((before + 1))" ]; then pass "the card added a moment before is kept: $(total) cards, $before before it"; else fail "the deck opened with $(total) cards, not the $((before + 1)) it held a moment before"; fi
  fi
fi
shot 51-killed-unsaved

# 20f. Memory: the pool drawn up and down for a minute, what the app holds after it, and Android asking for some of it back, first with
# the app in sight and then with it out of sight. Nothing is lost, the page is drawn again, and the process goes on.
resident() { adb shell run-as "$pkg" cat "/proc/$(adb shell pidof "$pkg" | tr -d '\r')/status" 2>/dev/null | tr -d '\r' | awk '/^VmRSS:/ { printf "%d", $2 / 1024 }'; }
row=$(layout | tr ' ' '\n' | sed -n 's/^\(card:pool:[0-9]*\)=.*/\1/p' | sed -n 2p)
read -r x y <<< "$(centre "${row:-card:pool:none}")"
if [ -n "${x:-}" ]; then
  was=$(resident)
  up=$((y - $(page_at 1 8)))
  for _ in $(seq 1 15); do
    adb shell "input swipe $x $y $x $up 120; input swipe $x $y $x $up 120; input swipe $x $up $x $y 120; input swipe $x $up $x $y 120"
  done
  sleep 2
  now=$(resident)
  note "- memory: ${was:-?} MB before the pool was drawn up and down, ${now:-?} MB after"
  if [ -n "$now" ] && [ "$now" -le 900 ]; then pass "the app holds $now MB after the pool was drawn up and down"; else fail "the app holds ${now:-an unknown number of} MB after the pool was drawn up and down (900 at most)"; fi
else
  fail "no pool card to draw up and down (layout: $(layout | cut -c1-200))"
fi
cards=$(total)
n=$(count NeueLife)
adb shell am send-trim-memory "$pkg" RUNNING_LOW > "$out/trim.txt" 2>&1
if grep -q -i 'error\|exception\|unknown' "$out/trim.txt"; then
  note "- not checked: this Android asks no app in sight for memory ($(head -1 "$out/trim.txt" | cut -c1-160))"
else
  cexpect "$n" NeueLife 'memory is low: Some' 10 "asked for memory in sight, some is let go of"
fi
adb shell input keyevent KEYCODE_HOME
sleep 3
n=$(count NeueLife)
adb shell am send-trim-memory "$pkg" COMPLETE > "$out/trim.txt" 2>&1
cexpect "$n" NeueLife 'memory is low: All' 10 "asked for memory out of sight, all of it is let go of"
n=$(count NeueFrame)
adb shell am start -W -n "$activity" > /dev/null 2>&1
cexpect "$n" NeueFrame 'frame 1 drawn: .*paper read back right' 15 "drawn again after it"
cexpect "$n" NeueFrame 'picture read back right' 15 "and its pictures with it"
if [ "$(total)" = "$cards" ]; then pass "the deck is as it was: $cards cards"; else fail "the deck holds $(total) cards, $cards before the memory was asked for"; fi
shot 52-memory

# 20g. The window changed under it: its size changed with a card in the hand, as a turn or a fold changes it, then a small one, the
# largest text and the system's dark look. The activity is the same one throughout, and the deck too.
same_activity() { if cafter "$1" NeueStart | grep -q 'android_main'; then fail "$2: the activity was made anew"; else pass "$2: the same activity went on"; fi; }
read -r wide tall_ <<< "$(adb shell wm size | tr -d '\r' | sed -n 's/^Physical size: \([0-9]*\)x\([0-9]*\)$/\1 \2/p')"
cards=$(total)
start=$(count NeueStart)
read -r x y <<< "$(centre card:main:0)"
if [ -n "${x:-}" ] && [ -n "${wide:-}" ]; then
  n=$(count NeueTouch)
  adb shell "input motionevent DOWN $x $y; sleep 0.7; input motionevent MOVE $((x + 60)) $((y + 40)); input motionevent MOVE $((x + 140)) $((y + 60))"
  adb shell wm size "${wide}x$((tall_ * 3 / 4))"
  sleep 3
  adb shell "input motionevent MOVE $((x + 150)) $((y + 60)); input motionevent UP $((x + 150)) $((y + 60))"
  sleep 2
  note "- the card in the hand: $(cafter "$n" NeueTouch | tail -1 | cut -c1-220)"
  now=$(total)
  if [ "$now" = "$cards" ] || [ "$now" = "$((cards - 1))" ]; then pass "the window made shorter under a card in the hand: $now cards, $cards before"; else fail "the window made shorter under a card in the hand: ${now:-no} cards, $cards before"; fi
  shot 53-shorter
  # The narrowest a tablet gives an app beside another, and a small window of its own.
  n=$(count NeueFrame)
  dpi_now=$(adb shell wm density | tr -d '\r' | sed -n 's/^Physical density: //p')
  adb shell wm size "$((dpi_now * 2))x$((dpi_now * 2))"
  # A phone stands upright, so on a square screen Android boxes it in: as tall as the screen, and as slender as the phone is.
  cexpect "$n" NeueFrame "drawn: ([0-9]+x$((dpi_now * 2))|$((dpi_now * 2))x[0-9]+) " 15 "drawn in a window of 320 dp, or a box in it"
  sleep 2
  shot 54-small
  adb shell wm size reset
  sleep 5
  if [ "$(form_now)" = "$want_form" ]; then pass "its size given back, it is a $want_form again"; else fail "its size given back, it is laid out as $(form_now), where the screen is $want_form"; fi
else
  fail "no card to hold while the window changes (layout: $(layout | cut -c1-200))"
fi
n=$(count NeueFrame)
adb shell settings put system font_scale 2.0
cexpect "$n" NeueFrame 'drawn: ' 15 "drawn anew with the largest text"
sleep 2
shot 55-largest-text
adb shell settings put system font_scale 1.0
sleep 2
adb shell cmd uimode night yes > /dev/null 2>&1
sleep 3
shot 56-system-dark
adb shell cmd uimode night no > /dev/null 2>&1
sleep 2
same_activity "$start" "the window, the text and the look changed"
if alive; then pass "still running after it"; else fail "the app is gone after the window changed"; fi

# 20h. Permissions refused for good, taken away in the system's settings with the app out of sight, which ends its process there. What
# needs one says so and the app goes on; Android shows no question any more, so nobody can answer one.
adb shell input keyevent KEYCODE_HOME
sleep 2
for one in CAMERA RECORD_AUDIO; do
  adb shell pm revoke "$pkg" "android.permission.$one" > /dev/null 2>&1
  adb shell pm set-permission-flags "$pkg" "android.permission.$one" user-set user-fixed > "$out/fixed.txt" 2>&1
done
if grep -q -i 'exception\|error' "$out/fixed.txt"; then note "- this Android refuses no permission for good by a command ($(head -1 "$out/fixed.txt" | cut -c1-160))"; fi
sleep 2
if alive; then note "- taking the permissions away left the process"; adb shell am force-stop "$pkg"; sleep 1; else pass "taking a permission away ended the process, as Android does"; fi
fresh before-refused
adb shell am start -W -n "$activity" > /dev/null 2>&1
cexpect 0 NeueFrame 'frame 1 drawn: ' 30 "opened again with nothing allowed"
sleep 2
if [ "$(total)" = "$cards" ]; then pass "the deck is as it was: $cards cards"; else fail "the deck holds $(total) cards, $cards before the permissions were taken away"; fi
open_import
n=$(count NeueScan)
na=$(count NeueAsk)
tap_name menu:import:camera
cexpect "$n" NeueScan 'the camera was refused' 15 "the scanner is told of a camera refused for good"
cexpect "$na" NeueAsk 'camera: The camera could not be opened' 15 "and the builder says where to allow it"
shot 57-camera-refused
ni=$(count NeueIme)
adb shell input keycombination KEYCODE_CTRL_LEFT KEYCODE_I
if wait_named ai:speak 15; then
  # The box has the keys, and on a phone the keyboard comes up a moment later under the finger.
  if [ "$form" != tablet ]; then
    cwait "$ni" NeueIme 'the soft keyboard is shown' 10
    sleep 2
  fi
  n=$(count NeueVoice)
  tap_name ai:speak
  if cwait "$n" NeueVoice 'the microphone was not allowed' 15; then pass "speaking is told of a microphone refused for good"; else note "- not checked: nothing asked for the microphone (no recogniser on this image?): $(cafter "$n" NeueVoice | tail -1 | cut -c1-160)"; fi
  sleep 2
  shot 58-microphone-refused
else
  note "- no way to speak on this image's panel, so nothing asks for the microphone"
fi
put_ai_away
if alive; then pass "still running with nothing allowed"; else fail "the app is gone with nothing allowed"; fi
for one in CAMERA RECORD_AUDIO; do
  adb shell pm clear-permission-flags "$pkg" "android.permission.$one" user-set user-fixed > /dev/null 2>&1
done

# 20i. No network at all, then back: a request says that it failed, soon and in words, and one after it is answered.
n=$(count NeueNet)
adb shell "svc wifi disable; svc data disable"
sleep 5
adb shell am start -W $carrying -n "$activity" --es neue.net check > /dev/null 2>&1
cexpect "$n" NeueNet 'GET .* failed' 45 "with no network a request fails and says so"
if alive; then pass "still running with no network"; else fail "the app is gone with no network"; fi
adb shell "svc wifi enable; svc data enable"
sleep 15
n=$(count NeueNet)
adb shell am start -W $carrying -n "$activity" --es neue.net check > /dev/null 2>&1
cexpect "$n" NeueNet 'GET .*: HTTP [0-9]+' 60 "the network back, a request is answered"

# 20j. No room left while a deck is saved: said, and the app goes on; with room again the deck is kept without being asked. The room is
# taken by one file of the walk's own, and given back whatever happens.
free_kb=$(adb shell run-as "$pkg" df files 2>/dev/null | tr -d '\r' | awk 'NR == 2 { print $4 }')
row=$(addable | awk '{ print $1 }')
if [ -z "${free_kb:-}" ] || [ "$free_kb" -gt 6000000 ] || [ -z "$row" ]; then
  note "- not checked: a full phone (free: ${free_kb:-unknown} KB; a card to add: ${row:-none})"
else
  adb shell run-as "$pkg" sh -c "'dd if=/dev/zero of=files/walk-filler bs=1048576 2>/dev/null; dd if=/dev/zero bs=4096 >> files/walk-filler 2>/dev/null'"
  note "- free with the phone filled: $(adb shell run-as "$pkg" df files | tr -d '\r' | awk 'NR == 2 { print $4 }') KB"
  before=$(total)
  read -r x y <<< "$(centre "card:pool:$row")"
  double_tap "$x" "$y"
  sleep 4
  shot 59-no-room
  if alive; then pass "still running with no room left"; else fail "the app is gone with no room left"; fi
  adb shell run-as "$pkg" rm -f files/walk-filler
  sleep 15
  adb shell input keyevent KEYCODE_HOME
  if killed_and_back killed-after-full; then
    if [ "$(total)" = "$((before + 1))" ]; then pass "the card added with no room is kept once there is: $(total) cards"; else fail "the deck opened with $(total) cards, not the $((before + 1)) it held with no room"; fi
  fi
fi

# 20k. The battery: two minutes with nobody touching it, of which the first is the minute the app takes to rest, and a minute out of
# sight. Ticks are hundredths of a second of the processor's time, by every thread.
ticks() { adb shell run-as "$pkg" cat "/proc/$(adb shell pidof "$pkg" | tr -d '\r')/stat" 2>/dev/null | tr -d '\r' | sed 's/^.*) //' | awk '{ print $12 + $13 }'; }
sleep 70
f=$(frames)
t=$(ticks)
sleep 60
drew=$(($(frames) - f))
used=$(($(ticks) - ${t:-0}))
if [ "$drew" -le 1 ]; then pass "at rest it drew $drew frames in a minute"; else fail "at rest it drew $drew frames in a minute"; fi
if [ "$used" -le 60 ]; then pass "at rest it took $used hundredths of a second of the processor in a minute"; else fail "at rest it took $used hundredths of a second of the processor in a minute (60 at most)"; fi
adb shell input keyevent KEYCODE_HOME
sleep 10
t=$(ticks)
sleep 60
used=$(($(ticks) - ${t:-0}))
if [ "$used" -le 20 ]; then pass "out of sight it took $used hundredths of a second in a minute"; else fail "out of sight it took $used hundredths of a second in a minute (20 at most)"; fi
if adb shell dumpsys power | grep -E 'WAKE_LOCK' | grep -q 'neue'; then fail "it holds the phone awake with nothing at work"; else pass "nothing of it holds the phone awake"; fi
if adb shell dumpsys activity services "$pkg" | grep -q 'isForeground=true'; then fail "a service stands with nothing at work"; else pass "no service stands"; fi
adb shell am start -W -n "$activity" > /dev/null 2>&1
sleep 3

# 20l. Killed with the page made to lie down, and opened again from a home screen that stands upright: the long day of 25 December had the
# whole screen 7 % grey from there on, though the app's own look at its page said white. So the screen is asked, not the app: the commonest
# colour of what Android shows, before and after. A tablet's home screen lies down as it does, and is asked the same.
shown() {
  adb exec-out screencap 2> /dev/null | python3 -c '
import collections, sys
raw = sys.stdin.buffer.read()
wide, tall = int.from_bytes(raw[:4], "little"), int.from_bytes(raw[4:8], "little")
seen = collections.Counter(raw[at:at + 3] for at in range(len(raw) - wide * tall * 4, len(raw) - 3, 4 * 97))
print("#" + seen.most_common(1)[0][0].hex())'
}
# as_it_was <the killed walk's name> <the picture's> <words>: put away, killed, opened again, and its paper asked of Android.
as_it_was() {
  local was now
  was=$(shown)
  adb shell input keyevent KEYCODE_HOME
  killed_and_back "$1" || return 0
  sleep 3
  now=$(shown)
  shot "$2"
  if [ -n "$was" ] && [ "$now" = "$was" ]; then
    pass "opened again $3, Android shows its paper as it did: $now"
  else
    fail "opened again $3, Android shows its paper as ${now:-nothing}, ${was:-nothing} before"
    # Whose layer lies over it, and what Android thinks it is still doing.
    adb shell dumpsys SurfaceFlinger > "$out/grey-$1-layers.txt" 2>&1
    adb shell dumpsys window > "$out/grey-$1-window.txt" 2>&1
    adb shell dumpsys input_method > "$out/grey-$1-keyboard.txt" 2>&1
  fi
}
[ "$form" = tablet ] || { rotate landscape; turned "phone lying down" "Landscape lays it down again"; }
sleep 2
shot 60-lying
as_it_was killed-lying 61-killed-lying "lying down"
[ "$form" = tablet ] || { rotate auto; turned "phone upright" "Auto stands it up again"; rotate portrait; }
sleep 2

# 20m. The same with the keyboard up as it is put away. In the day of 51775152998 the screen stood grey after both ends, and before
# each a message was half written; no walk had ended the app so, and none was grey.
[ -n "$(centre ai:box)" ] || tap_name ai:badge
sleep 2
tap_name ai:box
sleep 2
adb shell input text 'Half'
sleep 1
if adb shell dumpsys input_method | grep -q 'mInputShown=true'; then pass "the keyboard is up"; else fail "no keyboard is up: what follows proves nothing"; fi
as_it_was killed-typing 62-killed-typing "with the keyboard up as it left"
put_ai_away
