#!/usr/bin/env python3
"""Day 6 of the week (docs/release/kais-week.md): the new Neue over the old one on a tablet or a phone, line by line, as far as an emulator goes.

    day_six.py <out> --kotlin <the old .apk> --rust <the new .apk under its id> --home <a folder Kotlin wrote>    on an emulator alone
    day_six.py <out> --here <the stand-in> --home <a folder Kotlin wrote> [--tablet]                              lines 5 to 9, on this computer

The old app is given a made-up folder with something in every place it keeps (stores.sh --home), and a synced folder in which a made-up PC has
been. Then the page is done: it is read by the words on the screen, as whoever has the page before them reads it, in the old app and in the new one
alike; the new one under its own name tells a walk nothing else. What could not be tried is said as not tried, and is no yes. A picture of every line is kept, for a person to
look at: that letters can be read, no script says.

It removes Neue and every deck in it first, so it goes on nothing but an emulator (tools/android/emulator-only.sh). Line 3's cable or cloud and line 10's take
are not here (rust/crates/neue-android/takes.py has the takes), and a card tilted is held to being shown large alone.
"""
import argparse
import hashlib
import html
import io
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import zipfile

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
APP = "com.kaiharimoto.mastertool"
DOOR = f"{APP}/{APP}.MainActivity"
PLACE = "/sdcard/Documents/Neue"
PC = "dfffffffffff1"
CARD = 900_000_001
PAGES = ("Builder", "Decks", "Siding", "Format", "Prep", "Settings")
RIGHTS = ("CAMERA", "RECORD_AUDIO", "POST_NOTIFICATIONS")


class Gone(Exception):
    """A line that cannot go on."""


class Screen:
    """What stands on the screen, in words, and a finger on it. A thing is its words, its kind, where it is, and whether it can be pressed."""

    def words(self):
        raise NotImplementedError

    def sees(self, pattern, seconds=10):
        """The last thing whose words are `pattern`, which is the one on top; None after so many seconds. A screen that could not be read,
        as Android has it while something on it moves, is no screen without the thing: it is read again, for a minute at most."""
        end = time.time() + seconds
        while True:
            words = self.words()
            if not words and time.time() < end + 60:
                continue
            found = [one for one in words if re.fullmatch(pattern, one[0], re.S) and one[2][3] - one[2][1] >= 12]
            if found:
                return found[-1]
            if time.time() > end:
                return None
            self.wait(0.7)

    def reaches(self, pattern):
        """`pattern`, the page drawn up under a finger until it stands clear of what is along the screen's foot."""
        wide, tall = self.size()
        for _ in range(6):
            one = self.sees(pattern, 1)
            if one and one[2][3] < tall * 0.9:
                return one
            self.swipe(wide // 2, tall * 7 // 10, wide // 2, tall * 4 // 10)
            self.wait(1.2)
        return self.sees(pattern, 1)

    def press(self, pattern, seconds=10, then=1.5, topmost=False):
        """A finger on `pattern`: the last of its words, which is the one on top of the others, or the `topmost`, nearest the screen's head."""
        one = self.sees(pattern, seconds)
        if one and topmost:
            one = min((w for w in self.words() if re.fullmatch(pattern, w[0], re.S) and w[2][3] - w[2][1] >= 12), key=lambda w: (w[2][1], w[2][0]), default=one)
        if not one:
            raise Gone(f"no \"{pattern}\" on the screen, which has: {'; '.join(dict.fromkeys(w[:40] for w, *_ in self.words()))[:500]}")
        l, t, r, b = one[2]
        self.tap((l + r) // 2, (t + b) // 2)
        self.wait(then)
        return one

    def topic(self, name):
        """Settings › Data & offline › `name`. On a phone the topics are behind a word of their own."""
        self.press("Settings")
        if self.sees("Topics", 2):
            self.press("Topics")
        if not self.sees(re.escape(name), 1):
            self.press("Data & offline")
        self.press(re.escape(name))
        if self.sees("Done", 1):
            self.press("Done")

    def syncs(self):
        """Sync now, and what the page says of it once it is done."""
        self.topic("Device sync")
        self.reaches("Sync now")
        was = self.sees(r"(Status, )?Synced at .*", 1)
        self.press("Sync now")
        self.wait(2)
        for _ in range(60):
            if not self.sees(r"(Status, )?Syncing.*", 0) and self.sees("Sync now", 1):
                # A reader has the row's words in one, after its name.
                one = self.sees(r"Status[, ].{12,}|Synced at .*", 1)
                said = one and re.search(r"Synced at .*", one[0], re.S)
                return said[0] if said else one[0] if one else "nothing"
            self.wait(1)
        raise Gone(f"the sync did not end; before it the page said {was and was[0]}")

    def clear(self):
        """The first start's questions put off, and what stands over the page put away."""
        for _ in range(6):
            if self.sees("Later|Not now|Skip", 1):
                self.press("Later|Not now|Skip")
            elif self.sees("Ask .*", 0) and self.sees("Send", 0) and self.size()[0] < self.size()[1]:
                # Ai over the page, as on a phone. Beside it, on a tablet, it stands in nobody's way, and Back would leave the app.
                self.back()
                self.wait(1)
            else:
                return


class Emulator(Screen):
    here = False

    def __init__(self, out):
        said = subprocess.run(["bash", f"{ROOT}/tools/android/emulator-only.sh"], capture_output=True, text=True, timeout=120)
        if said.returncode or not said.stdout.strip():
            sys.stderr.write(said.stderr)
            raise SystemExit(2)
        os.environ["ANDROID_SERIAL"] = said.stdout.strip()
        self.out = out
        self.shell("settings put global hide_error_dialogs 1; settings put system screen_off_timeout 1800000")

    def adb(self, *words, seconds=300):
        came = subprocess.run(["adb", *words], capture_output=True, timeout=seconds)
        return (came.stdout + came.stderr).decode("utf-8", "replace").replace("\r", "")

    def shell(self, words):
        return self.adb("shell", words)

    def bytes(self, path):
        return subprocess.run(["adb", "exec-out", f"cat '{path}'"], capture_output=True, timeout=300).stdout

    def wait(self, seconds):
        time.sleep(seconds)

    def words(self):
        for _ in range(4):
            said = self.shell("rm -f /sdcard/six.xml; uiautomator dump /sdcard/six.xml > /dev/null 2>&1; cat /sdcard/six.xml 2> /dev/null")
            found = []
            for node in re.findall(r"<node [^>]*>", said):
                of = {k: html.unescape(v) for k, v in re.findall(r'([\w-]+)="([^"]*)"', node)}
                at = re.fullmatch(r"\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]", of.get("bounds", ""))
                # What opens more ends in dots on the screen, which a person does not read out.
                for words in dict.fromkeys(re.sub(r" ?(…|\.\.\.)$", "", of.get(name, "")) for name in ("text", "content-desc")):
                    if words and at:
                        found.append((words, of.get("class", ""), tuple(map(int, at.groups())), of.get("enabled") != "false"))
            # The emulator's own slowness, waited out as a person does: it stands over everything (run 51838869589).
            wait = next((at for words, _, at, _ in found if words == "Wait"), None)
            if wait and any("responding" in words for words, *_ in found):
                self.tap((wait[0] + wait[2]) // 2, (wait[1] + wait[3]) // 2)
                time.sleep(5)
            elif found:
                return found
            else:
                time.sleep(2)
        return []

    def tap(self, x, y):
        self.shell(f"input tap {x} {y}")

    def swipe(self, x, y, to_x, to_y):
        self.shell(f"input swipe {x} {y} {to_x} {to_y} 500")

    def types(self, words):
        self.shell(f"input text '{words}'")

    def back(self):
        self.shell("input keyevent KEYCODE_BACK")

    def home(self):
        self.shell("input keyevent KEYCODE_HOME")

    def front(self):
        self.shell(f"am start -n {DOOR}")

    def ended(self):
        self.shell(f"am force-stop {APP}")

    def letters(self, large):
        self.shell(f"settings put system font_scale {large}")

    def size(self):
        return tuple(map(int, re.findall(r"(\d+)x(\d+)", self.shell("wm size"))[-1]))

    def picture(self, name):
        with open(f"{self.out}/{name}.png", "wb") as to:
            to.write(subprocess.run(["adb", "exec-out", "screencap", "-p"], capture_output=True, timeout=120).stdout)

    def stands(self):
        """Who has the screen, and what the system says ended badly: for whoever reads that a line could not go on."""
        front = re.search(r"topResumedActivity=.*?(\S+/\S+)", self.shell("dumpsys activity activities"))
        # Each program that ended badly, and Neue's alone said: what `adb root` ends is there too.
        crashed = "\n".join(one for one in self.adb("logcat", "-d", "-b", "crash").split("FATAL EXCEPTION") if APP in one).strip()
        return f"  in front: {front[1] if front else 'nobody'}; " + (f"Neue crashed: {crashed[:1200]}" if crashed else "Neue did not crash")

    # ---- what only a phone has

    def version(self):
        return (re.search(r"versionName=(\S+)", self.shell(f"dumpsys package {APP}")) or [None, ""])[1]

    def allowed(self):
        said = self.shell(f"dumpsys package {APP}")
        return {right for right in RIGHTS if re.search(rf"android\.permission\.{right}: granted=true", said)}

    def place(self, folder):
        """The synced folder as it is now, in `folder` on this computer."""
        shutil.rmtree(folder, ignore_errors=True)
        self.adb("pull", PLACE, folder)
        return folder

    def calls(self, picture):
        """Somebody calls, it is answered, and hung up."""
        said = self.adb("emu", "gsm", "call", "5550100")
        if "OK" not in said:
            return f"the emulator takes no call: {said.strip()[:120]}"
        self.wait(5)
        self.picture(picture)
        if "mCallState=1" not in self.shell("dumpsys telephony.registry"):
            return "the call did not ring"
        self.shell("input keyevent KEYCODE_CALL")
        self.wait(4)
        up = "mCallState=2" in self.shell("dumpsys telephony.registry")
        self.adb("emu", "gsm", "cancel", "5550100")
        self.wait(3)
        return None if up else "the call was not answered"


class StandIn(Screen):
    """The new app over the made-up folder on this computer (rust/crates/neue-android/examples/stand_in.rs)."""

    here = True

    def __init__(self, out, program, folder, version, tablet):
        self.shape = (2560, 1600, 2.0) if tablet else (1080, 2201, 2.625)
        self.out, self.program, self.folder, self.now = out, program, folder, version
        self.app, self.large = None, "1"

    def does(self, line):
        self.app.stdin.write(line + "\n")
        self.app.stdin.flush()
        said = self.app.stdout.readline().rstrip("\n")
        if said.startswith("error"):
            raise Gone(f"{line}: {said}")
        return said

    def front(self):
        if self.app and self.app.poll() is None:
            self.does("front")
            return
        env = dict(os.environ, NEUE_TAKES_OVER=self.now)
        self.app = subprocess.Popen([self.program, self.folder, *map(str, self.shape)], env=env, text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                    stderr=open(f"{self.out}/stand-in.txt", "a"))
        if self.app.stdout.readline().strip() != "ready":
            raise Gone("the stand-in did not open")

    def ended(self):
        self.app.kill()
        self.app.wait()

    def wait(self, seconds):
        self.does(f"wait {int(seconds * 1000)}")

    def words(self):
        found = []
        for one in self.does("words").split("\x1e"):
            of = one.split("\x1f")
            if len(of) == 3:
                found.append((of[2], of[0].removesuffix("off"), tuple(map(int, of[1].split(","))), not of[0].endswith("off")))
        return found

    def tap(self, x, y):
        self.does(f"at down {x} {y}")
        self.does(f"at up {x} {y}")

    def swipe(self, x, y, to_x, to_y):
        self.does(f"at down {x} {y}")
        for step in range(1, 11):
            self.does(f"at move {x + (to_x - x) * step // 10} {y + (to_y - y) * step // 10}")
            self.does("wait 40")
        self.does(f"at up {to_x} {to_y}")

    def types(self, words):
        self.does(f"type {words}")

    def back(self):
        self.does("back")

    def home(self):
        self.does("home")

    def letters(self, large):
        self.does(f"letters {large}")

    def size(self):
        return self.shape[:2]

    def picture(self, name):
        self.does(f"picture {self.out}/{name}.png")

    def stands(self):
        return f"  the stand-in {'runs' if self.app and self.app.poll() is None else 'has ended'}"

    def version(self):
        return self.now

    def place(self, folder):
        return shutil.copytree(self.synced, folder, dirs_exist_ok=True)

    def calls(self, picture):
        # What of a call the app itself meets: it is out of sight, and comes back.
        self.home()
        self.wait(3)
        self.front()
        return None


def blob(folder, held):
    name = hashlib.sha256(held).hexdigest()
    with open(f"{folder}/blobs/{name}", "wb") as to:
        to.write(held)
    return name


def been(folder, at, decks):
    """The made-up PC's side of the synced folder, on the new Neue already (day 5): what it holds, and its list."""
    folder = f"{folder}/NeueMasterTool"
    os.makedirs(f"{folder}/blobs", exist_ok=True)
    os.makedirs(f"{folder}/devices", exist_ok=True)
    items = {f"decks/{ident}.json": {"hash": blob(folder, json.dumps({"name": name, "main": cards}).encode()), "at": at, "device": PC}
             for ident, (name, cards) in decks.items()}
    with open(f"{folder}/devices/{PC}.json", "w") as to:
        json.dump({"device": PC, "name": "Made-up PC", "at": at, "items": items, "format": 1, "app": "1.90.0"}, to)


class Six:
    def __init__(self, phone, args):
        self.phone, self.args, self.out = phone, args, args.out
        self.failed, self.untried, self.lines = 0, 0, []
        self.pc = {"d-pc-one": ("Moss", [CARD, CARD, CARD + 1]), "d-pc-two": ("Reed", [CARD + 2, CARD + 3])}

    def note(self, words):
        print(words, flush=True)
        with open(f"{self.out}/summary.md", "a", encoding="utf-8") as to:
            to.write(words + "\n")

    def held(self, right, words):
        self.failed += not right
        self.note(f"- {words}" if right else f"- **FAILED: {words}**")
        return right

    def skip(self, words):
        self.untried += 1
        self.note(f"- not tried: {words}")

    def line(self, n, does):
        """One line of the page. Whether it could be gone through to its end."""
        self.note(f"\n### Line {n}" if str(n)[0].isdigit() else f"\n### {n}")
        try:
            does()
            return True
        except (Gone, OSError, subprocess.TimeoutExpired) as why:
            self.held(False, f"it could not go on: {why}")
            self.phone.picture(f"{n}-stopped".replace(" ", "-"))
            self.note(self.phone.stands())
            # What stood open over the page is put away, and Neue in front, for the next line.
            self.phone.back()
            self.phone.wait(2)
            self.phone.front()
            self.phone.wait(3)
            return False

    # ---- the day before

    def made_up(self, folder):
        """The made-up folder as Android gives it to an app: its files, and its library apart."""
        shutil.copytree(self.args.home, f"{folder}/files")
        os.makedirs(f"{folder}/databases")
        os.rename(f"{folder}/files/kai_master_tool.db", f"{folder}/databases/kai_master_tool.db")
        # What it agreed with a place that was never there, and what says that a desk runs on it.
        for gone in ("sync", "neue.lock", "last-crash.txt"):
            at = f"{folder}/files/{gone}"
            shutil.rmtree(at) if os.path.isdir(at) else os.path.exists(at) and os.remove(at)
        with sqlite3.connect(f"{folder}/databases/kai_master_tool.db") as library:
            return {name for name, in library.execute("select name from deckEntity")}

    def decks(self, when, want):
        """The page Decks has every deck there is: read as a person does, a screen at a time."""
        phone = self.phone
        phone.press("Decks", then=2)
        phone.picture(f"decks-{when}")
        seen, missing = "", set(want)
        for _ in range(8):
            now = "\n".join(words for words, *_ in phone.words())
            missing -= {name for name in missing if name in now}
            if not missing or now == seen or phone.here:
                break
            seen = now
            wide, tall = phone.size()
            phone.swipe(wide // 2, tall * 3 // 4, wide // 2, tall // 3)
            phone.wait(1.5)
        # A deck of a web stands on Format alone.
        if missing:
            phone.press("Format", then=2)
            now = "\n".join(words for words, *_ in phone.words())
            missing -= {name for name in missing if name in now}
        self.held(not missing, f"{when}: every deck is there, {len(want)} of them" if not missing else f"{when}: missing on Decks and on Format: {sorted(missing)}")

    def evening(self):
        phone, folder = self.phone, tempfile.mkdtemp(prefix="neue-six-")
        self.names = self.made_up(f"{folder}/app")
        synced = f"{folder}/place"
        been(synced, int(time.time() * 1000) - 3_600_000, self.pc)
        if phone.here:
            shutil.rmtree(phone.folder, ignore_errors=True)
            shutil.move(f"{folder}/app", phone.folder)
            phone.synced = synced
            return self.note("- the stand-in begins at line 5, on the folder as the old app left it")
        # With a network both apps would fetch every card there is: the pictures are to hold nothing but what is made up.
        alone = subprocess.run(["bash", f"{ROOT}/tools/android/no-network.sh"], capture_output=True, text=True, timeout=120)
        if alone.returncode:
            raise Gone(alone.stderr.strip())
        phone.adb("uninstall", APP)
        put = phone.adb("install", self.args.kotlin)
        if "Success" not in put:
            raise Gone(f"the old app was not installed: {put.strip()[-300:]}")
        for right in RIGHTS:
            phone.shell(f"pm grant {APP} android.permission.{right}")
        # Once by itself, so that Android has made its folder; then the made-up one in its place, as its own.
        phone.front()
        phone.wait(25)
        phone.ended()
        phone.adb("root")
        phone.adb("wait-for-device")
        phone.wait(2)
        with tempfile.NamedTemporaryFile(suffix=".tar") as tar:
            subprocess.run(["tar", "-C", f"{folder}/app", "-cf", tar.name, "files", "databases"], check=True)
            phone.adb("push", tar.name, "/data/local/tmp/six.tar")
        at = f"/data/data/{APP}"
        owner = phone.shell(f"stat -c %u:%g {at}").strip()
        said = phone.shell(f"rm -rf {at}/files {at}/databases && tar -C {at} -xf /data/local/tmp/six.tar && chown -R {owner} {at}/files {at}/databases "
                           f"&& restorecon -R {at} && rm /data/local/tmp/six.tar && echo laid")
        if "laid" not in said:
            raise Gone(f"the made-up folder was not laid: {said.strip()[-300:]}")
        phone.shell("rm -rf /sdcard/Documents/Neue; mkdir -p /sdcard/Documents")
        phone.adb("push", synced, PLACE)
        phone.front()
        phone.wait(20)
        phone.clear()
        self.decks("the old app", self.names)
        phone.topic("Device sync")
        phone.press("Folder")
        phone.press("Choose folder|Change", then=4)
        for word in ("Documents", "Neue"):
            if phone.sees(word, 6):
                phone.press(word, then=2)
        phone.press("(?i)use this folder", then=2)
        phone.press("(?i)allow", then=6)
        phone.picture("0-synced-folder")
        self.held(True, f"the old Neue, {phone.version()}, on a made-up folder and a synced one a made-up PC has been in")

    # ---- the page

    def one(self):
        said = self.phone.syncs()
        self.phone.picture("1-synced")
        self.held(said.startswith("Synced at"), f"the page says \"{said}\"")
        self.names |= {name for name, _ in self.pc.values()}
        self.before = self.listed()
        self.held(self.before is not None, "the old app's list is in the synced folder")
        self.decks("the old app, synced", self.names)

    def listed(self):
        """This device's own list in the synced folder."""
        at = f"{self.phone.place(f'{self.out}/place')}/NeueMasterTool/devices"
        lists = [json.load(open(f"{at}/{name}")) for name in os.listdir(at)] if os.path.isdir(at) else []
        mine = [one for one in lists if one["device"] != PC]
        return mine[0] if len(mine) == 1 else None

    def two(self):
        phone = self.phone
        phone.topic("Backups & restore")
        phone.reaches("Export")
        phone.press("Export", then=8)
        phone.picture("2-export")
        # Android's own list of what can take a file, called by the file's name: who is in it is the device's.
        name = phone.sees(r".*\.nmtbackup", 10)
        self.held(bool(name), f"Android asks where \"{name[0]}\" goes" if name else "Android does not ask where the file goes")
        found = phone.shell(f"find /data/data/{APP}/cache/shared -name '*.nmtbackup' 2> /dev/null").split("\n")[0].strip()
        held = phone.bytes(found) if found else b""
        phone.back()
        phone.wait(2)
        try:
            inside = zipfile.ZipFile(io.BytesIO(held)).namelist()
        except zipfile.BadZipFile:
            inside = []
        self.held(len(inside) > 5, f"what it hands over is a backup, {len(held)} bytes with {len(inside)} things in it" if inside else f"what it hands over is no backup: {found or 'nothing'}")
        self.note("  that it can be seen from the PC is for a person")

    def four(self):
        phone = self.phone
        new = os.path.basename(self.args.rust)
        phone.adb("push", self.args.rust, f"/sdcard/Download/{new}")
        phone.shell(f"content call --uri content://media --method scan_file --arg /sdcard/Download/{new}")
        was, since = phone.version(), re.search(r"firstInstallTime=(.*)", phone.shell(f"dumpsys package {APP}"))
        phone.home()
        phone.wait(2)
        # As the page has it: Neue closed, and the file pressed in Files.
        phone.shell("am start -a android.intent.action.VIEW -t vnd.android.document/root -d content://com.android.providers.downloads.documents/root/downloads")
        if not phone.sees(re.escape(new), 15):
            phone.shell("am start -a android.intent.action.VIEW_DOWNLOADS")
        if not phone.sees(re.escape(new), 15):
            phone.picture("4-no-files")
            self.skip("the file pressed in Files, which does not show it: put over by adb instead")
            put = phone.adb("install", "-r", self.args.rust)
            self.held("Success" in put, f"adb puts it over the old one: {put.strip()[-120:]}")
        else:
            phone.press(re.escape(new), then=4)
            if phone.sees("(?i)settings", 3):
                phone.picture("4-asked")
                phone.press("(?i)settings", then=3)
                phone.press("(?i)allow from this source", then=2)
                # Back to what asked. One Back was not enough on the first run (52362788669).
                for _ in range(4):
                    if not phone.sees("(?i)allow from this source", 1):
                        break
                    phone.back()
                    phone.wait(3)
                if not phone.sees("(?i)update|install", 5) and phone.sees(re.escape(new), 2):
                    phone.press(re.escape(new), then=4)
            phone.picture("4-update")
            phone.press("(?i)update|install|update anyway", 20, then=3)
            for _ in range(60):
                if phone.version() != was:
                    break
                phone.wait(2)
            phone.picture("4-updated")
        now = re.search(r"firstInstallTime=(.*)", phone.shell(f"dumpsys package {APP}"))
        self.held(phone.version() != was, f"{was} is now {phone.version()}")
        self.held(bool(now and since) and now[1] == since[1], "it went over the old one, and its data stayed")

    def five(self):
        phone = self.phone
        phone.home() if not phone.here else None
        phone.front()
        phone.wait(5)
        end = time.time() + 180
        while not phone.sees("Builder", 2) and time.time() < end:
            pass
        phone.picture("5-opened")
        said = [words for words, *_ in phone.words()]
        self.held("Builder" in said, "it opens" if "Builder" in said else f"it does not open; it says: {'; '.join(said)[:400]}")
        self.note(f"  it says at the foot: {next((w for w in said if 'new Neue' in w or 'could not' in w), 'nothing')[:200]}")
        phone.clear()
        if phone.here:
            phone.does(f"lends {phone.synced}")
            phone.wait(4)
            self.names |= {name for name, _ in self.pc.values()}
            self.before = self.listed()
        self.decks("the new app", self.names)

    def six(self):
        phone = self.phone
        phone.press("Builder")
        if phone.sees("Pool", 2):
            phone.press("Pool")
        phone.press(r"Search [\d,]+ cards")
        phone.types("lantern")
        phone.wait(2)
        phone.picture("6-search")
        self.held(bool(phone.sees("lantern", 5)), "what is typed in the search stands in it")
        phone.back()
        phone.wait(1)
        if not phone.here:
            rights = phone.allowed()
            self.held(rights == set(RIGHTS), f"what was allowed is allowed still: {', '.join(sorted(rights)) or 'nothing'}")
        if not phone.sees("Import", 1):
            # The bar's own: Ai's panel, beside the page on a tablet, has one too.
            phone.press("More", topmost=True)
            # On a phone it is far down a list that is longer than the screen.
            phone.reaches("Import( .*)?")
        phone.press("Import( .*)?")
        if phone.here:
            self.held(bool(phone.sees("Scan a QR code( .*)?", 3)), "Import offers to scan a QR code")
            phone.back()
            phone.wait(1)
            return self.skip("the scanner, on the stand-in")
        phone.press("Scan a QR code( .*)?", then=6)
        phone.picture("6-scanner")
        asks = [words for words, *_ in phone.words() if re.search(r"(?i)allow .* to (take|record|use)", words)]
        self.held(not asks, "the scanner opens and asks for nothing" if not asks else f"it asks again: {asks[0]}")
        phone.back()
        phone.wait(2)

    def seven(self):
        phone = self.phone
        # The PC changed a deck meanwhile, and the tablet is to have it.
        self.pc["d-pc-two"] = ("Reed", [CARD + 2, CARD + 3, CARD + 4])
        self.pc["d-pc-three"] = ("Clay", [CARD + 5])
        fresh = tempfile.mkdtemp(prefix="neue-six-")
        been(fresh, int(time.time() * 1000), self.pc)
        if phone.here:
            shutil.copytree(fresh, phone.synced, dirs_exist_ok=True)
        else:
            for kind in ("blobs", "devices"):
                phone.adb("push", f"{fresh}/NeueMasterTool/{kind}/.", f"{PLACE}/NeueMasterTool/{kind}/")
        said = phone.syncs()
        phone.picture("7-synced")
        self.held(said.startswith("Synced at") and "Made-up PC (1.90.0)" in said, f"the page says \"{said}\"")
        mine = self.listed()
        if not self.held(mine is not None, "there is one list of this device's, and no second"):
            return
        self.held(self.before is None or mine["device"] == self.before["device"], "it is the same device to the others as before")
        self.held(mine.get("app") == phone.version(), f"on the PC it has \"({mine.get('app')})\" after its name")
        lost = [path for path in (self.before or mine)["items"] if path not in mine["items"]]
        gone = [path for path, item in mine["items"].items() if item.get("deleted") and not (self.before or mine)["items"].get(path, {}).get("deleted")]
        self.held(not lost and not gone, f"all of its {len(mine['items'])} things are in the list still" if not lost and not gone else f"lost or taken for deleted: {(lost + gone)[:6]}")
        self.names.add("Clay")
        self.decks("the new app, synced", self.names)

    def eight(self):
        """The largest letters. What script can hold: each page opens, nothing to press ends beyond the screen, and a press still does something."""
        phone = self.phone
        phone.letters("2.0")
        phone.wait(4)
        try:
            for page in ("Builder", "Settings", "Duel"):
                if page == "Duel":
                    self.duel()
                else:
                    phone.press(page, then=2)
                phone.picture(f"8-{page.lower()}")
                wide, tall = phone.size()
                things = [(words, at) for words, kind, at, _ in phone.words() if re.search("Button|Switch|CheckBox", kind)]
                off = [words for words, (l, _, r, _) in things if r > wide or l < 0 or r - l < 8]
                self.held(bool(things) and not off, f"{page}: {len(things)} things to press, all on the screen" if not off else f"{page}: not whole on the screen: {off[:6]}")
        finally:
            phone.letters("1.0")
            phone.wait(3)
        phone.press("Builder", then=2)
        self.note("  whether all of it can be read is for a person: the pictures 8-*")

    def duel(self):
        phone = self.phone
        if not phone.sees("Duel", 1):
            phone.press("More")
        phone.press("Duel( .*)?", then=2)

    def nine(self):
        phone = self.phone
        self.duel()
        phone.press("New( duel)?")
        # Long enough for the note of who plays the other seat to be gone: it goes by itself, call or none.
        phone.press("Shuffle and draw", then=12)
        phone.picture("9-before")
        # But for a clock, and Ai's face, which changes by itself.
        moved = lambda: [words for words, *_ in phone.words() if not re.search(r"\d+:\d\d|Made up name, |^[(（].*[)）]|[☆♪]$", words)]
        before = moved()
        why = phone.calls("9-the-call")
        if why:
            return self.skip(why)
        if not phone.here:
            phone.front()
        phone.wait(3)
        phone.picture("9-after")
        after = moved()
        apart = [words for words in before if words not in after]
        self.held(len(before) > 10 and not apart, f"the duel is as it was, {len(before)} things of it" if not apart else f"after the call these are gone: {apart[:6]}")

    def ends(self):
        phone = self.phone
        phone.ended()
        phone.front()
        phone.wait(5)
        self.decks("opened again", self.names)
        if phone.here:
            return
        crashed = phone.adb("logcat", "-d", "-b", "crash")
        self.held(APP not in crashed, "nothing crashed" if APP not in crashed else f"it crashed: {crashed[:300]}")

    def goes(self):
        if not self.line("The evening before", self.evening):
            self.note("\nNothing of the page was tried.")
            return False
        if not self.phone.here:
            self.line(1, self.one)
            self.line(2, self.two)
            old = self.phone.version()
            self.line(4, self.four)
            if self.phone.version() == old:
                # The lines after it are the new app's: on the old one they would say nothing of it.
                put = self.phone.adb("install", "-r", self.args.rust)
                self.held("Success" in put, f"for the lines below, adb puts the new app over the old one: {put.strip()[-120:]}")
        for n, does in ((5, self.five), (6, self.six), (7, self.seven), (8, self.eight), (9, self.nine)):
            self.line(n, does)
        self.line("Opened again", self.ends)
        self.note(f"\n{self.failed} failed, {self.untried} not tried.")
        return not self.failed and (self.phone.here or not self.untried)


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("out")
    p.add_argument("--home", required=True)
    p.add_argument("--kotlin")
    p.add_argument("--rust")
    p.add_argument("--here")
    p.add_argument("--tablet", action="store_true", help="with --here: a tablet lying down, and not a phone")
    args = p.parse_args()
    if bool(args.here) == bool(args.kotlin and args.rust):
        p.error("--here, or --kotlin and --rust")
    args.out = os.path.abspath(args.out)
    os.makedirs(args.out, exist_ok=True)
    phone = StandIn(args.out, args.here, tempfile.mkdtemp(prefix="neue-six-app-"), "1.90.0", args.tablet) if args.here else Emulator(args.out)
    six = Six(phone, args)
    six.note("## Day 6 on " + ("the stand-in" if phone.here else f"Android {phone.shell('getprop ro.build.version.release').strip()}, {'x'.join(map(str, phone.size()))}"))
    sys.exit(0 if six.goes() else 1)


if __name__ == "__main__":
    main()
