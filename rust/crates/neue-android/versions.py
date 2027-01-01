#!/usr/bin/env python3
"""The app on one version of Android, looked at where the versions differ. Android 8 is the oldest it runs on, and walk.sh and day.py
go on Android 14 alone.

    versions.py --apk <apk> <out-folder> [--kotlin <the Kotlin app's apk>]     on the emulator `adb` reaches, and on nothing else
    versions.py --here <out-folder>                                            on the stand-in: the script tried, nothing measured

What is looked at: the surface and its GL; the page between the system's bars, upright and lying down; Back by its key and by a
finger's swipe, with something open and with nothing; every page, upright and lying down, with letters of their own size and twice it; a field low on the page over the keyboard, and what is typed in it; Settings, the
duel and its dialog; the system's picker; a file another app hands over; the scanner; Ai at work out of sight, the question for
notifications and the notification; the app swiped away while Ai answers; the app ended by the system and opened again; and a crash told at the next start.

Walked on GitHub are 8, 9, 11, 13, 15 and 16 (rust-android-day.yml); 10 and 12 by nobody, and 14 by walk.sh and day.py.

What could not be looked at on a version is said as not tried, and is no yes: the walk ends red with it. The pictures are for a person to look at, the Kotlin
app's beside them where it is given. Everything in the app is made up, as day.py's is.
"""

import argparse
import base64
import html
import os
import re
import subprocess
import sys
import threading
import time

import day
from day import Gone

ANSWERS = 40  # seconds the made-up model takes: long enough to answer Android's question and put the app away
DRAFTS = "ai/run/drafts.json"
NOTICES = "android.permission.POST_NOTIFICATIONS"
PAGES = ("builder", "decks", "siding", "format", "prep", "present", "duel", "world", "shootout", "mapper", "settings")
# Two halves of colour, made up and written by nobody's camera: a kind, the Android that reads it for certain, and its file.
KINDS = (
    ("gif", 26, "64x48", (
        "R0lGODdhQAAwAIEAAMh4KBQ8oAAAAAAAACwAAAAAQAAwAEAItAABCBxIsKDBgwQDKFzIsKHDhwwRSpxYEKLFiw0papSIsaPFjSArehwZMaRJkigDmDyZcu"
        "TKkC1dvtwY0+NMmjUx3tSYU+fOiT0v/gQaFOJQjkUfHkWYVOlSg00dPoUateTUgVWtXgWQdeFWrF1VfuUadizZrmbDiv2qNm3ZsW3hvmU7d2tcumjl5sWb"
        "1e1eu3Wv3gX8V3DgqYMNF0Z8+GlixosdN176WHJkypOPVsZ8WXPYgAA7"
    )),
    # Of whole tiles: Android 9 reads one of 64 by 48 as the 64 by 64 it is padded to, and a square says nothing of how it was held.
    ("heic", 30, "128x64", (
        "AAAAHGZ0eXBoZWljAAAAAG1pZjFoZWljbWlhZgAAAVZtZXRhAAAAAAAAACFoZGxyAAAAAAAAAABwaWN0AAAAAAAAAAAAAAAAAAAAACJpbG9jAAAAAERAAAEAAQ"
        "AAAAABegABAAAAAAAAADAAAAAjaWluZgAAAAAAAQAAABVpbmZlAgAAAAABAABodmMxAAAAAA5waXRtAAAAAAABAAAA1mlwcnAAAAC3aXBjbwAAAHhodmNDAQNw"
        "AAAAkAAAAAAAHvAA/P34+AAADwNgAAEAGEABDAH//wNwAAADAJAAAAMAAAMAHroCQGEAAQArQgEBA3AAAAMAkAAAAwAAAwAeoBAgQWW6kkprm4CGgwIAAAMAMg"
        "AAAwACEGIAAQAHRAHBcrAiQAAAABNjb2xybmNseAABAA0ABoAAAAAUaXNwZQAAAAAAAACAAAAAQAAAABBwaXhpAAAAAAMICAgAAAAXaXBtYQAAAAAAAAABAAEE"
        "gQIDBAAAADhtZGF0AAAALCgBrxOA5TPAn//0OqK/7pXV/zuArVD0VzBVvyGXv/zwARfrgq9s3ET4SNSz"
    )),
    ("avif", 34, "64x48", (
        "AAAAIGZ0eXBhdmlmAAAAAGF2aWZtaWYxbWlhZk1BMUIAAADrbWV0YQAAAAAAAAAhaGRscgAAAAAAAAAAcGljdAAAAAAAAAAAAAAAAAAAAAAOcGl0bQAAAA"
        "AAAQAAAB5pbG9jAAAAAEQAAAEAAQAAAAEAAAETAAAANgAAAChpaW5mAAAAAAABAAAAGmluZmUCAAAAAAEAAGF2MDFDb2xvcgAAAABqaXBycAAAAEtpcGNv"
        "AAAAFGlzcGUAAAAAAAAAQAAAADAAAAAQcGl4aQAAAAADCAgIAAAADGF2MUOBAAwAAAAAE2NvbHJuY2x4AAEADQAGgAAAABdpcG1hAAAAAAAAAAEAAQQBAo"
        "MEAAAAPm1kYXQSAAoJGBV/vaICGg0IMicax4eF4cwwwwKAAADPyinHg9W8LoJRStOmQC9NQoqF0P3z00f0gKA="
    )),
    # The same picture by a phone held upright: its file says that it is to be turned.
    ("heic-upright", 30, "64x128", (
        "AAAAHGZ0eXBoZWljAAAAAG1pZjFoZWljbWlhZgAAAaFtZXRhAAAAAAAAACFoZGxyAAAAAAAAAABwaWN0AAAAAAAAAAAAAAAAAAAAADRpbG9jAAAAAERAAAIAAQ"
        "AAAAABxQABAAAAAAAAADAAAgAAAAAB9QABAAAAAAAAACQAAAA4aWluZgAAAAAAAgAAABVpbmZlAgAAAAABAABodmMxAAAAABVpbmZlAgAAAQACAABFeGlmAAAA"
        "AA5waXRtAAAAAAABAAAA4GlwcnAAAADAaXBjbwAAAHhodmNDAQNwAAAAkAAAAAAAHvAA/P34+AAADwNgAAEAGEABDAH//wNwAAADAJAAAAMAAAMAHroCQGEAAQ"
        "ArQgEBA3AAAAMAkAAAAwAAAwAeoBAgQWW6kkprm4CGgwIAAAMAMgAAAwACEGIAAQAHRAHBcrAiQAAAABNjb2xybmNseAABAA0ABoAAAAAUaXNwZQAAAAAAAACA"
        "AAAAQAAAABBwaXhpAAAAAAMICAgAAAAJaXJvdAMAAAAYaXBtYQAAAAAAAAABAAEFgQIDBIUAAAAaaXJlZgAAAAAAAAAOY2RzYwACAAEAAQAAAFxtZGF0AAAALC"
        "gBrxOA5TPAn//0OqK/7pXV/zuArVD0VzBVvyGXv/zwARfrgq9s3ET4SNSzAAAABkV4aWYAAE1NACoAAAAIAAEBEgADAAAAAQAGAAAAAAAA"
    )),
)


class Device(day.Emulator):
    """The emulator, with what only this walk asks of it."""

    tags = [*day.Emulator.tags, "NeueIme", "NeueTakes"]

    def __init__(self, out, apk):
        self.keyboard, self.at = 0, (0, 0)
        self.all = None
        super().__init__(out, apk)

    def made_ready(self, out, apk):
        super().made_ready(out, apk)
        # Everything the phone logs, as it is said: an emulator that ends has no log left to ask for.
        self.keeps()
        threading.Thread(target=self.keeps_on, daemon=True).start()
        self.api = int(self.shell("getprop ro.build.version.sdk"))
        self.shell(f"pm clear-permission-flags {self.pkg} android.permission.CAMERA user-set user-fixed")
        self.shell(f"pm grant {self.pkg} android.permission.CAMERA")
        if self.api >= 33:
            self.shell(f"pm revoke {self.pkg} {NOTICES}; pm clear-permission-flags {self.pkg} {NOTICES} user-set user-fixed")

    def heard(self, tag, words):
        super().heard(tag, words)
        ends = re.search(r" ends: form .* page \d+x\d+ at (-?\d+),(-?\d+); keyboard (\d+);", words) if tag == "NeueLayout" else None
        if ends:
            self.at, self.keyboard = (int(ends[1]), int(ends[2])), int(ends[3])

    def keeps(self, *since):
        with open(os.path.join(self.out, "logcat-live.txt"), "ab") as to:
            self.all = subprocess.Popen(["adb", "logcat", *since, "-b", "main,system,crash", "-v", "threadtime"], stdout=to,
                                        stderr=subprocess.STDOUT)

    def keeps_on(self):
        while not self.done:
            time.sleep(1)
            if self.all.poll() is not None and not self.done:
                self.keeps("-T", "1")

    def named(self, name, seconds=25):
        # A new emulator is slow over its first dialog and its first duel.
        return super().named(name, seconds)

    def front(self):
        # `am start -W` never comes back on Android 8 where the app was running already.
        since, anew = self.mark(), not self.pid()
        self.shell(f"am start -n {self.activity}")
        self.comes(self.in_front, 20)
        # A process begun anew says its page with the first frame, and Android hands its window no finger until it is focused: it dropped the
        # press on Guide 0.7 s before that (run 53125599294, the tablet).
        if anew and not self.says("NeueLife", "focus gained", since, 30):
            print("after 30 s Android has given the app's new window no presses", flush=True)

    def more(self, name):
        # A tablet has every page in its index.
        if f"shell:go:{name}" in self.page()["boxes"]:
            self.tap(f"shell:go:{name}")
        else:
            super().more(name)

    def words(self):
        """What the screen says to a reader of it: words, what kind of thing, and where."""
        self.shell("rm -f /sdcard/versions.xml; uiautomator dump /sdcard/versions.xml > /dev/null 2>&1")
        said = self.shell("cat /sdcard/versions.xml 2> /dev/null")
        found = []
        for node in re.findall(r"<node [^>]*>", said):
            text, kind = re.search(r' text="([^"]*)"', node), re.search(r' class="([^"]*)"', node)
            at = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
            if text and kind and at:
                l, t, r, b = map(int, at.groups())
                found.append((text[1], kind[1], ((l + r) // 2, (t + b) // 2)))
        return found

    def read_aloud(self):
        """What a reader of the screen is told of this app's page: its words, one a thing."""
        return [words for words, _ in self.told()]

    def told(self):
        """The same, each with its middle."""
        self.shell("rm -f /sdcard/versions.xml; uiautomator dump /sdcard/versions.xml > /dev/null 2>&1")
        said = self.shell("cat /sdcard/versions.xml 2> /dev/null")
        told = []
        for node in re.findall(r"<node [^>]*>", said):
            words = re.findall(r' (?:text|content-desc)="([^"]+)"', node)[:1]
            at = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
            if f'package="{self.pkg}"' in node and words and at:
                l, t, r, b = map(int, at.groups())
                told.append((html.unescape(words[0]), ((l + r) // 2, (t + b) // 2)))
        return told

    def unwritten(self, path):
        self.shell(f"run-as {self.pkg} rm -f files/neue-rs-preview/{path}")

    def top(self):
        """The activity the person looks at. Android 10 and later call it by another word than those before."""
        said = self.shell("dumpsys activity activities")
        found = [line.strip() for line in said.splitlines() if re.search(r"topResumedActivity|mResumedActivity", line)]
        return found[0] if found else ""

    def in_front(self):
        return self.pkg in self.top()

    def looked_at(self):
        """Whether the app's window has the keys and the fingers. Under the recent apps of Android 13 its activity is still the resumed one."""
        return self.pkg in self.shell("dumpsys window | grep mCurrentFocus")

    def tap(self, name, then=1.2):
        # The page the app last said of itself stands when another window lies over it, and the finger would be that window's (Android 16's
        # tablet, run 52994907657: the system's own first windows and its dock had every press meant for Ai).
        if not self.comes(self.looked_at, 6):
            print(f"another window than the app's was in front as {name} was to be pressed", flush=True)
            self.shell("input keyevent KEYCODE_HOME")
            time.sleep(2)
            self.front()
            self.tells_no_more()
            if not self.comes(self.looked_at, 15):
                raise Gone(f"another window than the app's is in front as {name} is to be pressed")
        super().tap(name, then)

    def tells_no_more(self):
        """A tip of the system's own over the app, as a new tablet's of its taskbar, sent away by its own word."""
        for _ in range(3):
            done = next((at for text, kind, at in self.words() if kind.endswith("Button") and text in ("Done", "Got it", "Skip")), None)
            if not done:
                return
            self.press(*done)
            time.sleep(2)

    def left(self):
        """Whether another app is what the person looks at. No answer from Android is no yes."""
        top = self.top()
        return bool(top) and self.pkg not in top

    def answers(self):
        """Whether the phone still answers, and what the app says is still read."""
        return self.there() and self.cat.poll() is None and self.all.poll() is None

    def there(self):
        """Whether the phone itself still answers."""
        return self.adb("get-state").strip() == "device"

    def colours(self, name):
        """How many colours Android shows where `name` stands: a page of paper alone has one."""
        l, t, r, b = self.named(name)
        raw = self.screencap()
        wide, tall = int.from_bytes(raw[:4], "little"), int.from_bytes(raw[4:8], "little")
        head = len(raw) - wide * tall * 4
        return len({raw[at:at + 3] for y in range(t, min(b, tall)) for at in range(head + (y * wide + l) * 4, head + (y * wide + r) * 4, 4)})

    def keyboards_top(self):
        """Where Android itself has the keyboard begin; None where it does not say."""
        said = self.shell("dumpsys window displays") + self.shell("dumpsys window")
        at = re.search(r"InsetsSource.*type=(?:ITYPE_IME|ime)\b.*?frame=\[-?\d+,(\d+)\]\[\d+,\d+\].*visible=true", said)
        if not at and "InsetsSource" not in said:
            # Before Android 11: what is left for a page over the keyboard.
            at = re.search(r"mContent=[(\[]\d+,\d+[)\]]-?[(\[]\d+,(\d+)[)\]]", said)
        return int(at[1]) if at else None

    def ends_early(self):
        # What is left of the phone may not answer, and the last line is still owed.
        try:
            super().ends_early()
        except (OSError, subprocess.TimeoutExpired) as why:
            print(f"nothing more to keep: {why}", flush=True)

    def without_a_network(self, does):
        """`does` with no network, or not at all: with one the Kotlin app fetches every card there is, and its pictures are public."""
        cut = os.path.join(day.HERE, "..", "..", "..", "tools", "android", "no-network.sh")
        done = subprocess.run([cut], capture_output=True, text=True)
        try:
            if done.returncode:
                raise Gone(done.stderr.strip()[-200:] or "the network was not cut")
            does()
        finally:
            subprocess.run([cut, "back"], capture_output=True)

    def comes(self, asks, seconds):
        """Whether `asks` is so within so many seconds."""
        end = time.time() + seconds
        while time.time() < end:
            if asks():
                return True
            time.sleep(1)
        return False

    def screen(self):
        """The display as it is turned now."""
        raw = self.screencap()
        return int.from_bytes(raw[:4], "little"), int.from_bytes(raw[4:8], "little")

    def bars(self, name):
        """Where the system's bars leave off, as left, top, right and bottom of what is free; None unless both bars were found."""
        said = self.shell("dumpsys window displays") + self.shell("dumpsys window")
        with open(os.path.join(self.out, f"bars-{name}.txt"), "w", encoding="utf-8") as to:
            to.write(said)
        wide, tall = self.screen()
        left, top, right, bottom = 0, 0, wide, tall
        found = set()
        # Android 11 and later: each bar a source of insets, with its frame.
        kinds = r"type=(?:ITYPE_)?(STATUS_BAR|statusBars|NAVIGATION_BAR|navigationBars|(?:\w+_)?DISPLAY_CUTOUT|displayCutout)\b"
        for line in said.splitlines():
            bar = re.search(r"InsetsSource.*" + kinds + r".*?frame=\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\].*visible=true", line)
            if not bar:
                continue
            l, t, r, b = map(int, bar.groups()[1:])
            if r <= l or b <= t:
                continue
            found.add(re.sub(r"[^a-z]", "", bar[1].lower())[:6])
            if r - l >= wide and t == 0:
                top = max(top, b)
            elif r - l >= wide and b == tall:
                bottom = min(bottom, t)
            elif b - t >= tall and l == 0:
                left = max(left, r)
            elif b - t >= tall and r == wide:
                right = min(right, l)
        if found:
            return (left, top, right, bottom) if {"status", "naviga"} <= found else None
        # Before it: what is left of the display once the bars stand.
        stable = re.search(r"mStable=(?:Rect)?[(\[]?(-?\d+), ?(-?\d+)(?: - |\]\[|\)-\()(-?\d+), ?(-?\d+)", said)
        return tuple(map(int, stable.groups())) if stable else None

    def button(self, *ids):
        """The middle of the first of the system's buttons `ids` on the screen."""
        self.shell("rm -f /sdcard/versions.xml; uiautomator dump /sdcard/versions.xml > /dev/null 2>&1")
        said = self.shell("cat /sdcard/versions.xml 2> /dev/null")
        for name in ids:
            at = re.search(r'resource-id="[^"]*:id/' + name + r'"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', said)
            if at:
                l, t, r, b = map(int, at.groups())
                return (l + r) // 2, (t + b) // 2
        return None


class StandIn(day.StandIn):
    """The app on this computer, which has no soft keyboard, asked as a device is."""

    keyboard = 0

    def told(self):
        told = []
        for node in self.does("words").split("\x1e"):
            _, at, words = node.split("\x1f")
            l, t, r, b = map(int, at.split(","))
            told.append((words, ((l + r) // 2, (t + b) // 2)))
        return told

    def read_aloud(self):
        return [words for words, _ in self.told()]

    def unwritten(self, path):
        try:
            os.remove(os.path.join(self.folder, "data", path))
        except FileNotFoundError:
            pass

    def comes(self, asks, seconds):
        """Its clock is moved by the walk alone."""
        for _ in range(seconds):
            if asks():
                return True
            self.wait(1)
        return False


class Versions(day.Day):
    """One version of Android, a step at a time."""

    def __init__(self, phone, out, here, kotlin):
        super().__init__(phone, out, 1, here)
        self.kotlin, self.untried, self.known, self.short = kotlin, 0, 0, []
        self.api = 0 if here else phone.api

    def comes_home(self):
        # On a tablet Ai's panel stands beside the page, and Back is not its to take: its badge puts it away.
        if not self.phone.in_front():
            self.phone.front()
            self.phone.wait(3)
        page = self.phone.page()
        if "ai:name" in page["boxes"] and not page["form"].startswith("phone"):
            self.phone.tap("ai:badge", 2)
        super().comes_home()

    def skip(self, words):
        self.untried += 1
        self.note(f"- not tried: {words}")

    def knows(self, words):
        """Something not tried, or not right, whose cause is known and is none that a walk can mend: said and counted, and not red."""
        self.known += 1
        self.note(f"- known: {words}")

    def step(self, name, does):
        def told():
            try:
                does()
            except Exception:
                self.short.append(name)
                raise
        super().step(name, told)

    def between(self, when):
        """The page fills what the system's bars leave free, and touches none of them."""
        if self.here:
            return
        phone = self.phone
        bars = phone.bars(when.replace(" ", "-"))
        if bars is None:
            words = f"{when}: where the bars stand, which this Android did not say of both"
            if phone.api >= 30:
                # These do say it, in words that are known.
                self.held(False, words)
            else:
                self.skip(words)
            return
        left, top, right, bottom = bars
        wide, tall = phone.page()["size"]
        x, y = phone.at
        clear = (x, y, x + wide, y + tall) == bars
        self.held(clear, f"{when}: the page is {x},{y} to {x + wide},{y + tall}, and the bars leave {left},{top} to {right},{bottom}")

    def opens(self):
        phone = self.phone
        self.held(phone.stands("card:main:0", 60), "opened on the made-up scene")
        if not self.here:
            gl = next((words for tag, words in list(phone.said) if tag == "NeueSurface" and "GL made" in words), "")
            self.held(bool(gl), f"the surface: {gl or 'no GL was made'}")
            # An app of the image's own that did not answer as it started has Android's question over ours (run 53095724086).
            for other in re.findall(r"Application Not Responding: ([\w.]+)", phone.shell("dumpsys window windows")):
                if other != phone.pkg:
                    phone.shell(f"am force-stop {other}")
                    phone.wait(2)
            self.held(phone.paper() == "#ffffff", f"Android shows its paper as {phone.paper()}")
            colours = phone.colours("card:main:0")
            self.held(colours >= 500, f"Android shows a card where the app says it is: {colours} colours")
        phone.wait(3)
        phone.picture("1-builder")
        self.between("upright" if phone.page()["form"].startswith("phone") else "a tablet")

    def shows(self):
        """A card opened large: a tap on a phone, a finger held on a tablet."""
        phone = self.phone
        l, t, r, b = phone.named("card:pool:0")
        x, y = (l + r) // 2, (t + b) // 2
        if phone.page()["form"].startswith("phone"):
            phone.press(x, y)
        else:
            phone.swipe(x, y, x, y, 900)
        # A new emulator drew the frame after the tap for a second and a half (run 51882550203), and the card opens after it.
        if not phone.comes(lambda: phone.page()["viewing"] not in ("nothing", ""), 12):
            raise Gone("the pool's card did not open large")
        phone.wait(1)

    def takes_out(self):
        """A card out of the deck: what brings it back is Undo, which only the app that goes on running knows."""
        phone = self.phone
        for _ in range(3):
            l, t, r, b = phone.named("card:main:0")
            phone.double((l + r) // 2, (t + b) // 2)
            phone.wait(2)
            if phone.page()["total"] == self.cards - 1:
                break
            # Two taps too far apart for one double-tap opened it, or chose it on a tablet: the emulator's doing.
            if phone.page()["viewing"] != "nothing":
                phone.back()
                phone.wait(1)
        if phone.page()["total"] != self.cards - 1:
            raise Gone(f"no card was taken out: the deck holds {phone.page()['total']} cards, and held {self.cards}")

    def undoes(self, when):
        phone = self.phone
        less = phone.page()["total"]
        if "action:undo" in phone.page()["boxes"]:
            phone.tap("action:undo", 2)
        else:
            phone.more("undo")
            phone.wait(2)
        back = phone.page()["total"]
        self.held(less == self.cards - 1 and back == self.cards, f"{when} it holds {less} cards, and Undo makes them {back}")

    def backs(self, how, does):
        """Back closes what is open and the app stays; with nothing open it is the system's, and the app is left as it was."""
        phone = self.phone
        self.comes_home()
        self.shows()
        if how == "the key":
            phone.picture("2-a-card")
        does()
        phone.wait(2)
        closed, stays = phone.page()["viewing"] == "nothing", phone.in_front()
        self.held(closed and stays, f"Back by {how}: the card is {'closed' if closed else 'open still'}, and the app "
                  + ("stays" if stays else "is gone from the screen"))
        if not stays:
            phone.front()
            phone.wait(4)
            return
        self.takes_out()
        if self.here:
            self.undoes("a card taken out,")
            return
        was, since = phone.pid(), phone.mark()
        does()
        left = phone.comes(phone.left, 6)
        now = phone.pid()
        self.held(left and bool(was) and now == was, f"Back by {how} with nothing open {'leaves the app' if left else 'does nothing'}"
                  + ("" if now == was else f", and its process was {was or 'none'} and is {now or 'none'}"))
        if left:
            kept = not phone.says("NeueLife", "destroyed", since, 3)
            self.held(kept, "the app is kept behind as it was" if kept else "the activity ended with it: Undo, the place and Ai's answer are gone")
        phone.front()
        phone.named("card:main:0")
        phone.wait(2)
        self.undoes("opened again")
        self.comes_home()

    def one_at_a_time(self, how, does):
        """Two things open, and each Back closes one of them: the new duel's dialog over the Duel page, then the page."""
        phone = self.phone
        self.comes_home()
        phone.more("duel")
        phone.wait(2)
        phone.tap("duel:bar:new", 2)
        phone.named("duel:setup:deal")
        for closed, left in (("the dialog", "duel:bar:new"), ("the page", "card:main:0")):
            since = phone.mark()
            does()
            phone.wait(3)
            names = phone.page()["boxes"]
            right = left in names and "duel:setup:deal" not in names and phone.in_front()
            if not self.here:
                with phone.lock:
                    told = [words for tag, words in phone.said[since:] if tag == "NeueBack"]
                right = right and len(told) == 1
            self.held(right, f"one Back by {how} closes {closed} alone" + ("" if self.here else f" (the app heard {len(told)}: {'; '.join(told)[:120]})"))
        self.comes_home()

    def swiped(self):
        """Back as a finger does it, from the edge of the screen."""
        phone = self.phone
        if self.here:
            return
        if phone.api < 29:
            self.note(f"- Android API {phone.api} has no Back by a swipe")
            return
        way = "com.android.internal.systemui.navbar.gestural"
        phone.shell(f"cmd overlay enable-exclusive --category {way}")
        try:
            self.swiped_there(way)
        finally:
            phone.shell("cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.threebutton")
            phone.wait(5)

    def swiped_there(self, way):
        phone = self.phone
        phone.wait(6)
        if f"[x] {way}" not in phone.shell("cmd overlay list"):
            self.skip("Back by a swipe: this image does not turn its gestures on")
            return
        phone.picture("3-gestures")
        self.between("with gestures")
        tall = phone.screen()[1]
        swipe = lambda: phone.swipe(1, tall // 2, 500, tall // 2, 180)
        self.backs("a swipe", swipe)
        self.one_at_a_time("a swipe", swipe)

    def writes(self):
        """A field low on a page: the keyboard comes up under it, and what is typed is there once the app is out of sight."""
        phone = self.phone
        self.comes_home()
        phone.tap("shell:go:prep", 2)
        phone.tap("prep:new", 2)
        phone.tap("prep:in:name")
        phone.types("lantern")
        phone.wait(1)
        self.event.append("lantern")
        phone.back()
        phone.wait(2)
        alone = phone.stands("prep:in:name", 5)
        self.held(alone, "Back puts the keyboard away " + ("alone" if alone else "and the page under it too"))
        if not alone:
            return
        x = sum(phone.named("prep:in:name")[::2]) // 2
        y, tall = (0, 0) if self.here else phone.at, phone.page()["size"][1]
        top = y[1]
        for _ in range(12):
            at = phone.page()["boxes"].get("prep:in:check-in")
            if at and at[3] - at[1] >= 60:
                break
            phone.swipe(x, top + tall * 3 // 4, x, top + tall // 2, 600)
            phone.wait(1)
        phone.still("prep:in:check-in")
        phone.tap("prep:in:check-in", 2)
        if not self.here:
            up = phone.comes(lambda: phone.keyboard > 0, 15)
            phone.wait(1.5)
            foot, edge = phone.named("prep:in:check-in")[3], phone.at[1] + phone.page()["size"][1] - phone.keyboard
            self.held(up and foot <= edge, f"the field ends at {foot}, and the keyboard, {phone.keyboard} high, begins at {edge}")
            top = phone.keyboards_top()
            if top is None:
                self.skip("where Android itself has the keyboard, which it did not say")
            else:
                self.held(top == edge, f"Android itself has the keyboard begin at {top}")
        phone.types("nine")
        phone.wait(1)
        self.event.append("nine")
        phone.picture("4-over-the-keyboard")
        phone.back()
        phone.wait(1.5)
        if not self.here:
            self.held(phone.keyboard == 0 and phone.in_front(), "Back puts the keyboard away, and the app stays")
        self.comes_home()

    def clear_of_the_keyboard(self, name, picture):
        """The field `name`, just tapped: enough of it to read its words stands above the soft keyboard."""
        phone = self.phone
        if self.here:
            return
        up = phone.comes(lambda: phone.keyboard > 0, 15)
        phone.wait(1.5)
        # As much of it as is seen: a field a list cuts is as short as what is left.
        _, top, _, foot = phone.page()["boxes"].get(name, (0, 0, 0, 0))
        edge = phone.at[1] + phone.page()["size"][1] - phone.keyboard
        self.held(up and foot <= edge and foot - top >= 60, f"{name} is seen from {top} to {foot}, and the keyboard, {phone.keyboard} high, begins at {edge}")
        phone.picture(picture)

    def writes_on_the_builder(self, how):
        """A number of the filters and a group's name, seen as they are typed, and the deck's cards where they were (B1298)."""
        phone = self.phone
        self.comes_home()
        low = "pool:filter:atk:low"
        phone.tap("pool:filters", 2)
        if phone.stands("dock:FULL", 1):
            # Beside the deck the filters have a line or two, which a finger draws by a few pixels at a time.
            phone.tap("dock:FULL", 2)
        lists = ("scroll:pool-filters", "scroll:pool-head")
        for _ in range(40):
            boxes = phone.page()["boxes"]
            at = boxes.get(low)
            if at and at[3] - at[1] >= 60:
                break
            l, t, r, b = next((boxes[name] for name in lists if name in boxes), None) or phone.named(lists[0])
            phone.swipe(l + 8, b - (b - t) // 6, l + 8, t + (b - t) // 6)
            phone.wait(0.4)
        phone.still(low)
        phone.tap(low, 2)
        self.clear_of_the_keyboard(low, f"4-a-number-{how}")
        # More than any card has: what was typed is known by the pool that it empties.
        phone.types("9999")
        phone.wait(1.5)
        if not self.here:
            phone.back()
            phone.wait(1.5)
        self.held(phone.stands(low, 5) and not phone.stands("card:pool:0", 1), "the number is typed, Back leaves the filters open, and no card is as strong")
        phone.tap(low, 2)
        phone.erases(4)
        phone.wait(1)
        phone.back()
        phone.wait(1.5)
        for _ in range(40):
            # Lying down the pool's own lines scroll with the filters, and went with them.
            at = phone.page()["boxes"].get("pool:filters")
            if at and at[3] - at[1] >= 60:
                break
            l, t, r, b = phone.named("scroll:pool-head")
            phone.swipe(l + 8, t + (b - t) // 6, l + 8, b - (b - t) // 6)
            phone.wait(0.4)
        phone.still("pool:filters")
        phone.tap("pool:filters", 2)
        self.held(phone.stands("card:pool:0", 5), "the number taken out, the pool has its cards")
        if phone.stands("dock:HALF", 1):
            phone.tap("dock:HALF", 2)
        phone.tap("deck:groups", 2)
        phone.drawn_to("groups:new", "scroll:column-groups")
        phone.tap("groups:new", 2)
        phone.still("draft:name")
        page, stood = phone.page(), phone.named("card:main:0")
        phone.tap("draft:name", 2)
        self.clear_of_the_keyboard("draft:name", f"4-a-group-{how}")
        wide, tall = page["size"]
        if page["form"] != "phone upright" or tall >= 2 * wide:
            # On a short phone the page's tabs go as a field is typed in, and the deck takes their room, as Kotlin's does.
            self.held(phone.named("card:main:0") == stood, "no card of the deck moves as the keyboard comes")
        phone.types("lamp")
        phone.wait(1)
        phone.back()
        phone.wait(1.5)
        self.held(phone.stands("draft:name", 5), "Back leaves the group that is being drawn up")
        phone.tap("draft:cancel", 2)
        phone.tap("deck:groups", 2)
        self.comes_home()

    def writes_a_life_total(self, how):
        """A seat's life points, typed over the table of the duel in play (B1298)."""
        phone = self.phone
        self.comes_home()
        phone.more("duel")
        phone.named("duel:table")
        phone.tap("duel:score:0", 2)
        phone.tap("duel:lp:field", 2)
        self.clear_of_the_keyboard("duel:lp:field", f"4-a-life-total-{how}")
        phone.types("-1000")
        phone.wait(1)
        phone.enter()
        phone.wait(2)
        # It closes on a change it can make, and on no other.
        boxes = phone.page()["boxes"]
        self.held("duel:lp:field" not in boxes and "duel:table" in boxes, "the change is made, and the table stands")
        if not self.here:
            self.held(phone.keyboard == 0, "the keyboard has gone with the field")
        self.comes_home()

    def looks(self):
        """Settings, and the duel's dialog, for their pictures."""
        phone = self.phone
        self.comes_home()
        phone.tap("shell:go:settings", 3)
        phone.picture("5-settings")
        self.comes_home()
        phone.more("duel")
        phone.wait(2)
        phone.tap("duel:bar:new", 2)
        phone.named("duel:setup:deal")
        phone.picture("6-a-dialog")
        phone.back()
        phone.wait(1.5)
        self.held(not phone.stands("duel:setup:deal", 1) and phone.stands("duel:bar:new", 5), "Back closes the dialog, and the Duel page stands")
        self.comes_home()
        self.duels(1)

    def goes(self, name):
        """The page `name` by the index where it stands there, else by More."""
        phone, tab = self.phone, f"shell:go:{name}"
        boxes = phone.page()["boxes"]
        if tab not in boxes:
            phone.more(name)
            return
        phone.tap(tab)

    def every_page(self, lying, letters):
        """Every page with nothing done on it, at its top and drawn up: a picture of each, and what stands past the page's sides."""
        phone = self.phone
        way = "lying" if lying else "upright"
        for name in PAGES:
            self.comes_home()
            self.goes(name)
            phone.wait(1.5)
            page = phone.page()
            wide, tall = page["size"]
            # The boxes are where they stand on the screen, and the page begins after a camera's hole or a bar.
            x, y = (0, 0) if self.here else phone.at
            phone.picture(f"p-{way}-{letters}-{name}")
            past = sorted(n for n, (l, t, right, b) in page["boxes"].items() if right > l and b > t and (l < x or right > x + wide))
            self.note(f"- {name}, {way} at {letters} %: {len(page['boxes'])} boxes" + (f"; past its sides {' '.join(past)[:300]}" if past else ""))
            for _ in range(3):
                phone.swipe(x + wide * 3 // 5, y + tall * 3 // 4, x + wide * 3 // 5, y + tall // 4)
            phone.wait(1.2)
            phone.picture(f"p-{way}-{letters}-{name}-down")
            self.held(phone.in_front(), f"{name}, {way} at {letters} %, is still in front")

    def rotated(self, wanted):
        """Rotate goes round three ways, one of which follows the phone: pressed until it stands as it is `wanted`."""
        self.comes_home()
        for _ in range(3):
            if self.phone.page()["form"] == wanted:
                break
            self.phone.more("rotate")
            self.phone.wait(5)
        form = self.phone.page()["form"]
        self.held(form == wanted, f"Rotate made it a {form}")

    def pages(self):
        """Every page upright and lying down, with letters of their own size and twice it, as Android's own setting makes them."""
        phone = self.phone
        turns = phone.page()["form"].startswith("phone")
        try:
            for lying in (False, True) if turns else (False,):
                if lying:
                    self.rotated("phone lying down")
                for letters in (100,) if self.here else (100, 200):
                    if not self.here:
                        phone.shell(f"settings put system font_scale {letters / 100}")
                        phone.wait(4)
                    self.step(f"every page {'lying' if lying else 'upright'} at {letters} %",
                              lambda lying=lying, letters=letters: self.every_page(lying, letters))
        finally:
            if not self.here:
                phone.shell("settings put system font_scale 1.0")
                phone.wait(4)
        if turns:
            self.rotated("phone upright")

    def lies(self):
        """The app laid down by its own Rotate, the page between the bars and beside the camera's hole, and let go again."""
        phone = self.phone
        if not phone.page()["form"].startswith("phone"):
            self.note("- a tablet is not laid down by Rotate")
            return
        self.comes_home()
        phone.more("rotate")
        phone.wait(5)
        form = phone.page()["form"]
        self.held(form == "phone lying down", f"Rotate laid it down: it is a {form}")
        phone.picture("7-lying-down")
        self.between("lying down")
        self.step("the keyboard over the builder, lying down", lambda: self.writes_on_the_builder("lying"))
        self.step("a life total, lying down", lambda: self.writes_a_life_total("lying"))
        phone.more("rotate")
        phone.wait(5)
        form = phone.page()["form"]
        self.held(form == "phone upright", f"and up again: it is a {form}")

    def picks(self):
        """The system's own picker, for a file and for a picture, and Back out of it."""
        phone = self.phone
        for entry in ("file", "picture"):
            self.comes_home()
            since = phone.mark()
            if phone.stands("action:import", 1):
                phone.tap("action:import", 2)
            else:
                phone.more("import")
                phone.wait(2)
            phone.tap(f"menu:import:{entry}", 2)
            shown = phone.comes(lambda: re.search("documentsui|photopicker", phone.top()), 15)
            self.held(shown, f"the picker for a {entry}: {phone.top()[:120]}")
            phone.picture(f"8-picker-{entry}")
            phone.back()
            self.held(phone.says("NeueAsk", rf"{'document' if entry == 'file' else 'picture'}: put away, nothing read", since, 15) and phone.comes(phone.in_front, 5),
                      f"put away, the app is back with no {entry}")

    def scans(self):
        """The scanner's camera, and Back out of it."""
        phone = self.phone
        if phone.api == 28:
            # Known, and why: so it is said by name and takes nothing from the rest. The emulator is started with no camera there.
            self.knows("not tried: the scanner on Android 9: this emulator ends as its camera opens (runs 51865970254 and 51870876053)")
            return
        self.comes_home()
        since = phone.mark()
        if phone.stands("action:import", 1):
            phone.tap("action:import", 2)
        else:
            phone.more("import")
            phone.wait(2)
        phone.tap("menu:import:camera", 3)
        reads = phone.says("NeueScan", r"frame \d+ analysed", since, 40)
        if not reads and not phone.there():
            self.skip("the scanner: the emulator itself ended as its camera was opened")
            return
        self.held(reads, "the scanner reads the camera's pictures")
        phone.picture("9-scanner")
        phone.back()
        self.held(phone.says("NeueScan", "Back: the scanner closes with nothing read", since, 15) and phone.comes(phone.in_front, 5)
                  and phone.stands("card:main:0", 10), "Back closes the scanner, and the builder stands")

    def works(self):
        """Ai asked, Android's question for notifications answered, the app put away, and the answer told of."""
        phone = self.phone
        self.comes_home()
        phone.tap("ai:badge", 2)
        phone.tap("ai:box")
        phone.types("How many lanterns")
        phone.wait(1)
        since = phone.mark()
        phone.tap("ai:send", 2)
        self.asked.append("How many lanterns")
        if phone.api >= 33:
            # It may come later than two seconds after, on an emulator slow over its first question.
            allow = next(filter(None, (phone.button("permission_allow_button") for _ in range(5))), None)
            phone.picture("10-notifications-asked")
            self.held(bool(allow), "the first work of Ai's asks for notifications" if allow else "Android did not ask for notifications")
            if allow:
                for _ in range(3):
                    phone.press(*allow)
                    phone.wait(1)
                    # Asked still, the finger came before the question listened.
                    if not phone.button("permission_allow_button"):
                        break
        phone.home()
        phone.wait(5)
        services = phone.shell(f"dumpsys activity services {phone.pkg}")
        self.held("isForeground=true" in services, "a service holds it at work out of sight")
        self.held(not phone.says("NeueAi", "answered out of sight", since, 1), "it is not answered yet as it goes out of sight")
        self.held(phone.says("NeueAi", "answered out of sight", since, ANSWERS + 30), "the answer ends out of sight")
        phone.wait(2)
        notices = phone.shell("dumpsys notification --noredact")
        told = "Ai answered" in notices and "Three lanterns" in notices
        self.held(told, "a notification tells the answer" if told else "no notification tells the answer")
        phone.shell("cmd statusbar expand-notifications")
        phone.wait(3)
        phone.picture("11-the-notification")
        phone.shell("cmd statusbar collapse")
        phone.front()
        self.held(phone.stands("ai:answer:28", 25), "the answer is on the page")
        phone.wait(3)
        phone.picture("12-ai")
        if phone.page()["form"].startswith("phone"):
            # Beside a tablet's page the panel is not Back's to close, and Back would leave the app.
            phone.back()
            phone.wait(1)
        self.comes_home()

    def throws_out(self, n):
        """The `n`th try of a finger at the app's card in the recent apps; the last two by the launcher's own button, which does the same."""
        phone = self.phone
        wide, tall = phone.screen()
        x, low = wide * 3 // 4, tall * 2 // 3
        if n >= 6 or (phone.api < 28 and n >= 2):
            for _ in range(3):
                away = phone.button("dismiss_task", "clear_all", "clear_all_recents_button", "button_clear_all")
                if away:
                    self.note("- the app is taken out of the recent apps by the launcher's own button, no finger having done it")
                    phone.press(*away)
                    return
                # *Clear all* stands before the first card, a finger to the right away.
                phone.swipe(wide // 4, tall // 2, wide - 5, tall // 2, 400)
                phone.wait(2)
        elif phone.api < 28:
            phone.swipe(wide // 4, tall // 2, wide - 5, tall // 2, 200 if n == 0 else 600)
        elif n % 3 == 2:
            # A finger that carries the card up and lets go of it past the middle: the distance decides, whatever the speed.
            moves = [f"input motionevent MOVE {x} {low + (tall // 20 - low) * step // 8}" for step in range(1, 9)]
            phone.shell("; ".join([f"input motionevent DOWN {x} {low}", *moves, f"input motionevent UP {x} {tall // 20}"]))
        else:
            # Right of the middle: the launcher may come to rest beside *Clear all*, with the app's card half out at the right.
            # A quick flick over half the card sprang back three times on a slow emulator (run 52379543805), so it is long and unhurried.
            phone.swipe(x, low, x, tall // 20, 600)

    def swiped_away(self):
        """Swiped out of the recent apps by a finger while Ai answers, and opened again: what it had said so far is kept (B1300)."""
        phone = self.phone
        self.comes_home()
        phone.tap("ai:badge", 2)
        phone.tap("ai:box")
        words = "Count the lanterns once more and take your time"
        phone.types(words)
        phone.wait(1)
        since = phone.mark()
        phone.tap("ai:send", 2)
        self.asked.append(words)
        # Its first word is said at once, and the rest in five minutes.
        phone.wait(6)
        phone.picture("12b-answering")
        self.held("isForeground=true" in phone.shell(f"dumpsys activity services {phone.pkg}"), "a service holds it at work")
        was = phone.pid()
        phone.shell("input keyevent KEYCODE_APP_SWITCH")
        phone.wait(4)
        phone.picture("12c-recent-apps")
        for n in range(8):
            if n >= 3:
                # Straight from the app Android 13's recent apps took no finger, and kept the app the resumed one under them (run 52994907657):
                # from the home screen they are the launcher's own.
                phone.shell("input keyevent KEYCODE_HOME")
                phone.wait(3)
            if n >= 3 or (n and phone.looked_at()):
                # Android 16 shows a tip over its recent apps, and a finger may only put it away, or the app in front again (runs 52607196368
                # and 52617051331, where the third of three put away the tip).
                phone.shell("input keyevent KEYCODE_APP_SWITCH")
                phone.wait(4)
                phone.picture(f"12c-recent-apps-{n + 1}")
            self.throws_out(n)
            if phone.says("NeueLife", "android_main ends", since, 6):
                break
            phone.picture(f"12c-after-finger-{n + 1}")
        else:
            # The launcher of Android 15 answered no finger twice, its page whole before it (runs 53089868621 and 53095724086). What it asks of
            # Android when a card is swiped away is asked without it, and that is said.
            task = re.search(r"Task(?:Record)?\{\S+ #(\d+) [^\n]*A=(?:\d+:)?%s(?![\w.])" % re.escape(phone.pkg), phone.shell("dumpsys activity recents"))
            if task:
                phone.shell(f"am stack remove {task[1]}")
                self.note("- the launcher let no finger take the card away: Android is asked to take the app out of the recent apps, as the launcher asks")
            if not task or not phone.says("NeueLife", "android_main ends", since, 10):
                phone.shell("input keyevent KEYCODE_HOME")
                # Its answer goes on for minutes and holds the process, which the steps after this one have Android end.
                phone.shell(f"am force-stop {phone.pkg}")
                phone.front()
                phone.wait(4)
                raise Gone("neither the finger nor Android itself took the app out of the recent apps (12c-recent-apps.png, 12c-after-finger-1.png and on)")
        self.note(f"- its process, {was}, " + ("goes on without a window" if phone.pid() == was else "ended with it"))
        phone.wait(2)
        talk = next((talk for talk in self.sessions() if words in talk), "")
        self.held("Three \u2026" in talk, "what Ai had said so far is in the conversation" if talk else "the conversation itself is gone")
        since = phone.mark()
        phone.front()
        self.held(phone.stands("card:main:0", 40) and phone.page()["total"] == self.cards, f"opened again with {phone.page()['total']} cards")
        # Its page is laid out before Android gives the window its touches: one pressed in between is nobody's (run 52365141491).
        phone.says("NeueLife", "focus gained", since, 20)
        phone.wait(2)
        if not phone.stands("ai:box", 2):
            phone.tap("ai:badge", 2)
        phone.tap("ai:more")
        phone.tap("ai:directory:scope:2")
        phone.tap("ai:directory:row:0")
        phone.tap("ai:directory:open")
        phone.wait(2)
        self.held(any("Three \u2026" in told for told in phone.read_aloud()), "and it is on the page")
        phone.picture("12d-after-the-swipe")
        phone.back()
        phone.wait(1)
        self.comes_home()

    def returns(self):
        """Brought back from the home screen, the app is never seen black before it has drawn."""
        phone = self.phone
        self.comes_home()
        for n in range(3):
            phone.home()
            phone.wait(4)
            phone.shell(f"am start -n {phone.activity}")
            seen, end = [], time.time() + 4
            while time.time() < end:
                if phone.in_front():
                    seen.append(phone.paper())
            if phone.api < 28 and "#000000" in seen and seen[-1] == "#ffffff":
                # Android 8 shows the window before it has heard that a frame is drawn, and cannot be made to wait (B1184).
                self.knows("Android 8's own (B1184): brought back, it was black for a moment")
                continue
            self.held(bool(seen) and "#000000" not in seen and seen[-1] == "#ffffff", f"brought back, its paper was {', '.join(dict.fromkeys(seen)) or 'never looked at'}")
        phone.wait(1)

    def ends_and_opens(self):
        """What was done is in the app's files, and there again in a process of its own."""
        phone = self.phone
        self.comes_home()
        phone.home()
        self.away += 1
        phone.wait(4)
        self.kept("out of sight")
        was = phone.pid()
        self.held(phone.ended(), "the system ended the process out of sight")
        phone.front()
        phone.wait(3)
        stands, now = phone.stands("card:main:0", 40), phone.pid()
        self.held(stands and phone.page()["total"] == self.cards and bool(was) and bool(now) and now != was,
                  f"opened again with {phone.page()['total']} cards, by process {now or 'none'} after {was or 'none'}")
        phone.wait(2)
        phone.picture("15-opened-again")

    def lends(self):
        """The data folder as the system's Files is given it: what is there, how long and how old, read and never written, and no keys."""
        phone, home = self.phone, "files/neue-rs-preview"
        try:
            self.is_lent(home)
        finally:
            # However it went: none of it lies there for the steps after this one.
            phone.shell(f"run-as {phone.pkg} rm -rf {home}/ai/walk {home}/secrets/walk.txt {home}/ai/credentials.walk")

    def is_lent(self, home):
        phone, about, seconds = self.phone, "a made-up note\n", 1_700_000_000
        for path, words in (("ai/walk/two words.md", about), ("ai/walk/a.ydk", "#main\n"), ("secrets/walk.txt", "made up"), ("ai/credentials.walk", "made up")):
            phone.shell(f"run-as {phone.pkg} sh -c 'mkdir -p \"$(dirname \"{home}/{path}\")\"; printf %s \"$1\" > \"{home}/{path}\"' - '{words}'")
        # Keys that never came to be would be hidden well.
        for key in ("secrets/walk.txt", "ai/credentials.walk"):
            if phone.file(key) != b"made up":
                raise Gone(f"the made-up key {key} could not be written, so nothing can be said of keys")
        # One of another day than now: a time that is always now would pass for right.
        # Android 8's own touch takes no time said that way, and leaves the file as it is (run 53125917419): it is asked in the older one.
        deck_at = f"{home}/ai/walk/a.ydk"
        for how in ("touch -m -d 2023-11-14T22:13:20Z", "env TZ=UTC0 touch -m -t 202311142213.20"):
            phone.shell(f"run-as {phone.pkg} {how} '{deck_at}'")
            if phone.shell(f"run-as {phone.pkg} stat -c %Y '{deck_at}'").strip() == str(seconds):
                break
        else:
            raise Gone("a file could not be given another day's time, so nothing can be said of when one was changed")

        # The system's own alone may ask: a program that is not is refused, as the shell is here. Its root asks as the system's Files does.
        said = phone.shell(f"content query --uri content://{phone.pkg}.data/root")
        refused = "Permission Denial" in said and "root_id" not in said
        self.held(refused, "another program is refused the folder" if refused else f"another program is handed the folder: {said.strip()[:300]}")
        if phone.shell("su 0 id -u").strip() != "0":
            raise Gone("this image has no root to ask with, so nothing more can be said of what the system is given")

        def rows(of):
            said = phone.shell(f"su 0 content query --uri 'content://{phone.pkg}.data/{of}'")
            kinds = r"document_id=(.*?), _display_name=(.*?), mime_type=(.*?), _size=(\w+), last_modified=(\d+), flags=(\d+)"
            return said, {one[0]: one[1:] for one in re.findall(kinds, said)}

        root = phone.shell(f"su 0 content query --uri content://{phone.pkg}.data/root")
        # 2 is that it stands on this device alone, 16 that it can say what is in what. One that may be written has 1.
        right = "root_id=data" in root and re.search(r"flags=18\b", root)
        self.held(bool(right), "the system is told of one folder, only to be read" if right else f"the root is not as it should be: {root.strip()[:300]}")
        said, inside = rows("document/data%2Fai%2Fwalk/children")
        notes, deck = inside.get("data/ai/walk/two words.md"), inside.get("data/ai/walk/a.ydk")
        if len(inside) != 2 or not notes or not deck:
            raise Gone(f"the folder is not listed as it is: {said.strip()[:400]}")
        self.held(notes[0] == "two words.md" and notes[1] == "text/markdown" and deck[0] == "a.ydk", f"each by its name and its kind: {notes[:2]}, {deck[:2]}")
        self.held((notes[2], deck[2]) == (str(len(about)), "6"), f"and its length: {notes[2]} and {deck[2]} bytes")
        now = int(phone.shell("date +%s"))
        held = deck[3] == str(seconds * 1000) and abs(int(notes[3]) - now * 1000) < 120_000
        self.held(held, "and when it was changed" if held else f"and not when it was changed: {deck[3]} and {notes[3]}, where it is {now}")
        self.held(notes[4] == deck[4] == "0", "nothing can be done to them" if notes[4] == deck[4] == "0" else f"something may be done to them: {notes[4]}, {deck[4]}")
        at = f"content://{phone.pkg}.data/document/data%2Fai%2Fwalk%2Ftwo%20words.md"
        read = phone.shell(f"su 0 content read --uri '{at}'")
        self.held(read == about, "its words are read" if read == about else f"its words are not read: {read.strip()[:200]}")
        phone.shell(f"echo over it | su 0 content write --uri '{at}'")
        still = phone.file("ai/walk/two\\ words.md")
        self.held(still == about.encode(), "and nothing is written over them" if still == about.encode() else f"it was written over: {still}")
        _, top = rows("document/data/children")
        _, ai = rows("document/data%2Fai/children")
        keys = [one for one in (*top, *ai) if "secrets" in one or "credentials" in one]
        self.held("data/ai" in top and "data/ai/walk" in ai and not keys, f"no keys are among what is listed: {', '.join(sorted(top))[:200]}" if not keys else f"keys are listed: {keys}")
        for hidden in ("secrets%2Fwalk.txt", "ai%2Fcredentials.walk", "ai%2Fwalk%2F..%2F..%2Fsecrets%2Fwalk.txt"):
            read = phone.shell(f"su 0 content read --uri 'content://{phone.pkg}.data/document/data%2F{hidden}'")
            self.held("made up" not in read, f"{hidden} is not handed over" if "made up" not in read else f"{hidden} is handed over")

    def presses(self, words, down=None):
        """The thing whose words are or begin with `words`, which its page gives no name; drawn up to where a menu has it further `down`, at that
        part of the page's width."""
        phone, found = self.phone, []
        left, top = (0, 0) if self.here else phone.at

        def there():
            found[:] = [at for said, at in phone.told() if said.startswith(words)]
            return bool(found)

        for _ in range(8 if down else 1):
            if phone.comes(there, 3 if down else 15):
                break
            if down:
                wide, tall = phone.page()["size"]
                phone.swipe(int(wide * down), tall * 7 // 10, int(wide * down), tall * 4 // 10, 600)
                phone.wait(1)
        if not found:
            raise Gone(f"nothing says {words!r} on the page: {'; '.join(said for said, _ in phone.told())[:400]}")
        x, y = found[0]
        phone.press(x - left, y - top)
        phone.wait(2)

    def half_written(self):
        """Words in a dialog as the system ends the app behind it: they are there when the same thing is opened again (B1674)."""
        phone = self.phone

        def guide(*then):
            phone.tap("action:guide", 3)
            for name in then:
                phone.tap(name, 2)

        def style():
            guide("reader:tools", "reader:style")

        def note():
            guide("reader:tag:cover/contents|chapter:start")

        def scope():
            guide("reader:tools", "reader:reviews")
            self.presses("Scope and tools")

        talk = []

        def slides():
            # A crew's start is the desk's alone; what the slides are to become is kept by the same way.
            self.goes("present")
            phone.wait(2)
            there = lambda: [name for name in phone.page()["boxes"] if name.startswith("present:tile:")]
            if talk:
                phone.tap(talk[0], 3)
            else:
                before = there()
                phone.tap("present:new", 2)
                phone.tap("presentnew:blank", 3)
                phone.tap("present:bar:back", 3)
                talk.extend(name for name in there() if name not in before)
                phone.tap(talk[0], 3)
            # A tablet has Style on the bar, and a phone under More.
            if not any(said.startswith("Style") for said in phone.read_aloud()):
                phone.tap("present:bar:more", 2)
            self.presses("Style", 0.65)
            self.presses("Restyle", 0.65)

        def memory():
            phone.tap("ai:badge", 2)
            phone.tap("ai:more", 2)
            self.presses("Read Ai")
            self.presses("Edit")

        # What it is, how it is opened, its field, a word, and the file it is in meanwhile.
        for what, opens, field, word, kept in (
            ("a guide's style", style, lambda: phone.tap("scroll:dialog:editor:field:writingStyle", 1), "plainly", DRAFTS),
            ("a note in a guide", note, lambda: phone.tap("reader:note:start/abstract", 1), "lantern", DRAFTS),
            ("a review's scope", scope, lambda: self.presses("Region, format"), "spring", DRAFTS),
            ("what the slides are to become", slides, lambda: self.presses("Describe the look"), "papery", DRAFTS),
            ("a file of Ai's memory", memory, lambda: None, "Sundays", "ai/USER.md"),
        ):
            self.comes_home()
            opens()
            field()
            phone.types(word)
            phone.wait(2)
            phone.home()
            phone.wait(4)
            written = (phone.file(kept) or b"").decode("utf-8", "replace")
            self.held(word in written, f"{what}, half written, is " + ("in its file" if word in written else "in no file"))
            ended = phone.ended()
            phone.front()
            phone.stands("card:main:0", 40)
            opens()
            there = phone.comes(lambda: any(word in said for said in phone.read_aloud()), 15)
            phone.picture(f"15-{what.replace(' ', '-').replace(chr(39), '')}")
            self.held(ended and there, f"{what}, half written as the system ended the app, " + ("stands there again" if there else "is gone"))
            # Let go of by nobody: the next begins without it.
            phone.home()
            phone.wait(3)
            phone.ended()
            phone.unwritten(DRAFTS)
            phone.front()
            phone.stands("card:main:0", 40)

    def handed(self):
        """A deck opened with this app by Android's own ACTION_VIEW. The file is lent by the app itself: no other app's grant is tried."""
        phone = self.phone
        here = os.path.join(self.out, "walk-view.ydk")
        with open(here, "w", encoding="utf-8") as to:
            to.write("#main\n900000001\n900000001\n900000002\n900000003\n#extra\n!side\n")
        phone.adb("push", here, "/data/local/tmp/walk-view.ydk")
        phone.shell(f"run-as {phone.pkg} mkdir -p cache/shared")
        phone.shell(f"run-as {phone.pkg} cp /data/local/tmp/walk-view.ydk cache/shared/walk-view.ydk")
        since = phone.mark()
        said = phone.shell(f"am start -a android.intent.action.VIEW -c android.intent.category.DEFAULT -t text/plain -p {phone.pkg} "
                           f"-d content://{phone.pkg}.fileprovider/shared/walk-view.ydk")
        read = phone.says("NeueAsk", r"handed over: walk-view\.ydk read, .*Imported 4 cards", since, 20)
        self.held(read, "a deck handed over opens (the app's own file: another app's lending is not tried)" if read else f"a deck handed over did not open: {said.strip()[-200:]}")
        phone.wait(2)
        phone.picture("13-handed-over")
        self.cards = phone.page()["total"]

    def pictures(self):
        """What a phone saves and Skia does not read, let go of over Ai's box as another app does: Android's decoder reads it (B1589)."""
        phone = self.phone
        phone.shell(f"run-as {phone.pkg} mkdir -p cache/shared")
        for kind, surely, size, file in KINDS:
            self.comes_home()
            phone.tap("ai:badge", 2)
            came, read, since = self.lets_go(kind, file)
            box = read and phone.comes(lambda: any(name.startswith("ai:out:") for name in phone.page()["boxes"]), 10)
            phone.picture(f"13-a-{kind}")
            words = f"a {kind.upper()} let go of over Ai is {'beside its box' if box else 'not read'}"
            if came and not read and phone.api < surely:
                self.note(f"- {words}: this Android need not read one")
            else:
                self.held(came and box, words)
                # Its size as it is to be looked at: one taken upright came in lying on its side.
                right = phone.says("NeueAsk", rf"read by Android: (jpg|png) {size}, ", since, 1)
                self.held(right, f"a {kind.upper()} is {size}{'' if right else ' and was read otherwise'}")
            if box:
                phone.tap(next(name for name in phone.page()["boxes"] if name.startswith("ai:out:")))
        self.comes_home()

    def lets_go(self, kind, file):
        """A picture of `KINDS` let go of over the page: whether it came, whether Android read it, and where the log stood before."""
        phone, here = self.phone, os.path.join(self.out, f"walk-{kind}.png")
        with open(here, "wb") as to:
            to.write(base64.b64decode(file))
        # Called a PNG, whatever it is: its bytes are asked and not its name.
        phone.adb("push", here, f"/data/local/tmp/walk-{kind}.png")
        phone.shell(f"run-as {phone.pkg} cp /data/local/tmp/walk-{kind}.png cache/shared/walk-{kind}.png")
        since = phone.mark()
        phone.shell(f"am start -f 0x18000000 -n {phone.activity} --es neue.dropped walk-{kind}.png")
        came = phone.says("NeueAsk", "a dropped picture: ", since, 25)
        return came, phone.says("NeueAsk", r"a picture of another kind, \d+ bytes, read by Android: (jpg|png)", since, 1), since

    def kept_picture(self):
        """A talk whose picture is a HEIC, as the Kotlin app keeps what is pasted into it: it is drawn (B1592)."""
        phone = self.phone
        _, surely, size, file = KINDS[-1]
        media = "present/media"
        self.comes_home()
        self.goes("present")
        if not phone.comes(lambda: "present:new" in phone.page()["boxes"], 20):
            self.held(False, "Present is opened")
            return
        before = set(phone.files(media))
        phone.tap("present:new", 2)
        phone.tap("presentnew:blank", 3)
        self.lets_go(*KINDS[0][::3])
        phone.comes(lambda: set(phone.files(media)) - before, 15)
        new = set(phone.files(media)) - before
        if len(new) != 1:
            self.held(False, f"a picture let go of over a talk is kept with it ({len(new)} came)")
            return
        # Its words are written a moment after its picture.
        phone.wait(5)
        phone.shell(f"am force-stop {phone.pkg}")
        # What the Kotlin app would have left there: the bytes are what is asked, whatever the file is called.
        phone.shell(f"run-as {phone.pkg} cp /data/local/tmp/walk-{KINDS[-1][0]}.png files/neue-rs-preview/{media}/{new.pop()}")
        since = phone.mark()
        phone.front()
        phone.wait(4)
        if "present:new" not in phone.page()["boxes"] and "present:bar:back" not in phone.page()["boxes"]:
            self.goes("present")
        read = phone.says("NeueAsk", rf"a picture that was kept, \d+ bytes, read by Android: (jpg|png) {size}, ", since, 25)
        phone.wait(2)
        phone.picture("13-b-kept")
        words = f"a HEIC a talk kept is {'drawn upright' if read else 'not drawn'}"
        if not read and phone.api < surely:
            self.note(f"- {words}: this Android need not read one")
        else:
            self.held(read, words)
        if "present:bar:back" in phone.page()["boxes"]:
            phone.tap("present:bar:back", 2)
        self.comes_home()

    def reads_aloud(self):
        """Something that reads the screen is turned on, as TalkBack is: it is told the page, and the app goes on."""
        phone = self.phone
        self.comes_home()
        was, since = phone.pid(), phone.mark()
        told = phone.read_aloud()
        phone.wait(2)
        now = phone.pid()
        self.held(bool(was) and now == was, "the app goes on as a reader of the screen is turned on" if now == was
                  else "the app ended as a reader of the screen was turned on")
        with phone.lock:
            says = [words for tag, words in phone.said[since:] if tag == "NeueLife" and "screen reader" in words]
        handed = next((int(n) for n in re.findall(r"was handed (\d+) things", " ".join(says))), 0)
        self.held(handed >= 10, f"the app handed its first look {handed} things ({'; '.join(says) or 'it says nothing of a reader'})")
        self.held(len(told) >= 10, f"the reader is told {len(told)} things of the page: {'; '.join(told)[:160]}")

    def stood(self):
        """Nothing crashed, hung or panicked, asked of a phone that answers and a log still read."""
        phone = self.phone
        if not phone.answers():
            raise Gone("the phone does not answer, or the app's log is no longer read")
        # All of the walk's own keeping, for the phone's holds its last few megabytes alone.
        with open(os.path.join(self.out, "logcat-live.txt"), encoding="utf-8", errors="replace") as of:
            said = of.read().splitlines()
        for words in phone.missed:
            self.note(f"- the emulator's: {words}")
        self.held(len(said) > 1000, f"the phone's log was kept, {len(said)} lines of it")
        crashed = [line for line in said if re.search(r"(Process: |>>> )" + re.escape(phone.pkg) + r"\b", line)]
        self.held(not crashed, "nothing crashed of itself" if not crashed else f"it crashed: {crashed[0][:300]}")
        hung = [line for line in said if f"ANR in {phone.pkg}" in line]
        self.held(not hung, "it never stopped answering" if not hung else f"it stopped answering: {hung[0][:300]}")
        with phone.lock:
            panics = [words for tag, words in phone.said if tag == "NeuePanic" and "the walk asked for" not in words]
        # The place it panicked at is said on the line before, which the walk's own has too.
        panics = [words for words in panics if not re.match(r"panicked at crates/neue-android/src/shell\.rs:\d+:\d+:$", words)]
        self.held(not panics, "nothing panicked" if not panics else f"it panicked: {panics[0][:300]}")

    def crashes(self):
        """A crash the walk asks for, told at the next start in the platform's own views, and put away there."""
        phone = self.phone
        # As a new document's: a second plain launch of a running app only brings it to the front, and drops what it carries.
        since = phone.mark()
        phone.shell(f"am start -f 0x18000000 -n {phone.activity} --es neue.crash rust")
        self.held(phone.says("NeueCrash", "a panic kept", since, 30), "a crash is written down")
        phone.wait(4)
        since = phone.mark()
        phone.front()
        self.held(phone.says("NeueCrash", "the crash screen shows", since, 20), "the next start shows it")
        phone.wait(2)
        phone.picture("14-a-crash")
        with phone.lock:
            places = [words for tag, words in phone.said[since:] if tag == "NeueCrash" and "continue=" in words]
        if not places:
            raise Gone("the crash screen does not say where its Continue is")
        l, t, r, b = map(int, re.search(r"continue=(\d+),(\d+),(\d+),(\d+)", places[-1]).groups())
        if not self.here:
            bars = phone.bars("a-crash")
            if bars:
                self.held(t >= bars[1] and b <= bars[3] and l > bars[0] and r < bars[2], f"its Continue stands from {t} to {b}, and the bars leave {bars[1]} to {bars[3]}")
            else:
                self.skip("whether the crash screen's Continue is clear of the bars, which this Android did not say of both")
        phone.press((l + r) // 2, (t + b) // 2)
        self.held(phone.stands("card:main:0", 40), "Continue opens the builder")

    def kotlins(self):
        """The Kotlin app, with no network or not at all."""
        try:
            self.phone.without_a_network(self.beside)
        except Gone as why:
            if self.phone.api >= 28 or "still has a network" not in str(why):
                raise
            # Nothing of ours: Android 8 may keep its network, and then nothing of the Kotlin app is opened.
            self.knows(f"not looked at: the Kotlin app on Android 8, which kept its network ({why})")

    def beside(self):
        """The Kotlin app on the same Android, for a person to lay its pictures beside these."""
        phone, app = self.phone, "com.kaiharimoto.mastertool"
        put = phone.adb("install", "-r", "-g", self.kotlin, seconds=300)
        if "Success" not in put:
            self.skip(f"the Kotlin app beside it, which did not install: {put.strip()[-200:]}")
            return
        opens = f"monkey -p {app} -c android.intent.category.LAUNCHER 1"
        phone.shell(opens)
        phone.wait(30)
        phone.picture("kotlin-1")
        # Its first start asks a few things over the builder; Back puts each off.
        for n in range(2, 5):
            phone.back()
            phone.wait(3)
            if app not in phone.top():
                phone.shell(opens)
                phone.wait(6)
                phone.picture(f"kotlin-{n}")
                break
            phone.picture(f"kotlin-{n}")
        self.kotlins_back(app)
        # Left before it is ended, so that its keyboard is put away: on Android 8 the next finger met that keyboard's key for signs, which
        # crashes Android's own keyboard there, and its notice stood over the app for half a minute (run 51887731651).
        # Its own key alone: `home` waits for what the Rust app writes, and it is the Kotlin app that is put away.
        phone.shell("input keyevent KEYCODE_HOME")
        phone.wait(3)
        phone.shell(f"am force-stop {app}")

    def kotlins_back(self, app):
        """The same question of the Kotlin app: does Back with the keyboard up put away the keyboard alone? Said, and held against nobody."""
        phone = self.phone
        tab = next((at for text, _, at in phone.words() if text == "Settings"), None)
        if not tab:
            self.note("- the Kotlin app: no way to its Settings was found")
            return
        phone.press(*tab)
        phone.wait(4)
        field = next((at for text, kind, at in phone.words() if kind.endswith("EditText") and not text), None)
        if not field:
            self.note("- the Kotlin app: no field was found in its Settings")
            return
        phone.press(*field)
        phone.wait(3)
        phone.types("a")
        phone.wait(2)
        phone.picture("kotlin-5-keyboard")
        there = lambda: any(text == "a" and kind.endswith("EditText") for text, kind, _ in phone.words())
        if not there():
            self.note("- the Kotlin app: what was typed in its Settings is not there")
            return
        phone.back()
        phone.wait(3)
        phone.picture("kotlin-6-after-back")
        self.note(f"- the Kotlin app: Back with the keyboard up {'puts it away alone' if there() else 'leaves the page under it too'}")

    def lives(self):
        phone = self.phone
        phone.begins()
        phone.wait(3)
        self.step("opened", self.opens)
        self.cards = phone.page()["total"]
        self.step("Back", lambda: self.backs("the key", phone.back))
        self.step("Back, twice", lambda: self.one_at_a_time("the key", phone.back))
        self.step("Back by a swipe", self.swiped)
        self.step("the keyboard", self.writes)
        self.step("the keyboard over the builder", lambda: self.writes_on_the_builder("upright"))
        self.step("Settings and the duel", self.looks)
        self.step("a life total", lambda: self.writes_a_life_total("upright"))
        self.step("lying down", self.lies)
        self.step("every page", self.pages)
        if self.here:
            self.kept("on the stand-in")
            phone.ends()
            return
        self.step("the picker", self.picks)
        self.step("Ai out of sight", self.works)
        self.step("swiped away as Ai answers", self.swiped_away)
        self.step("brought back", self.returns)
        self.step("ended and opened", self.ends_and_opens)
        self.step("half written", self.half_written)
        self.step("a file handed over", self.handed)
        self.step("a phone's pictures", self.pictures)
        self.step("the data folder", self.lends)
        self.step("a talk's old picture", self.kept_picture)
        self.step("read aloud", self.reads_aloud)
        phone.wait(2)
        self.step("crashes looked for", self.stood)
        self.step("a crash", self.crashes)
        if self.kotlin:
            self.step("the Kotlin app", self.kotlins)
            phone.front()
        # Last: on Android 9 the emulator itself ended as its camera was opened (run 51858506650), and with it all that was to follow.
        self.step("the scanner", self.scans)
        if phone.answers():
            self.step("crashes looked for at the end", self.stood)
        if phone.answers():
            phone.ends()
        else:
            phone.ends_early()


def main():
    asked = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    asked.add_argument("out")
    asked.add_argument("--apk")
    asked.add_argument("--here", action="store_true")
    asked.add_argument("--kotlin")
    given = asked.parse_args()
    if given.here == bool(given.apk):
        asked.error("one of --apk and --here")
    if not given.here:
        day.emulator_or_nothing()

    def title(phone):
        on = "the stand-in" if given.here else f"Android {phone.shell('getprop ro.build.version.release').strip()} (API {phone.api})"
        return f"## The Rust app on {on}\n"

    def last(walk):
        walk.note(f"\n{walk.failed} failed, {walk.untried} not tried" + (f", {walk.known} known" if walk.known else "") + "."
                  + (f" Ended before their last check, so what follows in them was not looked at: {', '.join(walk.short)}." if walk.short else ""))
        if walk.untried:
            print(f"::warning::{walk.untried} things were not tried, and what was not looked at is not green", flush=True)
        return not walk.failed and not walk.untried

    right = day.walks(given.out, 2 if given.here else ANSWERS,
                      lambda: StandIn(given.out, None) if given.here else Device(given.out, given.apk),
                      lambda phone: Versions(phone, given.out, given.here, given.kotlin), title, last)
    sys.exit(0 if right else 1)


if __name__ == "__main__":
    main()
