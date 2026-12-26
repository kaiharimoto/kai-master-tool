#!/usr/bin/env python3
"""The Kotlin app's real program opened again and again: a window always comes, and where it should (B569, B573, B1087).

    python3 tools/rewrite/kotlin-window.py --program <the app's own program> --out <an empty folder> [--damaged]

On Windows, a Mac and Linux (there under Xvfb with a window manager, and `xdotool`). It opens the app on a data folder of its own
where the system lets it name one, and on a Mac by the home it tells Java of. What the app would fetch is refused on this computer:
nobody's server hears of it. It starts on nothing, then on a place kept, on a screen that is gone, on settings that are damaged, and
on a library another program holds. Only what it opened is closed. `--damaged` also asks for the window of B1087.

Python's own library alone; on a Mac `pyobjc-framework-Quartz` too, which says where a window stands without a person's leave.
"""

import argparse
import json
import os
import re
import signal
import sqlite3
import subprocess
import sys
import threading
import time
from pathlib import Path

TITLE = "Neue Master Tool"
USUAL = (1440, 900)
LEAST = (1024, 680)
BARS = 80
WINDOWS, MAC = sys.platform == "win32", sys.platform == "darwin"
# How far a window may stand from where it was asked to: the system's own frame and shadow.
NEAR = 12

if WINDOWS:
    import ctypes
    from ctypes import wintypes

    user = ctypes.windll.user32
    user.SetProcessDPIAware()
    EACH = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def shown():
        """Each window with the app's title: its corner, its size, whether over all of the screen, and what it is called by."""
        found = []

        def each(window, _):
            words = ctypes.create_unicode_buffer(256)
            user.GetWindowTextW(window, words, 256)
            if user.IsWindowVisible(window) and words.value == TITLE:
                at = wintypes.RECT()
                user.GetWindowRect(window, ctypes.byref(at))
                found.append(((at.left, at.top, at.right - at.left, at.bottom - at.top), bool(user.IsZoomed(window)), window))
            return True

        user.EnumWindows(EACH(each), 0)
        return found

    def screen():
        return user.GetSystemMetrics(0), user.GetSystemMetrics(1)

    def close(window, _):
        user.PostMessageW(wintypes.HWND(window), 0x10, 0, 0)

elif MAC:
    import Quartz

    def shown():
        every = Quartz.CGWindowListCopyWindowInfo(Quartz.kCGWindowListOptionOnScreenOnly, Quartz.kCGNullWindowID)
        found = []
        for one in every or []:
            at = one["kCGWindowBounds"]
            if one.get("kCGWindowOwnerPID") in family() and one.get("kCGWindowLayer") == 0 and at["Width"] > 200 and at["Height"] > 100:
                size = tuple(round(at[k]) for k in ("X", "Y", "Width", "Height"))
                found.append((size, size[2] >= screen()[0], one["kCGWindowNumber"]))
        return found

    def screen():
        at = Quartz.CGDisplayBounds(Quartz.CGMainDisplayID())
        return round(at.size.width), round(at.size.height)

    def usable():
        """What the menu bar and the Dock leave of the screen: where it begins and where it ends, from the top."""
        from AppKit import NSScreen
        all_, left = NSScreen.mainScreen().frame(), NSScreen.mainScreen().visibleFrame()
        top = all_.size.height - left.origin.y - left.size.height
        return round(top), round(top + left.size.height)

    def family():
        out = subprocess.run(["ps", "-axo", "pid=,ppid="], capture_output=True, text=True).stdout
        pairs = [tuple(map(int, line.split())) for line in out.splitlines()]
        mine = {RUNNING.pid} if RUNNING else set()
        for _ in range(4):
            mine |= {pid for pid, of in pairs if of in mine}
        return mine

    def close(_, process):
        process.send_signal(signal.SIGTERM)

else:
    def shown():
        out = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", f"^{TITLE}$"], capture_output=True, text=True).stdout
        found = []
        for window in out.split():
            said = subprocess.run(["xdotool", "getwindowgeometry", "--shell", window], capture_output=True, text=True).stdout
            at = dict(line.split("=") for line in said.split() if "=" in line)
            if "WIDTH" in at:
                size = tuple(int(at[k]) for k in ("X", "Y", "WIDTH", "HEIGHT"))
                found.append((size, size[2] >= screen()[0], window))
        return found

    def screen():
        out = subprocess.run(["xdotool", "getdisplaygeometry"], capture_output=True, text=True).stdout
        return tuple(map(int, out.split()))

    def close(_, process):
        os.killpg(process.pid, signal.SIGTERM)

RUNNING = None


def picture(to):
    """The whole screen, for a person to look at; a system that refuses is no fault of the app."""
    try:
        if WINDOWS:
            take = ("Add-Type -AssemblyName System.Windows.Forms, System.Drawing;"
                    "$b=[Windows.Forms.Screen]::PrimaryScreen.Bounds;$i=New-Object Drawing.Bitmap $b.Width,$b.Height;"
                    "[Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size);$i.Save($env:TO)")
            subprocess.run(["powershell", "-NoProfile", "-Command", take], env={**os.environ, "TO": str(to)}, timeout=60)
        elif MAC:
            subprocess.run(["screencapture", "-x", str(to)], timeout=60)
        else:
            subprocess.run(["import", "-window", "root", str(to)], timeout=60)
    except (OSError, subprocess.SubprocessError) as why:
        print(f"  no picture: {why}")


class Walk:
    def __init__(self, program, out):
        self.program, self.out = program, out
        self.home = out / "home"
        base = self.home / "Library/Application Support" if MAC else self.home
        self.data = base / ("neue-master-tool" if not (WINDOWS or MAC) else "NeueMasterTool")
        self.home.mkdir(parents=True)
        java = f'"-Duser.home={self.home}" -Dhttps.proxyHost=127.0.0.1 -Dhttps.proxyPort=9 -Dhttp.proxyHost=127.0.0.1 -Dhttp.proxyPort=9'
        self.env = {**os.environ, "JAVA_TOOL_OPTIONS": java, "APPDATA": str(self.home), "XDG_DATA_HOME": str(self.home)}
        self.env.pop("_JAVA_OPTIONS", None)
        self.wrong, self.said = [], []
        # The least window takes all the room there is, and the system calls it maximised whatever it was left as.
        self.filled = False

    @property
    def library(self):
        return self.data / "kai_master_tool.db"

    def kept(self):
        with sqlite3.connect(self.library, timeout=20) as library:
            row = library.execute("select prefValue from preferenceEntity where prefKey='neue.ui'").fetchone()
        library.close()
        try:
            return json.loads(row[0]).get("window") if row else None
        except ValueError:
            return "damaged"

    def keep(self, window=None, text=None):
        library = sqlite3.connect(self.library, timeout=20)
        if text is None:
            row = library.execute("select prefValue from preferenceEntity where prefKey='neue.ui'").fetchone()
            text = json.loads(row[0]) if row else {}
            x, y, width, height = window
            text["window"] = {"x": x, "y": y, "width": width, "height": height, "maximised": False}
            text = json.dumps(text)
        library.execute("insert or replace into preferenceEntity(prefKey, prefValue) values('neue.ui', ?)", (text,))
        library.commit()
        library.close()

    def start(self, name, held=None, settles=8, within=60):
        """One start: when its first window came, where it stood once it had settled, what was kept of it after its close."""
        global RUNNING
        log = open(self.out / f"{name}.log", "wb")
        lock = self.hold(*held) if held else None
        began = time.monotonic()
        RUNNING = process = subprocess.Popen(
            [str(self.program)], env=self.env, stdout=log, stderr=log, stdin=subprocess.DEVNULL, start_new_session=not WINDOWS)
        came = None
        while time.monotonic() - began < within:
            if shown():
                came = time.monotonic() - began
                break
            if process.poll() is not None and not WINDOWS:
                break
            time.sleep(0.1)
        if lock:
            lock.join()
        time.sleep(settles)
        windows = shown()
        picture(self.out / f"{name}.png")
        at, over = (windows[0][0], windows[0][1]) if windows else (None, None)
        for one in windows:
            close(one[2], process)
        ends = time.monotonic() + 30
        while time.monotonic() < ends and (shown() or process.poll() is None):
            time.sleep(0.2)
        if process.poll() is None:
            self.told(name, False, "it did not end within 30 seconds of being closed")
            process.kill()
        process.wait()
        log.close()
        time.sleep(1)
        kept = self.kept() if self.library.is_file() and not name.startswith("unopened") else None
        took = "never" if came is None else f"{came:.1f} s"
        self.say(f"{name}: a window after {took}; {at}{' over all of the screen' if over else ''}; kept {kept}")
        self.told(name, came is not None, "no window came")
        return at, over, kept

    def hold(self, after, long):
        """Another program that holds the library, from `after` seconds (or the app's own word in its log) for `long`."""
        def holds():
            if isinstance(after, str):
                log, ends = self.data / "logs/neue.log", time.monotonic() + 30
                had = log.read_text("utf8", "replace").count(after) if log.is_file() else 0
                while time.monotonic() < ends and (not log.is_file() or log.read_text("utf8", "replace").count(after) <= had):
                    time.sleep(0.01)
            else:
                time.sleep(after)
            library = sqlite3.connect(self.library, timeout=20, isolation_level=None)
            library.execute("begin exclusive")
            time.sleep(long)
            library.execute("rollback")
            library.close()

        thread = threading.Thread(target=holds)
        thread.start()
        if after == 0:
            time.sleep(0.5)
        return thread

    def say(self, words):
        print(words, flush=True)
        self.said.append(words)

    def told(self, name, right, wrong):
        if not right:
            self.wrong.append(f"{name}: {wrong}")
            self.say(f"  WRONG: {wrong}")

    def reaches(self, name, at):
        """Its bar can be taken hold of, and none of it hangs far off the screen."""
        if at is None:
            return
        wide, high = screen()
        x, y, width, height = at
        self.told(name, y >= -NEAR and x >= -NEAR, f"its bar is off the screen: {at}")
        self.told(name, x + width <= wide + NEAR and y + height <= high + BARS, f"it hangs off a screen of {wide} by {high}: {at}")

    def stands(self, name, kept, want):
        if not isinstance(kept, dict):
            self.told(name, False, f"nothing of its place was kept: {kept}")
            return
        have = tuple(kept[k] for k in ("x", "y", "width", "height"))
        near = all(abs(a - b) <= 2 for a, b in zip(have, want))
        self.told(name, near and (self.filled or not kept["maximised"]), f"it was left at {want}, and is kept at {have}, maximised: {kept['maximised']}")

    def walk(self, damaged):
        wide, high = screen()
        self.say(f"{sys.platform}, a screen of {wide} by {high}")
        roomy = wide >= USUAL[0] and high - BARS >= USUAL[1]
        for name in ("1-nothing-kept", "2-again"):
            at, over, kept = self.start(name)
            self.reaches(name, at)
            self.told(name, bool(over) != roomy, f"over all of the screen: {over}, where the usual size has room: {roomy}")
        least = min(LEAST[0], wide), min(LEAST[1], high - BARS)
        # The bar of a Mac's screen is in the way of a window put right under its edge.
        place = (min(60, wide - least[0]), 40, max(least[0], min(1100, wide - 60)), least[1])
        if MAC:
            # Nor does a Mac leave one that reaches under its Dock where it was put.
            top, foot = usable()
            place = (place[0], max(top, min(place[1], foot - place[3])), *place[2:])
            self.filled = place[2] >= wide and place[3] >= foot - top - NEAR
            if self.filled:
                self.say(f"  between its bar and its Dock, {top} to {foot}, there is room for the least window alone: whether it is kept "
                         "as maximised is not judged here, where and how large is")
        self.keep(place)
        for name in ("3-kept", "4-kept-again"):
            at, _, kept = self.start(name)
            self.reaches(name, at)
            self.stands(name, kept, place)
        self.start("5-held-12-s", held=(0, 12))
        self.stands("5-held-12-s", self.kept(), place)
        # Held only once the window's settings are asked for: the first read is done.
        at, _, kept = self.start("6-held-as-it-opens", held=("renderer: ", 10))
        self.stands("6-held-as-it-opens", kept, place)
        self.keep((-9000, 40, wide + 800, high + 500))
        for name in ("7-its-screen-gone", "8-gone-again"):
            at, _, kept = self.start(name)
            self.reaches(name, at)
        self.keep(text='{"theme":')
        at, _, kept = self.start("9-settings-damaged")
        self.reaches("9-settings-damaged", at)
        if damaged:
            for beside in self.data.glob(self.library.name + "*"):
                beside.unlink()
            spoilt = b"made up, and no library " * 400
            self.library.write_bytes(spoilt)
            self.start("unopened-library-damaged")
            self.told("unopened-library-damaged", self.library.read_bytes() == spoilt, "the file was changed")


def main():
    args = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    args.add_argument("--program", required=True, type=Path)
    args.add_argument("--out", required=True, type=Path)
    args.add_argument("--damaged", action="store_true")
    given = args.parse_args()
    out = given.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if any(out.iterdir()):
        sys.exit(f"{out} is not empty")
    if shown():
        sys.exit("a window of the app is open already: this walk closes what it opens, and nothing else")
    walk = Walk(given.program.resolve(), out)
    try:
        walk.walk(given.damaged)
    finally:
        log = walk.data / "logs/neue.log"
        if log.is_file():
            words = re.sub(re.escape(str(walk.home)), "<home>", log.read_text("utf8", "replace"))
            (out / "neue-log.txt").write_text(words, "utf8")
        crash = [str(path) for path in walk.data.glob("crashes/*.json")]
        walk.said.append(f"crash journal: {len(crash)} entries")
        walk.said += ["", "Whole." if not walk.wrong else "Not whole:", *walk.wrong]
        (out / "walk.txt").write_text("\n".join(walk.said) + "\n", "utf8")
    print("\n".join(walk.said[-(2 + len(walk.wrong)):]))
    sys.exit(1 if walk.wrong else 0)


if __name__ == "__main__":
    main()
