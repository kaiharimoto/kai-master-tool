#!/usr/bin/env python3
"""Whether the phone's owner is asked before their desk is told yes, and only their yes signs (`PhoneKeys.java`).

    approves.py --apk <apk> --desk <the example `desk`> <out-folder>      on the emulator `adb` reaches, and on nothing else

The desk is made up (`examples/desk.rs`): the app's own server on this computer, with one question waiting, which writes down each yes it took
and the words the phone had to show for it. The emulator is given a PIN and a finger, which are taken away again at the end. The phone is paired
by the desk's code, read as a picture, and then:

    a yes by the finger is signed, and the desk takes it: what the prompt showed is what was signed, word for word;
    a finger beside the prompt, Back, five wrong fingers, and the phone locked while the prompt stands: nothing reaches the desk;
    after each the question can be answered still, and at the end a yes by the PIN is taken as the first was.

A prompt is Android's own, and no picture of it can be kept: what it says is read as a reader of the screen reads it.
"""

import argparse
import html
import os
import re
import subprocess
import sys
import time

import day
from day import Gone
from versions import Device

PIN = "2580"
ASKS = "Approve on the desk"
NOTICES = "android.permission.POST_NOTIFICATIONS"


class Owner(Device):
    """The emulator, asked by the words on its screen, Android's own among them."""

    tags = [*Device.tags, "NeueRemote"]

    def seen(self):
        """What the screen says to a reader: the words, and where."""
        for _ in range(3):
            said = self.shell("rm -f /sdcard/approves.xml; uiautomator dump /sdcard/approves.xml > /dev/null 2>&1; cat /sdcard/approves.xml 2> /dev/null")
            found, self.dumped = [], said
            for node in re.findall(r"<node [^>]*>", said):
                of = {name: html.unescape(words) for name, words in re.findall(r'([\w-]+)="([^"]*)"', node)}
                at = re.fullmatch(r"\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]", of.get("bounds", ""))
                for words in dict.fromkeys((of.get("text", ""), of.get("content-desc", ""))):
                    # What opens more ends in dots on the screen.
                    if words and at:
                        found.append((re.sub(r" ?(…|\.\.\.)$", "", words), tuple(map(int, at.groups()))))
            if found:
                return found
            self.wait(1)
        return []

    def asks_pin(self):
        """Whether a field for a secret has the screen, whatever Android calls it there."""
        self.seen()
        return 'password="true"' in self.dumped

    def sees(self, pattern, seconds=5):
        end = time.time() + seconds
        while True:
            found = [at for words, at in self.seen() if re.fullmatch(pattern, words, re.S) and at[3] - at[1] >= 12]
            if found:
                return found[-1]
            if time.time() > end:
                return None
            self.wait(0.5)

    def push(self, pattern, seconds=10, then=1.5):
        """A finger on the last of the words `pattern`, which is the one on top."""
        at = self.sees(pattern, seconds)
        if not at:
            raise Gone(f"no \"{pattern}\" on the screen, which has: {'; '.join(words[:40] for words, _ in self.seen())[:500]}")
        self.press((at[0] + at[2]) // 2, (at[1] + at[3]) // 2)
        self.wait(then)

    def reaches(self, pattern):
        """`pattern`, the page drawn up until it stands clear of the screen's foot."""
        wide, tall = self.screen()
        for _ in range(8):
            at = self.sees(pattern, 1)
            if at and at[3] < tall * 0.88:
                return True
            self.swipe(wide // 2, tall * 7 // 10, wide // 2, tall * 4 // 10)
            self.wait(1.2)
        return False

    def finger(self, n):
        self.adb("emu", "finger", "touch", str(n))
        self.wait(0.4)
        self.adb("emu", "finger", "remove")

    def pin(self):
        self.shell(f"input text {PIN}")
        self.wait(0.5)
        self.shell("input keyevent KEYCODE_ENTER")
        self.wait(2)

    def locked(self):
        return "KeyguardShowing=true" in self.shell("dumpsys activity activities")

    def fingers(self):
        return any(int(n) for n in re.findall(r'"count":\s*(\d+)', self.shell("dumpsys fingerprint")))

    def refused(self):
        """How many fingers Android has said no to; those at a prompt that signs are counted apart. None where it does not say."""
        said = re.findall(r'"reject(?:Crypto)?":\s*(\d+)', self.shell("dumpsys fingerprint"))
        return sum(map(int, said)) if said else None

    def without(self, pattern):
        """Whether the screen was read, and has no such words: one nobody could read says nothing of them."""
        words = [words for words, _ in self.seen()]
        return bool(words) and not any(re.fullmatch(pattern, one, re.S) for one in words)


class Approves(day.Day):
    def __init__(self, phone, out, program):
        super().__init__(phone, out, 1, False)
        self.program, self.desk, self.taken = program, None, 0
        self.log = os.path.join(out, "desk.txt")

    # The desk.

    def told(self):
        with open(self.log, encoding="utf-8") as of:
            return of.read().splitlines()

    def yeses(self):
        """The words of each yes the desk took."""
        return [" ".join(line.split(": ", 1)[1].split()) for line in self.told() if re.match(r"yes \d+: ", line)]

    def says(self, line, seconds):
        return self.phone.comes(lambda: line in self.told(), seconds)

    # The phone.

    def enrols(self):
        """The emulator's finger 1, let in by Android's own pages, whose words and number are another on each version."""
        phone = self.phone
        phone.shell("am start -a android.settings.FINGERPRINT_ENROLL")
        phone.wait(3)
        shown, pages = None, 0
        # Each page's words are kept, and its picture: where this fails is what is wanted of it.
        with open(os.path.join(self.out, "enrol.txt"), "w", encoding="utf-8") as to:
            for _ in range(60):
                if phone.fingers():
                    break
                secret = phone.asks_pin()
                words = [words for words, _ in phone.seen()]
                if words != shown and pages < 20:
                    shown, pages = words, pages + 1
                    to.write(f"{pages}: {' | '.join(words)}\n")
                    phone.picture(f"0-enrol-{pages}")
                press = next((w for w in words if re.fullmatch(r"(I )?agree|More|Next|Start|Continue|OK|Set up", w, re.I)), None)
                if secret:
                    phone.pin()
                elif press:
                    phone.push(re.escape(press), 2, 1)
                else:
                    phone.finger(1)
                    phone.wait(1)
        phone.picture("0-the-finger")
        phone.shell("input keyevent KEYCODE_HOME")
        return phone.fingers()

    def pairs(self):
        phone = self.phone
        code = os.path.join(self.out, "code.bmp")
        self.desk = subprocess.Popen([self.program, code], stdin=subprocess.PIPE, stdout=open(self.log, "w", encoding="utf-8"))
        if not self.says("ready", 20):
            raise Gone("the made-up desk did not open")
        try:
            phone.adb("push", code, "/data/local/tmp/code.bmp")
        finally:
            # A code is a secret while it is good: it is not among what is kept of the walk.
            os.remove(code)
        phone.shell(f"run-as {phone.pkg} cp /data/local/tmp/code.bmp files/code.bmp; rm /data/local/tmp/code.bmp")
        # A launch that carries something is a new document's, or Android drops what it carries (walk.sh).
        phone.shell(f"am start -W -f 0x18000000 -n {phone.activity} --es neue.picked code.bmp")
        phone.wait(3)
        phone.push("Settings")
        if phone.sees("Topics", 2):
            phone.push("Topics")
        if not phone.sees("Runs & usage", 1):
            phone.push("Assistant")
        phone.push("Runs & usage")
        if phone.sees("Done", 1):
            phone.push("Done")
        if not phone.reaches("Code from a picture"):
            phone.picture("1-no-code")
            raise Gone("Settings has no way to read a desk's code")
        phone.push("Code from a picture")
        paired = self.says("paired", 30)
        self.held(paired, "the phone is paired by the desk's code" if paired else "the desk was not paired with")
        phone.picture("1-paired")
        if not paired:
            raise Gone("nothing can be approved")

    def opens(self):
        """The desk's page on the phone, on the line to it."""
        phone = self.phone
        # Where the line ended, as it does while the phone is locked, it is called again.
        if phone.sees("Try again", 1):
            if phone.sees("Yes", 1):
                # Sync is off here, so nothing would carry what was signed: none is asked for, and that is said (B1645).
                phone.push("Yes", then=3)
                right = phone.sees(r"Your desk is not reached, and sync is off on this phone.*", 5) and phone.without(ASKS)
                self.held(bool(right), "with no line and no sync a Yes asks for nothing, and the page says that nothing was sent" if right else
                          "with no line and no sync a Yes is asked for, or nothing says that it was not sent")
                if phone.sees(ASKS, 1):
                    phone.back()
                    phone.wait(2)
            phone.push("Try again", then=3)
        elif not phone.sees("Yes", 1) and phone.reaches("Open the desk"):
            phone.push("Open the desk")
        if phone.sees("Try again", 1):
            raise Gone("the desk is not reached again")
        if not phone.sees("Yes", 20):
            phone.picture("no-question")
            raise Gone(f"the desk's question is not on the page: {'; '.join(words[:60] for words, _ in phone.seen())[:500]}")

    def prompted(self):
        """Yes pressed, and Android's prompt come: the words it shows."""
        phone = self.phone
        self.opens()
        phone.push("Yes", 10, 1)
        if not phone.sees(ASKS, 15):
            phone.picture("no-prompt")
            raise Gone(f"no prompt came; the screen has: {'; '.join(words[:60] for words, _ in phone.seen())[:500]}")
        return [" ".join(words.split()) for words, _ in phone.seen()]

    def taken_now(self, by, shown):
        """The desk has one yes more, and its words are those the prompt showed."""
        self.taken += 1
        came = self.phone.comes(lambda: len(self.yeses()) == self.taken, 20)
        self.held(came, f"a yes by {by} is signed, and the desk takes it" if came else f"a yes by {by} did not reach the desk, which has {len(self.yeses())}")
        if not came:
            self.taken = len(self.yeses())
            return
        signed = self.yeses()[-1]
        self.held(signed in shown, f"the prompt showed what was signed: {signed}" if signed in shown else
                  f"what was signed is \"{signed}\", and the prompt showed: {' / '.join(shown)[:400]}")

    def nothing(self, name, does):
        """The prompt asked for, `does` done to it, and no yes: neither on the desk nor, a while after, late."""
        phone = self.phone
        self.opens()
        since = phone.mark()
        self.prompted()
        does()
        phone.wait(6)
        self.held(len(self.yeses()) == self.taken, f"{name}: nothing is signed" if len(self.yeses()) == self.taken else f"{name}: the desk was told yes")
        self.taken = len(self.yeses())
        stood = bool(phone.sees(ASKS, 1))
        if stood:
            # It may stand still, for its PIN: that is Android's to say. It is put away.
            self.note(f"- {name}: the prompt stands still")
            # After five wrong fingers it asks for the PIN, and the first Back may only put its keyboard away (Android 15).
            for _ in range(3):
                phone.back()
                phone.wait(2)
                if phone.without(ASKS):
                    break
        gone = phone.without(ASKS)
        self.held(gone, f"{name}: the prompt is gone" if gone else f"{name}: the prompt stands, or the screen could not be read")
        # 0 is a yes; whoever waits has to hear of every other end, or the page would wait for ever.
        heard = phone.says("NeueRemote", r"^approval prompt: [1-9]", since, 5) and not phone.says("NeueRemote", r"^approval prompt: 0", since, 0.1)
        self.held(heard, f"{name}: the app heard that it was no yes{', as Back put it away' if stood else ''}" if heard else f"{name}: the app heard nothing, or a yes")
        if not phone.in_front():
            phone.front()
            phone.wait(3)
        phone.picture(name.replace(" ", "-"))

    def beside(self):
        wide, tall = self.phone.screen()
        self.phone.press(wide // 2, tall // 12)

    def wrong(self):
        was = self.phone.refused()
        for _ in range(5):
            self.phone.finger(2)
            self.phone.wait(1.5)
        now = self.phone.refused()
        # Else a finger nobody felt would pass for one that was refused.
        felt = was is not None and now is not None and now > was
        self.held(felt, f"Android said no to {now - was} of the five fingers" if felt else f"Android tells of no finger it refused: {was} before, {now} after")

    def locks(self):
        phone = self.phone
        phone.shell("input keyevent KEYCODE_POWER")
        phone.wait(4)
        was = phone.locked()
        phone.shell("input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard")
        phone.wait(2)
        phone.pin()
        self.held(was and not phone.locked(), "the phone was locked, and opened again" if was else "the phone did not lock")

    def lives(self):
        phone = self.phone
        if phone.api < 30:
            raise Gone("before Android 11 the prompt takes a finger alone, which this walk does not ask for")
        said = phone.shell(f"locksettings set-pin {PIN}")
        try:
            if "successfully" not in phone.shell(f"locksettings verify --old {PIN}"):
                raise Gone(f"the emulator took no PIN: {said.strip()[:200]}")
            has_finger = self.enrols()
            # Red without it: a yes by the PIN alone is half of what was asked.
            self.held(has_finger, "the emulator has a PIN and a finger" if has_finger else
                      "the emulator took no finger (enrol.txt says how far it came), so of the finger nothing is judged: what follows is by the PIN")
            phone.begins()
            phone.shell(f"pm grant {phone.pkg} {NOTICES}")
            self.pairs()

            def first():
                shown = self.prompted()
                if has_finger:
                    phone.finger(1)
                else:
                    phone.pin()
                self.taken_now("the finger" if has_finger else "the PIN", shown)

            self.step("a yes", first)
            self.step("a finger beside the prompt", lambda: self.nothing("2 a finger beside it", self.beside))
            self.step("Back", lambda: self.nothing("3 Back", phone.back))
            if has_finger:
                self.step("five wrong fingers", lambda: self.nothing("4 five wrong fingers", self.wrong))
            self.step("the phone locked", lambda: self.nothing("5 the phone locked", self.locks))

            def last():
                shown = self.prompted()
                if phone.sees("Use PIN", 2):
                    phone.push("Use PIN")
                phone.pin()
                self.taken_now("the PIN", shown)

            self.step("a yes by the PIN", last)
            others = [line for line in self.told() if line.startswith("other: ")]
            self.held(not others, f"the desk was asked nothing else: {others[:3]}" if others else "the desk was asked nothing else")
            self.held(bool(phone.pid()), "the app is there still")
        finally:
            phone.shell(f"locksettings clear --old {PIN}")
            if self.desk:
                self.desk.kill()


def main():
    asked = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    asked.add_argument("out")
    asked.add_argument("--apk", required=True)
    asked.add_argument("--desk", required=True)
    given = asked.parse_args()
    day.emulator_or_nothing()
    right = day.walks(given.out, 2, lambda: Owner(given.out, given.apk), lambda phone: Approves(phone, given.out, given.desk),
                      lambda phone: f"## The owner's yes on Android {phone.shell('getprop ro.build.version.release').strip()} (API {phone.api})\n",
                      lambda walk: not walk.failed)
    sys.exit(0 if right else 1)


if __name__ == "__main__":
    main()
