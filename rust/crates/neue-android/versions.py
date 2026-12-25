#!/usr/bin/env python3
"""The app on one version of Android, looked at where the versions differ. Android 8 is the oldest it runs on, and walk.sh and day.py
go on Android 14 alone.

    versions.py --apk <apk> <out-folder> [--kotlin <the Kotlin app's apk>]     on the emulator `adb` reaches
    versions.py --here <out-folder>                                            on the stand-in: the script tried, nothing measured

What is looked at: the surface and its GL; the page between the system's bars, upright and lying down; Back by its key and by a
finger's swipe, with something open and with nothing; a field low on the page over the keyboard, and what is typed in it; Settings, the
duel and its dialog; the system's picker; a file another app hands over; the scanner; Ai at work out of sight, the question for
notifications and the notification; the app ended by the system and opened again; and a crash told at the next start.

What could not be looked at on a version is said as not tried, and is no yes. The pictures are for a person to look at, the Kotlin
app's beside them where it is given. Everything in the app is made up, as day.py's is.
"""

import argparse
import os
import re
import subprocess
import sys
import time

import day
from day import Gone

ANSWERS = 40  # seconds the made-up model takes: long enough to answer Android's question and put the app away
NOTICES = "android.permission.POST_NOTIFICATIONS"


class Device(day.Emulator):
    """The emulator, with what only this walk asks of it."""

    tags = [*day.Emulator.tags, "NeueIme"]

    def __init__(self, out, apk):
        self.keyboard, self.at = 0, (0, 0)
        super().__init__(out, apk)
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

    def named(self, name, seconds=25):
        # A new emulator is slow over its first dialog and its first duel.
        return super().named(name, seconds)

    def front(self):
        # `am start -W` never comes back on Android 8 where the app was running already.
        self.shell(f"am start -n {self.activity}")
        self.comes(self.in_front, 20)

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

    def top(self):
        """The activity the person looks at. Android 10 and later call it by another word than those before."""
        said = self.shell("dumpsys activity activities")
        found = [line.strip() for line in said.splitlines() if re.search(r"topResumedActivity|mResumedActivity", line)]
        return found[0] if found else ""

    def in_front(self):
        return self.pkg in self.top()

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
        raw = self.adb("exec-out", "screencap", text=False)
        return int.from_bytes(raw[:4], "little"), int.from_bytes(raw[4:8], "little")

    def bars(self, name):
        """Where the system's bars leave off, as left, top, right and bottom of what is free; None where Android's words for it are others."""
        said = self.shell("dumpsys window displays") + self.shell("dumpsys window")
        with open(os.path.join(self.out, f"bars-{name}.txt"), "w", encoding="utf-8") as to:
            to.write(said)
        wide, tall = self.screen()
        left, top, right, bottom = 0, 0, wide, tall
        found = False
        # Android 11 and later: each bar a source of insets, with its frame.
        kinds = r"type=(?:ITYPE_)?(STATUS_BAR|statusBars|NAVIGATION_BAR|navigationBars|(?:\w+_)?DISPLAY_CUTOUT|displayCutout)\b"
        for line in said.splitlines():
            bar = re.search(r"InsetsSource.*" + kinds + r".*?frame=\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\].*visible=true", line)
            if not bar:
                continue
            l, t, r, b = map(int, bar.groups()[1:])
            if r <= l or b <= t:
                continue
            found = True
            if r - l >= wide and t == 0:
                top = max(top, b)
            elif r - l >= wide and b == tall:
                bottom = min(bottom, t)
            elif b - t >= tall and l == 0:
                left = max(left, r)
            elif b - t >= tall and r == wide:
                right = min(right, l)
        if found:
            return left, top, right, bottom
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


class Versions(day.Day):
    """One version of Android, a step at a time."""

    def __init__(self, phone, out, here, kotlin):
        super().__init__(phone, out, 1, here)
        self.kotlin, self.untried = kotlin, 0
        self.api = 0 if here else phone.api

    def comes_home(self):
        # On a tablet Ai's panel stands beside the page, and Back is not its to take: its badge puts it away.
        page = self.phone.page()
        if "ai:name" in page["boxes"] and not page["form"].startswith("phone"):
            self.phone.tap("ai:badge", 2)
        super().comes_home()

    def skip(self, words):
        self.untried += 1
        self.note(f"- not tried: {words}")

    def between(self, when):
        """The page stands between the system's bars, and touches none of them."""
        if self.here:
            return
        phone = self.phone
        bars = phone.bars(when.replace(" ", "-"))
        if bars is None:
            self.skip(f"{when}: where the bars stand, which this Android says in words of its own")
            return
        left, top, right, bottom = bars
        wide, tall = phone.page()["size"]
        x, y = phone.at
        clear = x >= left and y >= top and x + wide <= right and y + tall <= bottom
        self.held(clear, f"{when}: the page is {x},{y} to {x + wide},{y + tall}, and the bars leave {left},{top} to {right},{bottom}")

    def opens(self):
        phone = self.phone
        self.held(phone.stands("card:main:0", 60), "opened on the made-up scene")
        if not self.here:
            gl = next((words for tag, words in list(phone.said) if tag == "NeueSurface" and "GL made" in words), "")
            self.held(bool(gl), f"the surface: {gl or 'no GL was made'}")
            self.held(phone.paper() == "#ffffff", f"Android shows its paper as {phone.paper()}")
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
        phone.wait(2)
        if phone.page()["viewing"] == "nothing":
            raise Gone("the pool's card did not open large")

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
        if self.here:
            return
        does()
        left = phone.comes(lambda: not phone.in_front(), 6)
        self.held(left, f"Back by {how} with nothing open {'leaves the app' if left else 'does nothing'}")
        phone.front()
        self.held(phone.stands("card:main:0", 20) and phone.page()["total"] == self.cards,
                  f"opened again it holds {phone.page()['total']} cards")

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
        phone.shell("cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.threebutton")
        phone.wait(5)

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
        phone.types("nine")
        phone.wait(1)
        self.event.append("nine")
        phone.picture("4-over-the-keyboard")
        phone.back()
        phone.wait(1.5)
        if not self.here:
            self.held(phone.keyboard == 0 and phone.in_front(), "Back puts the keyboard away, and the app stays")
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
        if phone.stands("duel:bar:new", 4):
            phone.tap("duel:bar:new", 2)
            if not phone.stands("duel:setup:deal", 5):
                raise Gone("the duel's dialog did not open")
            phone.picture("6-a-dialog")
            phone.back()
            phone.wait(1.5)
            self.held(not phone.stands("duel:setup:deal", 1), "Back closes the dialog")
        self.comes_home()
        self.duels(1)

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
            self.held(phone.says("NeueAsk", r"(document|picture): put away, nothing read", since, 15) and phone.comes(phone.in_front, 5),
                      f"put away, the app is back with no {entry}")

    def scans(self):
        """The scanner's camera, and Back out of it."""
        phone = self.phone
        self.comes_home()
        since = phone.mark()
        if phone.stands("action:import", 1):
            phone.tap("action:import", 2)
        else:
            phone.more("import")
            phone.wait(2)
        phone.tap("menu:import:camera", 3)
        self.held(phone.says("NeueScan", r"frame \d+ analysed", since, 40), "the scanner reads the camera's pictures")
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
            allow = phone.button("permission_allow_button")
            phone.picture("10-notifications-asked")
            self.held(bool(allow), "the first work of Ai's asks for notifications" if allow else "Android did not ask for notifications")
            if allow:
                phone.press(*allow)
                phone.wait(1)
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
            self.held(bool(seen) and "#000000" not in seen, f"brought back, its paper was {', '.join(dict.fromkeys(seen)) or 'never looked at'}")
        phone.wait(1)

    def ends_and_opens(self):
        """What was done is in the app's files, and there again in a process of its own."""
        phone = self.phone
        self.comes_home()
        phone.home()
        self.away += 1
        phone.wait(4)
        self.kept("out of sight")
        self.held(phone.ended(), "the system ended the process out of sight")
        phone.front()
        phone.wait(3)
        self.held(phone.stands("card:main:0", 40) and phone.page()["total"] == self.cards,
                  f"opened again in a new process with {phone.page()['total']} cards")
        phone.wait(2)
        phone.picture("15-opened-again")

    def handed(self):
        """A deck another app opens with this one, by Android's own ACTION_VIEW."""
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
        self.held(read, "a deck another app hands over opens" if read else f"a deck handed over did not open: {said.strip()[-200:]}")
        phone.wait(2)
        phone.picture("13-handed-over")
        self.cards = phone.page()["total"]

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
                self.held(t >= bars[1] and b <= bars[3], f"its Continue stands from {t} to {b}, and the bars leave {bars[1]} to {bars[3]}")
        phone.press((l + r) // 2, (t + b) // 2)
        self.held(phone.stands("card:main:0", 40), "Continue opens the builder")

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
        self.step("Settings and the duel", self.looks)
        self.step("lying down", self.lies)
        if self.here:
            self.kept("on the stand-in")
            phone.ends()
            return
        self.step("the picker", self.picks)
        self.step("Ai out of sight", self.works)
        self.step("brought back", self.returns)
        self.step("ended and opened", self.ends_and_opens)
        self.step("a file handed over", self.handed)
        phone.wait(2)
        crashed = phone.adb("logcat", "-d", "-b", "crash").strip()
        self.held(phone.pkg not in crashed, "nothing crashed of itself" if phone.pkg not in crashed else f"the crash buffer: {crashed[:600]}")
        with phone.lock:
            panics = [words for tag, words in phone.said if tag == "NeuePanic"]
        self.held(not panics, "nothing panicked" if not panics else f"it panicked: {panics[0][:300]}")
        self.step("a crash", self.crashes)
        if self.kotlin:
            self.step("the Kotlin app", self.beside)
            phone.front()
        # Last: on Android 9 the emulator itself ended as its camera was opened (run 51858506650), and with it all that was to follow.
        self.step("the scanner", self.scans)
        phone.ends()


def main():
    asked = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    asked.add_argument("out")
    asked.add_argument("--apk")
    asked.add_argument("--here", action="store_true")
    asked.add_argument("--kotlin")
    given = asked.parse_args()
    if given.here == bool(given.apk):
        asked.error("one of --apk and --here")
    os.makedirs(given.out, exist_ok=True)
    model = subprocess.Popen([sys.executable, os.path.join(day.HERE, "walk-model.py"), str(day.PORT), str(2 if given.here else ANSWERS),
                              os.path.join(given.out, "model.txt")])
    try:
        phone = day.StandIn(given.out, None) if given.here else Device(given.out, given.apk)
        walk = Versions(phone, given.out, given.here, given.kotlin)
        on = "the stand-in" if given.here else f"Android {phone.shell('getprop ro.build.version.release').strip()} (API {phone.api})"
        walk.note(f"## The Rust app on {on}\n")
        try:
            walk.lives()
        except (Gone, subprocess.TimeoutExpired) as why:
            walk.held(False, f"the walk ends here: {why}")
            phone.ends_early()
    finally:
        model.kill()
    walk.note(f"\n{walk.failed} failed, {walk.untried} not tried.")
    walk.summary.close()
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.path.join(given.out, "summary.md"), encoding="utf-8") as of, \
                open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as to:
            to.write(of.read())
    sys.exit(1 if walk.failed else 0)


if __name__ == "__main__":
    main()
