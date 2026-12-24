# What Android does to every app, whoever presses: read by walk.sh, with its helpers, while the made-up model of step 20c still
# answers and Ai's panel stands open.

# Ends the process out of sight as Android does when it wants the memory, and opens the app again from its task. Not a crash and
# not a stop by the person: nothing is told, and what the activity had is handed to the one made next.
killed_and_back() {
  sleep 3
  adb shell am kill "$pkg"
  sleep 2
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
if [ -n "$(centre ai:box)" ]; then
  adb shell input keycombination KEYCODE_CTRL_LEFT KEYCODE_I
  sleep 2
fi
row=$(addable | awk '{ print $1 }')
if [ -z "$row" ]; then
  fail "no pool card in view can be added before the kill (layout: $(layout | cut -c1-200))"
else
  read -r x y <<< "$(centre "card:pool:$row")"
  before=$(total)
  adb shell "input tap $x $y; sleep 0.05; input tap $x $y; sleep 0.4; input keyevent KEYCODE_HOME"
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
