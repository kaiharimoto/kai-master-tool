#!/usr/bin/env python3
"""A long day on a phone: the app used by a finger for about an hour, put away and brought back twenty times, turned, and ended by
the system twice while it is out of sight. Said at the end, and held to: what it holds in memory at rest, before and after; that it
draws nothing with nobody there; that nothing done, typed or half written is lost; and that out of sight it wakes for nothing.

    day.py --apk <apk> <out-folder> [--rounds 20]     on the emulator `adb` reaches, and on nothing else
    day.py --here <out-folder> [--rounds 4]           on the stand-in (examples/stand_in.rs): the script tried, nothing measured

Everything in it is made up: the scene the app carries, the guide of the studio's, and a model this computer serves
(walk-model.py). Where a thing stands is read from what the app says of its page (src/named.rs), never worked out here. What was
kept is read from the app's own files, while it is out of sight.

Writes into <out-folder>: summary.md, samples.csv (a line a round), pictures, and the app's log.
"""

import argparse
import collections
import json
import os
import re
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
EMULATOR_ONLY = os.path.join(HERE, "..", "..", "..", "tools", "android", "emulator-only.sh")
FIXTURES = os.path.join(HERE, "..", "..", "..", "fixtures", "ui")
GUIDE = "ai/guides/made-up-scene.book.json"
STORE = "neue-rs-store.db"
DECK = "made-up-scene"
PORT = 8092

# What is held to, from the first whole day (51775152998, 25 December): 165 MB at rest once warm and 169 after fifty minutes more, no frame
# in a minute at rest, and in each of four minutes out of sight 2 threads woken and no hundredth of a second of the processor.
GROWS_MB = 15  # at rest at the end, over what it held at rest once it was warm: Android's own count moves by a few between two looks
DRAWS = 0  # frames in a minute at rest
WAKES = 12  # times a thread of the app's woke in a minute out of sight: one that looks every five seconds is one too many
TICKS = 5  # hundredths of a second of the processor in a minute out of sight: a phone in a pocket for a day gives it a minute at most


def emulator_or_nothing():
    """Ends here unless what `adb` reaches is an emulator: the walks install over the app, type in it and change the system's settings,
    which is nobody's own phone's to have done to it. Nothing turns this off."""
    said = subprocess.run(["bash", EMULATOR_ONLY], capture_output=True, text=True, timeout=120)
    if said.returncode != 0 or not said.stdout.strip():
        raise SystemExit(said.stderr.strip() or "Refused: whether this is an emulator could not be asked.")
    # To this one alone from here on, whatever else adb finds once it has ended.
    os.environ["ANDROID_SERIAL"] = said.stdout.strip()


class Gone(Exception):
    """A step that cannot go on."""


class Phone:
    """What the emulator and the stand-in share: a page read as names and boxes, and pressed."""

    # Whether Chessy has taken the page over, which she does once.
    taken_over = False

    def page(self):
        raise NotImplementedError

    def named(self, name, seconds=10):
        """The box `name`, waited for until it stands with some height."""
        end = time.time() + seconds
        while True:
            boxes = self.page()["boxes"]
            # Chessy takes the page over once, after Ai's fifth answer, and stands over whatever is pressed: skipped, as a person may.
            skip = boxes.get("chessy:takeover:skip")
            if skip and skip[3] > skip[1]:
                self.press((skip[0] + skip[2]) // 2, (skip[1] + skip[3]) // 2)
                self.taken_over = True
                self.wait(3)
                end = time.time() + seconds
                continue
            at = boxes.get(name)
            if at and at[3] > at[1] and at[2] > at[0]:
                return at
            if time.time() > end:
                names = " ".join(sorted(self.page()["boxes"]))
                raise Gone(f"no {name} on the page, which has: {names[:600]}")
            self.wait(0.5)

    def stands(self, name, seconds=5):
        try:
            return bool(self.named(name, seconds))
        except Gone:
            return False

    def tap(self, name, then=1.2):
        if name.startswith("shell:go:"):
            self.in_the_index(name)
        # The bar moves as Update comes into it, some seconds after a start (run 53125480558): what it holds is pressed once it stands still.
        l, t, r, b = self.still(name) if name.startswith(("action:", "shell:")) else self.named(name)
        self.press((l + r) // 2, (t + b) // 2)
        self.wait(then)

    def still(self, name, seconds=8):
        """The box `name` once it stays where it is: a list goes on gliding after the finger that drew it."""
        end, was = time.time() + seconds, self.named(name)
        while time.time() < end:
            self.wait(0.7)
            now = self.named(name)
            if now == was:
                return now
            was = now
        raise Gone(f"{name} does not come to rest")

    def drawn_to(self, name, scroller):
        """`name` drawn into view by a finger in the box `scroller`."""
        for _ in range(12):
            at = self.page()["boxes"].get(name)
            if at and at[3] - at[1] >= 60:
                self.still(name)
                return
            l, t, r, b = self.named(scroller)
            x = (l + r) // 2
            self.swipe(x, t + (b - t) * 3 // 4, x, t + (b - t) // 3)
            self.wait(0.8)
        raise Gone(f"{name} is not reached in {scroller}")

    def in_the_index(self, name):
        """The page `name` of a phone's index lying down, which scrolls. One out of sight has no height and no place, so which way it
        lies is not said (runs 53053445703 and 53099309268): looked for down to the end, and then back up."""
        for turn in range(12):
            boxes = self.page()["boxes"]
            at, strip = boxes.get(name), boxes.get("scroll:strip")
            if not at or not strip or at[3] - at[1] >= 60:
                if turn:
                    self.still(name)
                return
            l, t, r, b = strip
            x, low, high = (l + r) // 2, t + (b - t) * 3 // 4, t + (b - t) // 3
            self.swipe(x, low if turn < 4 else high, x, high if turn < 4 else low)
            self.wait(0.8)
        raise Gone(f"{name} is not reached in the index")

    def more(self, name):
        """The bar's More, and its row `name`, which may stand below the screen."""
        self.tap("action:more")
        # The menu hangs below it, whichever way the phone lies: a finger beside the menu puts it away. Read once it was pressed, for the
        # bar may have moved until then.
        l, t, r, b = self.named("action:more")
        x = (l + r) // 2
        name = f"menu:more:{name}"
        for _ in range(8):
            at = self.page()["boxes"].get(name)
            if at and at[3] - at[1] >= 80:
                break
            tall = self.page()["size"][1]
            self.swipe(x, tall * 3 // 4, x, tall // 4)
            self.wait(0.8)
        self.still(name)
        since = self.mark()
        self.tap(name)
        met = self.met(since)
        if met != name:
            raise Gone(f"the finger meant {name} and met {met or 'nothing'}")


class Emulator(Phone):
    """The app on what `adb` reaches."""

    pkg = "rs.neue.preview"
    activity = "rs.neue.preview/.StartActivity"
    tags = ("NeueStart NeueLife NeueSurface NeueFrame NeueLayout NeueTouch NeueKey NeueBack NeueSave NeuePanic NeueCrash "
            "NeueAsk NeueNet NeueScan NeueScreen NeueAi").split()

    # The form the page had when a finger last met it.
    pressed_as = ""
    # What the walks change of the system's, put back as it was at the end.
    changed = (("secure", "show_ime_with_hard_keyboard"), ("global", "hide_error_dialogs"), ("system", "accelerometer_rotation"),
               ("system", "user_rotation"), ("system", "screen_off_timeout"))

    def __init__(self, out, apk):
        emulator_or_nothing()
        self.cat, self.log, self.done, self.lost = None, None, False, False
        # The pictures of the screen that the emulator never gave.
        self.missed = []
        self.was = {(of, name): self.shell(f"settings get {of} {name}").strip() for of, name in self.changed}
        try:
            self.made_ready(out, apk)
        except BaseException:
            self.puts_back()
            raise

    def puts_back(self):
        """The system's settings as they were, and nothing left listening. A phone that no longer answers is left as it is."""
        self.done = True
        for heard in (self.cat, getattr(self, "all", None)):
            if heard:
                heard.terminate()
        try:
            for (of, name), was in self.was.items():
                if was in ("null", ""):
                    self.adb("shell", f"settings delete {of} {name}", seconds=20)
                elif re.fullmatch(r"-?[\w.]+", was):
                    self.adb("shell", f"settings put {of} {name} {was}", seconds=20)
            self.adb("shell", "dumpsys battery reset", seconds=20)
        except (OSError, subprocess.TimeoutExpired) as why:
            print(f"the phone's settings are not put back: {why}", flush=True)
        if self.log:
            self.log.flush()

    def made_ready(self, out, apk):
        self.out, self.lock = out, threading.Lock()
        self.now = {"boxes": {}, "size": (1, 1), "form": "", "addable": [], "frames": 0, "total": 0, "viewing": ""}
        self.part, self.said, self.model = {}, [], "http://10.0.2.2:%d/v1" % PORT
        self.shell("settings put secure show_ime_with_hard_keyboard 1; settings put global hide_error_dialogs 1")
        self.shell("settings put system accelerometer_rotation 0; settings put system user_rotation 0")
        self.shell("settings put system screen_off_timeout 1800000")
        # Batteries say what an app costs only while nothing charges them.
        self.shell("dumpsys battery unplug; dumpsys batterystats --reset")
        put = self.adb("install", "-r", "-g", apk)
        if "Success" not in put:
            raise Gone(f"not installed: {put.strip()[-300:]}")
        self.adb("logcat", "-G", "8M")
        self.adb("logcat", "-b", "all", "-c")
        self.log = open(os.path.join(out, "neue.txt"), "w", encoding="utf-8")
        self.cat = self.listens()
        threading.Thread(target=self.hears, daemon=True).start()
        # Refused for good: Android asks no more, and what needs the camera has to say so.
        self.shell(f"pm revoke {self.pkg} android.permission.CAMERA")
        self.shell(f"pm set-permission-flags {self.pkg} android.permission.CAMERA user-set user-fixed")

    def adb(self, *words, text=True, seconds=120):
        done = subprocess.run(["adb", *words], capture_output=True, timeout=seconds)
        if done.returncode and not self.lost and re.search(rb"device '[^']*' not found|device offline|no devices/emulators found", done.stderr):
            # What was asked never reached it. It is waited for once, and asked again.
            try:
                subprocess.run(["adb", "wait-for-device"], timeout=30)
                done = subprocess.run(["adb", *words], capture_output=True, timeout=seconds)
            except subprocess.TimeoutExpired:
                self.lost = True
        return (done.stdout + done.stderr).decode("utf-8", "replace") if text else done.stdout

    def shell(self, words, **more):
        return self.adb("shell", words, **more).replace("\r", "")

    def listens(self, *since):
        return subprocess.Popen(["adb", "logcat", *since, "-v", "tag", "-s", *self.tags], stdout=subprocess.PIPE, text=True,
                                encoding="utf-8", errors="replace")

    def hears(self):
        while True:
            for line in self.cat.stdout:
                self.log.write(line)
                found = re.match(r"\w/(\w+)\s*: (?:#\d+ \S+ )?(.*)", line)
                if found:
                    with self.lock:
                        self.heard(found[1], found[2].rstrip())
            if self.done:
                return
            # adb lost the phone for a moment, as it did on Android 15 (run 51870876053): the walk went on deaf, and all it asked failed.
            print("the app's log was cut off, and is read on", flush=True)
            time.sleep(1)
            self.cat = self.listens("-T", "1")

    def heard(self, tag, words):
        if tag == "NeueStart" and "android_main:" in words:
            self.part, self.now = {}, {**self.now, "boxes": {}}
        if tag == "NeueFrame" and " drawn: " in words:
            self.now["frames"] += 1
            deck = re.search(r"deck main (\d+) extra (\d+) side (\d+);", words)
            if deck:
                self.now["total"] = sum(map(int, deck.groups()))
            viewing = re.search(r"viewing (\S+);", words)
            self.now["viewing"] = viewing[1] if viewing else ""
        elif tag == "NeueLayout":
            ends = re.match(r"layout (\d+) ends: form (.*?) page .*?; keyboard \d+; addable=(\S*)", words)
            part = re.match(r"layout (\d+): (.*)", words)
            if ends:
                boxes = {}
                for name, at in re.findall(r"(\S+)=(-?\d+,-?\d+,-?\d+,-?\d+)(?= |$)", self.part.pop(ends[1], "")):
                    boxes[name] = tuple(map(int, at.split(",")))
                size = re.search(r" page (\d+)x(\d+) at", words)
                self.now.update(boxes=boxes, form=ends[2], size=tuple(map(int, size.groups())) if size else (1, 1),
                                addable=[int(n) for n in ends[3].split(",") if n])
            elif part:
                self.part[part[1]] = self.part.get(part[1], "") + " " + part[2]
        else:
            self.said.append((tag, words))

    def page(self):
        with self.lock:
            return dict(self.now)

    def says(self, tag, pattern, since, seconds):
        end = time.time() + seconds
        while time.time() < end:
            with self.lock:
                if any(t == tag and re.search(pattern, words) for t, words in self.said[since:]):
                    return True
            time.sleep(0.5)
        return False

    def mark(self):
        with self.lock:
            return len(self.said)

    def wait(self, seconds):
        time.sleep(seconds)

    def turned_whole(self):
        """Android lays its picture of the old screen over the page as it turns, and drops a finger that meets it: the first one after a
        turn waits until that is gone, as walk.sh's does."""
        form, end = self.page()["form"], time.time() + 15
        if form == self.pressed_as:
            return
        while time.time() < end:
            layers = self.shell("dumpsys SurfaceFlinger --list 2> /dev/null")
            if layers.strip() and "RotationLayer" not in layers:
                break
            time.sleep(0.3)
        time.sleep(0.5)
        self.pressed_as = form

    def press(self, x, y):
        self.turned_whole()
        self.shell(f"input tap {x} {y}")

    def double(self, x, y):
        self.turned_whole()
        # The second begun before the first is done: on Android 11 and before, each takes a third of a second to begin at all.
        self.shell(f"input tap {x} {y} & sleep 0.12; input tap {x} {y}; wait")

    def swipe(self, x, y, to_x, to_y, ms=350):
        self.turned_whole()
        self.shell(f"input swipe {x} {y} {to_x} {to_y} {ms}")

    def types(self, words):
        self.shell("input text '%s'" % words.replace(" ", "%s"))

    def enter(self):
        self.shell("input keyevent KEYCODE_ENTER")

    def to_the_end(self):
        """The caret of the field that has the keys, behind its last letter."""
        self.shell("input keyevent KEYCODE_MOVE_END")

    def erases(self, letters):
        self.shell("input keyevent" + " KEYCODE_DEL" * letters)

    def back(self):
        self.shell("input keyevent KEYCODE_BACK")

    def home(self, swiped=False):
        """Put away, until the app has kept what it keeps then: on a slow emulator Android told it of that after four seconds and
        more, and its files were read before (run 52732753587). Swiped away, it is ended the first moment Android would."""
        since = self.mark()
        ends = f"; for one in $(seq 40); do pidof {self.pkg} > /dev/null || break; am kill --user 0 {self.pkg}; done"
        self.shell("input keyevent KEYCODE_HOME" + (ends if swiped else ""))
        if not self.says("NeueLife", r"^out of sight: ", since, 60):
            raise Gone("a minute after it was put away the app has not said that it was")
        if not self.says("NeueLife", r"^out of sight: all is kept", since, 0.1):
            raise Gone("Android was not kept waiting until all was kept")

    def met(self, since):
        """The name of what the app says was pressed last since then, as soon as it says so."""
        end = time.time() + 5
        while time.time() < end:
            with self.lock:
                told = [words for tag, words in self.said[since:] if tag == "NeueTouch" and words.startswith("pressed ")]
            if told:
                return told[-1].removeprefix("pressed ")
            time.sleep(0.3)
        return None

    def in_front(self):
        """Whether the app is what the person looks at: a finger drawn up from the screen's foot puts it away."""
        top = [line for line in self.shell("dumpsys activity activities").splitlines() if "topResumedActivity" in line]
        return not top or self.pkg in top[0]

    def screencap(self, *how):
        """What Android shows. An emulator may never answer one (run 53116033770, "bad color buffer handle"): one that has not come in twenty
        seconds is asked for anew, twice, and each is written down. What was seen is never asked for again, whatever it was."""
        for _ in range(3):
            try:
                return self.adb("exec-out", "screencap", *how, text=False, seconds=20)
            except subprocess.TimeoutExpired:
                hung = " ".join(line.split()[1] for line in self.shell("ps -A").splitlines() if line.endswith("screencap")) or "none there"
                self.missed.append(f"{time.strftime('%H:%M:%S')}: no picture of the screen came in 20 seconds (screencap's process: {hung})")
                print(self.missed[-1], flush=True)
        raise Gone("the emulator gave no picture of the screen, asked three times")

    def paper(self):
        """The commonest colour on the screen, as Android shows it, and not as the app drew it."""
        raw = self.screencap()
        width, height = int.from_bytes(raw[:4], "little"), int.from_bytes(raw[4:8], "little")
        head = len(raw) - width * height * 4
        seen = collections.Counter(raw[at:at + 3] for at in range(head, len(raw) - 3, 4 * 97))
        return "#" + seen.most_common(1)[0][0].hex() if seen else "nothing"

    def layers(self, name):
        """Whose layers are on the screen, and what Android thinks it is still doing."""
        for of in ("SurfaceFlinger", "window", "input_method"):
            with open(os.path.join(self.out, f"{name}-{of}.txt"), "w", encoding="utf-8") as to:
                to.write(self.shell(f"dumpsys {of}"))

    def given_presses(self, since, anew):
        """A process begun anew says its page with the first frame, and Android hands its window no finger until it is focused: it dropped
        the press on Guide 0.7 s before that (run 53125599294, both of Android 16's)."""
        if anew and not self.says("NeueLife", "focus gained", since, 30):
            print("after 30 s Android has given the app's new window no presses", flush=True)
        # A download's figure comes into the bar and goes in the first two seconds, and Update after some five, which moved what was pressed
        # by then (run 53149386912: eight thousandths of a second). Until nothing of the bar is moved by either (B1738), it is waited for.
        if anew:
            self.wait(7)
            bar = lambda: {name: at for name, at in self.page()["boxes"].items() if name.startswith(("action:", "ai:badge", "reader:"))}
            for _ in range(10):
                was = bar()
                self.wait(0.6)
                if was == bar():
                    return

    def front(self):
        since, anew = self.mark(), not self.pid()
        self.shell(f"am start -W -n {self.activity}")
        self.given_presses(since, anew)

    def begins(self):
        guide = os.path.join(FIXTURES, "reader", "guide.json")
        self.adb("push", guide, "/data/local/tmp/guide.json")
        since, anew = self.mark(), not self.pid()
        self.shell(f"am start -W -n {self.activity} --ez neue.seed true --es neue.ai {self.model}")
        self.given_presses(since, anew)
        if not self.stands("card:main:0", 60):
            raise Gone("the app did not open on the scene")
        self.shell(f"run-as {self.pkg} mkdir -p files/neue-rs-preview/ai/guides")
        self.shell(f"run-as {self.pkg} cp /data/local/tmp/guide.json files/neue-rs-preview/{GUIDE}")

    def pid(self):
        return self.shell(f"pidof {self.pkg}").strip()

    def ended(self):
        """Ended as Android ends an app out of sight for its memory. Whether it was."""
        # Android ends only what it calls out of sight, which an app just put away is after a moment and not at once.
        for _ in range(3):
            # Android 8 knows no app by that name unless it is told whose.
            self.shell(f"am kill --user 0 {self.pkg}")
            time.sleep(3)
            if not self.pid():
                return True
        return False

    def turned(self, lying):
        # Which way it is held counts only while it does not turn by itself: said each time, as the walk says it just before.
        self.shell("settings put system accelerometer_rotation 0")
        self.shell(f"settings put system user_rotation {1 if lying else 0}")

    def way(self):
        """Which way Android has the screen, and what it goes by."""
        said = self.shell("dumpsys window displays")
        lines = [line.strip() for line in said.splitlines() if re.search(r"m(Current|Last|User)\w*(Rotation|Orientation)", line)]
        return "; ".join(dict.fromkeys(lines))[:900]

    def file(self, path):
        got = subprocess.run(["adb", "exec-out", f"run-as {self.pkg} cat files/neue-rs-preview/{path} 2>/dev/null"],
                             capture_output=True, timeout=60)
        return got.stdout or None

    def files(self, folder):
        return self.shell(f"run-as {self.pkg} ls files/neue-rs-preview/{folder} 2>/dev/null").split()

    def picture(self, name):
        with open(os.path.join(self.out, f"{name}.png"), "wb") as to:
            to.write(self.screencap("-p"))

    def memory(self):
        found = re.search(r"TOTAL PSS:\s+(\d+)|TOTAL\s+(\d+)", self.shell(f"dumpsys meminfo {self.pkg}"))
        return int(found[1] or found[2]) // 1024 if found else None

    def ticks(self):
        stat = self.shell(f"run-as {self.pkg} cat /proc/{self.pid()}/stat")
        rest = stat.rsplit(") ", 1)[-1].split()
        return int(rest[11]) + int(rest[12]) if len(rest) > 12 and rest[11].isdigit() else None

    def woken(self):
        """How many times each thread has woken, all told: a thread that sleeps gives the processor up once each time."""
        said = self.shell(f"run-as {self.pkg} sh -c 'cat /proc/{self.pid()}/task/*/status'")
        threads, name = {}, ""
        for line in said.splitlines():
            if line.startswith("Name:"):
                name = line.split(":", 1)[1].strip()
            elif line.startswith("voluntary_ctxt_switches:"):
                threads[name] = threads.get(name, 0) + int(line.split()[-1])
        return threads

    def holds(self):
        """What of the app's keeps the phone from sleeping, or will wake it."""
        found = []
        locks = self.shell("dumpsys power")
        found += [line.strip() for line in locks.splitlines() if "WAKE_LOCK" in line and "neue" in line]
        if "isForeground=true" in self.shell(f"dumpsys activity services {self.pkg}"):
            found.append("a service in the foreground")
        alarms = self.shell("dumpsys alarm")
        found += [line.strip() for line in alarms.splitlines() if re.search(r"(RTC|ELAPSED).*" + re.escape(self.pkg), line)]
        jobs = self.shell(f"dumpsys jobscheduler {self.pkg}")
        found += [line.strip() for line in jobs.splitlines() if re.match(r"\s*JOB #", line) and self.pkg in line]
        return found

    def ends_early(self):
        self.ends()

    def ends(self):
        with open(os.path.join(self.out, "batterystats.txt"), "w", encoding="utf-8") as to:
            to.write(self.shell(f"dumpsys batterystats {self.pkg}"))
        self.shell("dumpsys battery reset")
        with open(os.path.join(self.out, "meminfo.txt"), "w", encoding="utf-8") as to:
            to.write(self.shell(f"dumpsys meminfo {self.pkg}"))
        crashes = self.adb("logcat", "-d", "-b", "crash")
        with open(os.path.join(self.out, "logcat.txt"), "w", encoding="utf-8") as to:
            to.write(self.adb("logcat", "-d"))
        self.done = True
        self.cat.terminate()
        self.log.flush()
        return crashes.strip()


class StandIn(Phone):
    """The app over a folder on this computer, drawn on the processor."""

    pkg = "stand_in"

    def __init__(self, out, _):
        self.out, self.folder, self.model = out, tempfile.mkdtemp(prefix="neue-day-"), f"http://127.0.0.1:{PORT}/v1"
        self.size, self.app = (1080, 2201), None

    def does(self, line):
        self.app.stdin.write(line + "\n")
        self.app.stdin.flush()
        said = self.app.stdout.readline().rstrip("\n")
        if said.startswith("error") or not said:
            raise Gone(f"{line}: {said or 'the stand-in ended'}")
        return said

    def opens(self):
        program = os.path.join(HERE, "..", "..", "target", "debug", "examples", "stand_in")
        errors = open(os.path.join(self.out, "neue.txt"), "a", encoding="utf-8")
        words = [program, os.path.join(self.folder, "data"), *map(str, self.size), "2.625"]
        self.app = subprocess.Popen(words, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=errors, text=True)
        if self.app.stdout.readline().strip() != "ready":
            raise Gone("the stand-in did not open")

    def begins(self):
        scene = os.path.join(self.folder, "scene")
        shutil.copytree(os.path.join(FIXTURES, "builder"), scene, ignore=shutil.ignore_patterns("shots", "gestures"))
        with open(os.path.join(scene, "ai"), "w", encoding="utf-8") as to:
            to.write(self.model)
        self.opens()
        os.makedirs(os.path.join(self.folder, "data", "ai", "guides"), exist_ok=True)
        shutil.copy(os.path.join(FIXTURES, "reader", "guide.json"), os.path.join(self.folder, "data", GUIDE))

    def page(self):
        said = self.does("say")
        boxes = {n: tuple(map(int, at.split(","))) for n, at in re.findall(r"(\S+)=(-?\d+,-?\d+,-?\d+,-?\d+)(?= |$)", said)}
        size = re.search(r"page (\d+)x(\d+);", said)
        deck = re.search(r"main (\d+) extra (\d+) side (\d+);", said)
        return {
            "boxes": boxes,
            "form": re.match(r"form (.*?);", said)[1],
            "size": tuple(map(int, size.groups())),
            "frames": int(re.search(r"frames (\d+);", said)[1]),
            "total": sum(map(int, deck.groups())),
            "viewing": re.search(r"viewing (\S+);", said)[1],
            "addable": json.loads(re.search(r"addable=(\[.*?\]);", said)[1]),
        }

    def mark(self):
        return 0

    def met(self, _):
        met = self.does("met")
        return None if met == "nothing" else met

    def puts_back(self):
        """There is no system here to have changed."""

    def ends_early(self):
        """Nothing more to keep: what it said is in neue.txt already."""

    def wait(self, seconds):
        # Ended, it has nothing that time goes by for.
        if self.app.poll() is None:
            self.does(f"wait {int(seconds * 1000)}")

    def press(self, x, y):
        self.does(f"at down {x} {y}")
        self.does(f"at up {x} {y}")

    def double(self, x, y):
        self.press(x, y)
        self.does("wait 60")
        self.press(x, y)

    def swipe(self, x, y, to_x, to_y, ms=350):
        self.does(f"at down {x} {y}")
        for step in range(1, 11):
            self.does(f"at move {x + (to_x - x) * step // 10} {y + (to_y - y) * step // 10}")
            self.does(f"wait {ms // 10}")
        self.does(f"at up {to_x} {to_y}")

    def types(self, words):
        self.does(f"type {words}")

    def enter(self):
        self.does("key enter")

    def to_the_end(self):
        self.does("key end")

    def erases(self, letters):
        for _ in range(letters):
            self.does("key backspace")

    def back(self):
        self.does("back")

    def home(self, swiped=False):
        self.does("home")
        if swiped:
            self.ended()

    def in_front(self):
        return True

    def paper(self):
        return "#ffffff"

    def layers(self, name):
        pass

    def way(self):
        return ""

    def front(self):
        if self.app.poll() is None:
            self.does("front")
        else:
            self.opens()

    def pid(self):
        return "" if self.app.poll() is not None else str(self.app.pid)

    def ended(self):
        self.app.kill()
        self.app.wait()
        return True

    def turned(self, lying):
        self.does("held " + ("lying" if lying else "upright"))

    def file(self, path):
        try:
            with open(os.path.join(self.folder, "data", path), "rb") as of:
                return of.read()
        except FileNotFoundError:
            return None

    def files(self, folder):
        try:
            return os.listdir(os.path.join(self.folder, "data", folder))
        except FileNotFoundError:
            return []

    def picture(self, name):
        self.does("picture " + os.path.abspath(os.path.join(self.out, f"{name}.png")))

    def memory(self):
        with open(f"/proc/{self.app.pid}/status", encoding="utf-8") as of:
            return int(re.search(r"VmRSS:\s+(\d+)", of.read())[1]) // 1024

    def ends(self):
        self.app.kill()
        shutil.rmtree(self.folder)
        return ""


class Day:
    """The day, what is said of it, and what must still be there."""

    def __init__(self, phone, out, rounds, here):
        self.phone, self.out, self.rounds, self.here = phone, out, rounds, here
        self.failed, self.reds, self.away, self.began = 0, 0, 0, time.time()
        self.paper = self.seen = None
        # What the person has done, which every look at the app's files is held to.
        self.cards, self.asked, self.said, self.event = 70, [], [], []
        self.summary = open(os.path.join(out, "summary.md"), "w", encoding="utf-8")
        self.samples = open(os.path.join(out, "samples.csv"), "w", encoding="utf-8")
        self.samples.write("round,minutes,memory_mb,frames\n")

    def note(self, words):
        print(words, flush=True)
        self.summary.write(words + "\n")
        self.summary.flush()

    def held(self, right, words):
        if not right:
            self.failed += 1
        self.note(f"- ok: {words}" if right else f"- **failed: {words}**")

    def crashed(self, said):
        """The system's crash buffer, held to the app's own: what else crashed there is said, and is not the app's."""
        its = self.phone.pkg in said
        self.held(not its, f"the crash buffer: {said[:600]}" if its else "it did not crash")
        others = sorted(set(re.findall(r">>> (\S+) <<<|Process: ([\w.:]+)", said)))
        if said and not its:
            self.note("- what crashed beside it: " + (", ".join(one or two for one, two in others) or said[:200]))

    def white(self, when):
        """The paper as Android shows it: said where it is another than when it was last looked at, with whose layers are up."""
        if self.paper is None:
            return
        paper, was = self.phone.paper(), self.seen
        if paper == was:
            return
        self.seen = paper
        self.held(paper == self.paper, f"{when}: Android shows its paper as {paper}, and {was} until now")
        self.phone.layers(f"paper-{when.replace(' ', '-').replace(',', '')}")

    def step(self, name, does):
        """One thing done; one that cannot be is said, and the day goes on from the builder."""
        try:
            does()
        except Exception as why:  # whatever it is, a store that cannot be read among them, the day goes on and says so
            self.held(False, f"{name}: {why if isinstance(why, (Gone, subprocess.TimeoutExpired)) else repr(why)}")
            self.reds += 1
            if self.reds >= 12:
                raise Gone("twelve steps could not be done")
            if not self.phone.pid():
                self.phone.front()
                self.phone.wait(5)
            self.phone.picture("failed-%d" % self.failed)
            self.comes_home()
        # A question of Android's for a permission, the scanner and a turn are in steps of their own.
        self.white(f"after {name}, at {(time.time() - self.began) / 60:.0f} minutes")

    def comes_home(self):
        """The builder with nothing over it, its pool no higher than half the page."""
        for _ in range(6):
            if not self.phone.in_front():
                self.phone.front()
                self.phone.wait(3)
            # What lies over the page leaves the page's own names where they are: Ai's panel is known by its own.
            covered = any(name in self.phone.page()["boxes"] for name in ("shell:veil", "ai:name"))
            if self.phone.stands("shell:go:builder", 1) and not covered:
                self.phone.tap("shell:go:builder")
                if self.phone.stands("card:main:0", 3):
                    if self.phone.stands("dock:HALF", 1):
                        self.phone.tap("dock:HALF", 0.8)
                    return
            self.phone.back()
            self.phone.wait(1)
            if not self.phone.page()["boxes"]:
                self.phone.front()
                self.phone.wait(3)

    def opens_ai(self):
        """Ai's panel open. Its badge closes one that is: a tablet's stood open as the system ended the app, and did again (run 53131032619)."""
        if not any(self.phone.stands(name, 2) for name in ("ai:name", "ai:box")):
            self.phone.tap("ai:badge", 2)

    # What the person does.

    def builds(self, n):
        """The pool drawn up and down, a card read large, and one card more or one less in the deck."""
        phone = self.phone
        self.comes_home()
        l, t, r, b = phone.named("card:pool:0")
        x, low = (l + r) // 2, phone.page()["size"][1] * 9 // 10
        for _ in range(3):
            phone.swipe(x, low, x, t)
            phone.wait(0.4)
        for _ in range(3):
            phone.swipe(x, t, x, low)
            phone.wait(0.4)
        phone.wait(1)
        phone.tap("card:pool:0", 2)
        if phone.page()["viewing"] == "nothing":
            raise Gone("a tap on the pool's card did not open it large")
        phone.back()
        phone.wait(1)
        phone.tap("field:search")
        phone.types("a")
        phone.wait(1)
        phone.erases(1)
        phone.back()
        phone.wait(1)
        self.comes_home()
        rows = phone.page()["addable"]
        before = phone.page()["total"]
        name = f"card:pool:{rows[0]}" if n % 2 and rows else "card:main:0"
        l, t, r, b = phone.named(name)
        for _ in range(3):
            phone.double((l + r) // 2, (t + b) // 2)
            phone.wait(2)
            if phone.page()["viewing"] == "nothing":
                break
            # Two taps too far apart for one double-tap opened it: the emulator's doing.
            phone.back()
            phone.wait(1)
        wanted = before + 1 if name.startswith("card:pool") else before - 1
        self.cards = phone.page()["total"]
        self.held(self.cards == wanted, f"round {n}: the deck held {before} cards and holds {self.cards}")

    def decks(self, n):
        """The library, a deck looked for, and drawn up and down."""
        phone = self.phone
        self.comes_home()
        phone.tap("shell:go:decks")
        phone.tap("decks:find")
        phone.types("de")
        phone.wait(1)
        if not phone.stands(f"decks:row:{DECK}"):
            raise Gone("the deck is not found by its name")
        phone.erases(2)
        phone.back()
        phone.wait(1)
        self.comes_home()

    def reads(self, n):
        """The guide opened from the builder and read through."""
        phone = self.phone
        self.comes_home()
        phone.tap("action:guide", 3)
        l, t, r, b = phone.named("scroll:dialog:reader")
        x = (l + r) // 2
        for _ in range(8):
            phone.swipe(x, t + (b - t) * 4 // 5, x, t + (b - t) // 5)
            phone.wait(0.7)
        if n == 1:
            phone.picture("guide")
        phone.back()
        phone.wait(1)
        self.comes_home()

    def duels(self, n):
        """The duel in play, a move or two on, and something said at the table."""
        phone = self.phone
        phone.more("duel")
        if not phone.stands("duel:table", 4):
            phone.tap("duel:bar:new")
            # Both sides, whose dice are thrown: a first duel is offered as a test hand, and an older app asks nothing.
            if phone.stands("duel:setup:who:1", 2):
                phone.tap("duel:setup:who:1")
            phone.tap("duel:setup:deal", 6)
            # Both throw again where they tie.
            for _ in range(6):
                for seat in (0, 1):
                    phone.tap(f"duel:dice:{seat}", 6)
                if phone.stands("duel:opening:first", 3):
                    break
            else:
                raise Gone("the dice were not thrown")
            phone.tap("duel:opening:first")
        # A tablet's table has every phase to press, and a phone's the next one alone.
        for named in ("duel:phase:1", "duel:phase:2"):
            phone.tap(named if named in phone.page()["boxes"] else "duel:phase:next")
        phone.tap("duel:bar:command")
        phone.types(f"say day {n} at the table")
        phone.wait(1)
        phone.enter()
        phone.wait(1.5)
        self.said.append(f"day {n} at the table")
        if phone.stands("duel:spot:shut", 1):
            phone.tap("duel:spot:shut")
        if n in (1, self.rounds):
            phone.picture(f"duel-{n}")
        phone.tap("duel:phase:end")
        phone.back()
        phone.wait(1)
        self.comes_home()

    def asks(self, n):
        """Ai asked, and its answer read; in every third round the app is behind another while it answers."""
        phone = self.phone
        self.opens_ai()
        phone.tap("ai:box")
        words = f"How many lanterns on day {n}"
        phone.types(words)
        phone.wait(1)
        phone.tap("ai:send", 2)
        self.asked.append(words)
        if n % 3 == 0:
            phone.home()
            self.away += 1
            phone.wait(12)
            phone.front()
        phone.wait(8)
        if not phone.stands("ai:answer:28", 25):
            raise Gone("Ai's answer is not on the page")
        phone.back()
        phone.wait(1)
        self.comes_home()

    def waits_for(self, n):
        """Ai asked for something long, and another app used for the five minutes it takes: the answer is whole all the same."""
        phone = self.phone
        self.opens_ai()
        phone.tap("ai:box")
        words = f"Count the lanterns of day {n} and take your time"
        phone.types(words)
        phone.wait(1)
        since = phone.mark()
        phone.tap("ai:send", 2)
        self.asked.append(words)
        phone.home()
        self.away += 1
        phone.wait(240)
        self.held(phone.pid() and not phone.says("NeueAi", "answered out of sight", since, 1), f"round {n}: four minutes out of sight, Ai is still at it")
        self.held(phone.says("NeueAi", "answered out of sight", since, 120), f"round {n}: an answer of five minutes ends out of sight")
        phone.front()
        phone.wait(5)
        self.held(phone.stands("ai:answer:28", 25), f"round {n}: and it is on the page, whole")
        phone.back()
        phone.wait(1)
        self.comes_home()

    def prepares(self, n):
        """An event's name written on, a word a round."""
        phone = self.phone
        phone.tap("shell:go:prep")
        if not self.event:
            phone.tap("prep:new")
        phone.tap("prep:in:name")
        # A finger in the middle of a name of some length is in the middle of its words (run 53125914965).
        phone.to_the_end()
        word = f"d{n}"
        phone.types(word)
        phone.wait(1)
        self.event.append(word)
        phone.back()
        phone.wait(1)
        self.comes_home()

    def reminded(self, n):
        """The scanner, with the camera refused for good: the app says where to allow it, and goes on."""
        phone = self.phone
        since = phone.mark()
        phone.more("import")
        phone.tap("menu:import:camera", 3)
        # The stand-in has no camera to refuse.
        if not self.here:
            said = phone.says("NeueAsk", "camera: The camera could not be opened", since, 15)
            self.held(said, f"round {n}: refused the camera, the scanner says where to allow it")
        self.comes_home()

    def rotates(self):
        phone = self.phone
        for wanted in ("phone lying down", "phone upright"):
            phone.more("rotate")
            phone.wait(4)
            if phone.page()["form"] != wanted:
                raise Gone(f"it is a {phone.page()['form']}, and not a {wanted}")
        self.note("- ok: More's Rotate laid it down, and let it follow the phone")

    def turns(self, n):
        """The phone laid down and stood up again."""
        phone = self.phone
        phone.turned(True)
        phone.wait(4)
        lying = phone.page()["form"]
        if lying != "phone lying down":
            self.note(f"- round {n}: Android's own words on the turn: {phone.way()}")
        # A whole card, or more than half of one: on the strip left of a row that is scrolled away a finger drawn is a press, and opens the
        # card (the same run).
        whole = [name for name, (l, t, r, b) in phone.page()["boxes"].items() if name.startswith("card:pool:") and b - t > r - l]
        pool = min(whole, default="card:main:0")
        # From its middle: a finger that begins at the foot of the screen is Android's own, and puts the app away.
        l, t, r, b = phone.named(pool)
        phone.swipe((l + r) // 2, (t + b) // 2, (l + r) // 2, t - (b - t) // 2)
        phone.wait(1)
        phone.turned(False)
        phone.wait(4)
        up = phone.page()
        self.held(lying == "phone lying down" and up["form"] == "phone upright" and up["total"] == self.cards,
                  f"round {n}: turned, it was a {lying} and is a {up['form']} again, with {up['total']} cards")

    # What is looked at.

    def sessions(self):
        out = []
        for name in self.phone.files("ai/sessions"):
            out.append((self.phone.file(f"ai/sessions/{name}") or b"").decode("utf-8", "replace"))
        return out

    def kept(self, when):
        """The app out of sight: all that was done is in its files."""
        phone = self.phone
        with tempfile.TemporaryDirectory() as folder:
            for end in ("", "-wal"):
                data = phone.file(STORE + end)
                if data:
                    with open(os.path.join(folder, STORE + end), "wb") as to:
                        to.write(data)
            store = sqlite3.connect(os.path.join(folder, STORE))
            row = store.execute("SELECT main, extra, side FROM deckEntity WHERE id = ?", (DECK,)).fetchone()
            cards = sum(len(re.findall(r"\d+", part or "")) for part in row) if row else None
            kept = " ".join(str(value) for (value,) in store.execute("SELECT prefValue FROM preferenceEntity"))
            store.close()
        duel = (phone.file("duel/current.json") or b"").decode("utf-8", "replace")
        talks = "\n".join(self.sessions())
        lost = [f"the deck's cards ({cards} of {self.cards})"] if cards != self.cards else []
        lost += [f"said at the table: {words}" for words in self.said if words not in duel]
        lost += [f"asked of Ai: {words}" for words in self.asked if words not in talks]
        # The whole of it, each word behind the one before: by themselves d1 would be found in d11, and one between two others too.
        if (whole := "".join(self.event)) not in kept:
            lost.append(f"written in the event's name: {whole}")
        self.held(not lost, f"{when}: " + ("lost: " + "; ".join(lost) if lost else
                  f"{cards} cards, {len(self.said)} lines of a duel, {len(self.asked)} questions and {len(self.event)} words of an event are kept"))

    def rests(self, when):
        """A minute with nobody there, after the minute the app takes to rest."""
        phone = self.phone
        self.comes_home()
        phone.wait(1 if self.here else 75)
        before = phone.page()["frames"]
        phone.wait(1 if self.here else 60)
        drew = phone.page()["frames"] - before
        memory = phone.memory()
        if not self.here:
            self.held(drew <= DRAWS, f"{when}: at rest it drew {drew} frames in a minute")
        self.held(memory is not None, f"{when}: it holds {memory} MB at rest")
        return memory

    def sleeps(self, n):
        """A minute out of sight, measured."""
        phone = self.phone
        if self.here:
            return
        phone.wait(15)
        ticks, woken = phone.ticks(), phone.woken()
        phone.wait(60)
        after, times = phone.ticks(), phone.woken()
        if ticks is None or after is None or not woken or not times:
            self.held(False, f"round {n}: what it does out of sight could not be read")
            return
        used = after - ticks
        by = {name: count - woken.get(name, 0) for name, count in times.items() if count > woken.get(name, 0)}
        most = ", ".join(f"{name} {count}" for name, count in sorted(by.items(), key=lambda it: -it[1])[:6])
        woke = sum(by.values())
        self.held(used <= TICKS, f"round {n}: out of sight it took {used} hundredths of a second of the processor in a minute")
        self.held(woke <= WAKES, f"round {n}: out of sight its threads woke {woke} times in a minute ({most or 'none'})")
        holds = phone.holds()
        self.held(not holds, f"round {n}: " + (f"it holds the phone awake: {'; '.join(holds)[:400]}" if holds else
                  "no lock, alarm, job or service of it holds the phone awake"))

    def leaves(self, n, ends):
        """Half a message written, and the app put away; in two rounds the system ends it there. Back, the words are too."""
        phone = self.phone
        half = f"Half a question of day {n}"
        self.opens_ai()
        if ends == "new":
            phone.tap("ai:more")
            phone.tap("ai:directory:row:0")
        phone.tap("ai:box")
        phone.types(half)
        phone.wait(1)
        # In the first of them it is ended at once, as Android ends one swiped away from the recent apps (B1435).
        phone.home(swiped=ends == "new")
        self.away += 1
        phone.wait(4)
        unsent = (phone.file("ai/run/unsent.json") or b"").decode("utf-8", "replace")
        self.held(half in unsent, f"round {n}: what was half written to Ai is kept as the app is put away")
        self.kept(f"round {n}, out of sight")
        if n % 5 == 0:
            self.sleeps(n)
        if ends:
            self.held(phone.ended(), f"round {n}: the system ended the process out of sight")
        phone.front()
        phone.wait(5)
        if not ends:
            self.white(f"round {n}, brought back")
        if ends:
            self.held(phone.stands("card:main:0", 30) and phone.page()["total"] == self.cards,
                      f"round {n}: opened again in a new process with {phone.page()['total']} cards")
            self.white(f"round {n}, opened again after its end")
            self.opens_ai()
            if ends == "kept":
                # Its words wait with the conversation they were written to, the newest there is.
                phone.tap("ai:more")
                phone.tap("ai:directory:scope:2")
                phone.tap("ai:directory:row:0")
                phone.tap("ai:directory:open")
            phone.picture(f"after-its-end-{n}")
        phone.tap("ai:send", 10)
        self.asked.append(half)
        if not phone.stands("ai:answer:28", 25):
            raise Gone("what was half written was not sent, or not answered")
        found = any(half in talk for talk in self.sessions())
        self.held(found, f"round {n}: what was half written is sent whole" + (" by the process after" if ends else ""))
        phone.back()
        phone.wait(1)
        self.comes_home()

    def lives(self):
        phone = self.phone
        phone.begins()
        phone.wait(3)
        self.held(phone.stands("card:main:0", 60), "opened on the made-up scene")
        phone.picture("begins")
        self.paper = self.seen = phone.paper()
        # Kept upright until More's Rotate says otherwise twice: Landscape, then Auto, which follows the phone.
        self.step("Rotate", self.rotates)
        if self.failed:
            raise Gone("the phone does not turn as it is held: an hour of it would say nothing")
        warm = None
        # Ended early, so that the rest of the day is one process's: what it holds is read once that has done two rounds.
        first, last = min(3, self.rounds // 2), min(5, self.rounds - 1)
        for n in range(1, self.rounds + 1):
            self.note(f"\n### Round {n}, at {(time.time() - self.began) / 60:.0f} minutes\n")
            self.step("the builder", lambda n=n: self.builds(n))
            self.step("the library", lambda n=n: self.decks(n))
            self.step("the guide", lambda n=n: self.reads(n))
            self.step("a duel", lambda n=n: self.duels(n))
            self.step("Ai", lambda n=n: self.asks(n))
            if n == last + 1 and not self.here:
                self.step("a long answer", lambda n=n: self.waits_for(n))
            self.step("Prep", lambda n=n: self.prepares(n))
            if n % 4 == 1:
                self.step("the scanner", lambda n=n: self.reminded(n))
            if n % 4 == 2:
                self.step("the turn", lambda n=n: self.turns(n))
            self.step("away", lambda n=n: self.leaves(n, {first: "new", last: "kept"}.get(n)))
            page = phone.page()
            self.samples.write(f"{n},{(time.time() - self.began) / 60:.1f},{phone.memory()},{page['frames']}\n")
            self.samples.flush()
            if n == min(last + 2, self.rounds):
                warm = self.rests("once warm")
        end = self.rests("after the day")
        phone.picture("ends")
        phone.home()
        phone.wait(4)
        self.kept("the day's end")
        self.note(f"\n### The day\n\n- {(time.time() - self.began) / 60:.0f} minutes; put away {self.away} times")
        self.held(self.away >= self.rounds, f"put away and brought back {self.away} times")
        if warm and end:
            self.held(self.here or end - warm <= GROWS_MB, f"it held {warm} MB at rest once warm, and {end} MB after the day")
        crashes = phone.ends()
        self.crashed(crashes)


def hears_at_the_port():
    try:
        socket.create_connection(("127.0.0.1", PORT), 1).close()
        return True
    except OSError:
        return False


def serves(out, seconds):
    """The made-up model, once it answers. Another's at its port, left from a walk before, would be asked in its place: refused."""
    if hears_at_the_port():
        raise SystemExit(f"something else answers at port {PORT} already, where the made-up model is to")
    model = subprocess.Popen([sys.executable, os.path.join(HERE, "walk-model.py"), str(PORT), str(seconds), os.path.join(out, "model.txt")])
    end = time.time() + 30
    while not hears_at_the_port():
        if model.poll() is not None or time.time() > end:
            model.kill()
            raise SystemExit(f"the made-up model does not answer at port {PORT}")
        time.sleep(0.2)
    return model


def walks(out, seconds, makes, day_of, title, last):
    """A whole walk on the phone `makes` gives: what it does and says is `day_of`'s. Whatever ends it, its last line is said, what the
    phone said is kept, and the phone's settings are as they were."""
    os.makedirs(out, exist_ok=True)
    model = serves(out, seconds)
    phone, right = None, False
    summary = os.path.join(out, "summary.md")
    try:
        try:
            phone = makes()
        except (Gone, OSError, ValueError, subprocess.TimeoutExpired) as why:
            print(f"the phone was not made ready: {why}", flush=True)
            with open(summary, "w", encoding="utf-8") as to:
                to.write(f"- **failed: the phone was not made ready: {why}**\n")
        else:
            day = day_of(phone)
            day.note(title(phone))
            try:
                day.lives()
            except Exception as why:
                day.held(False, f"it ends here: {why if isinstance(why, (Gone, subprocess.TimeoutExpired)) else repr(why)}")
                # What the app said is wanted most of a walk that ended early.
                try:
                    phone.ends_early()
                except (OSError, subprocess.TimeoutExpired) as why:
                    print(f"nothing more to keep: {why}", flush=True)
            right = last(day)
            day.summary.close()
    finally:
        if phone:
            phone.puts_back()
        model.kill()
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, encoding="utf-8") as of, open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as to:
            to.write(of.read())
    return right


def main():
    asked = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    asked.add_argument("out")
    asked.add_argument("--apk")
    asked.add_argument("--here", action="store_true")
    asked.add_argument("--rounds", type=int, default=20)
    given = asked.parse_args()
    if given.here == bool(given.apk):
        asked.error("one of --apk and --here")
    if not given.here:
        emulator_or_nothing()

    def last(day):
        day.note(f"\n{day.failed} failed." if day.failed else "\nAll of it held.")
        return not day.failed

    right = walks(given.out, 2 if given.here else 8, lambda: (StandIn if given.here else Emulator)(given.out, given.apk),
                  lambda phone: Day(phone, given.out, given.rounds, given.here),
                  lambda _: "## A long day on a phone, in the Rust app\n", last)
    sys.exit(0 if right else 1)


if __name__ == "__main__":
    main()
