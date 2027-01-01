#!/usr/bin/env python3
"""One released Kotlin app updated to the newest by its own updater, as it happens on somebody's computer: from GitHub's real release.

    NEUE_THROWAWAY=1 python3 -B tools/release/update-by-itself.py --from <its installer> --to <the version it should find> \\
        --road press|desk --out <an empty folder>

It installs the older app, gives it a made-up deck and a made-up file, and has it update itself. `press`: *Update* and *Install* are
pressed with the mouse, in the window, where the window's own tree says they stand. `desk`: Claude at your desk's desk_update, with its
way back. Then the newer version alone is installed, it runs, its first backup is there, and the deck and the file are as they were.
On Linux the app hands over the package it downloaded and the walk installs it, as the person has to.

It installs, runs and removes Neue for this user, so it runs only on a machine made to be thrown away (NEUE_THROWAWAY=1), and only where
there is no Neue yet. It releases nothing and writes nothing but to --out. It takes pictures only where the machine's hosts file shuts
off those who have cards (CARDS): a real card's picture is kept nowhere. On Linux: Xvfb with a window manager, xdotool, xwininfo, xprop and root.
On a Mac: pyobjc-framework-Quartz.
"""

import argparse
import json
import os
import re
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

WINDOWS, MAC = sys.platform == "win32", sys.platform == "darwin"
TITLE = "Neue Master Tool"
DECK = ("walked", "Walked deck", "900000001,900000001,900000002")
MADE = "ai/decks/made-up-by-the-walk.md"
OUT = None


def say(words):
    print(words, flush=True)
    with open(OUT / "said.txt", "a", encoding="utf-8") as file:
        file.write(words + "\n")


def fail(words):
    say(f"FAILED: {words}")
    try:
        picture("failed")
        for name in ("logs/neue.log", "operator/update.log", "operator/alive.json", "crash.txt"):
            if (HERE.data / name).is_file():
                say(f"--- {name}\n" + "\n".join(HERE.read(HERE.data / name).splitlines()[-25:]))
    except OSError as why:
        say(f"(and no more to show: {why})")
    sys.exit(1)


def run(*words, fails=False):
    try:
        came = subprocess.run([str(word) for word in words], capture_output=True, text=True, errors="replace", timeout=600)
    except subprocess.TimeoutExpired:
        # An installer with a box that nobody answers never ends.
        fail(f"{' '.join(map(str, words))[:300]} is not over after ten minutes")
    if came.returncode and not fails:
        fail(f"{words[0]} ended {came.returncode}: {came.stdout[-800:]}{came.stderr[-800:]}")
    return came


def not_tried(words):
    """What this machine would not let be tried: no yes, and no fault of the app's."""
    picture("not-tried")
    say(f"NOT TRIED: {words}")
    print(f"::warning::not tried: {words}", flush=True)
    sys.exit(0)


def until(what, has, seconds=120):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        came = has()
        if came:
            return came
        time.sleep(1)
    fail(f"{what}: not in {seconds} s")


class Windows:
    folder = Path(os.environ.get("LOCALAPPDATA", ".")) / "NeueMasterTool"
    program = folder / "NeueMasterTool.exe"
    data = Path(os.environ.get("APPDATA", ".")) / "NeueMasterTool"
    temp = Path(tempfile.gettempdir())

    def read(self, path):
        return path.read_text(encoding="utf-8", errors="replace")

    def installs(self, file):
        run("msiexec", "/i", file, "/passive", "/norestart")
        found = run("powershell", "-NoProfile", "-Command", r"""
$shell = New-Object -ComObject WScript.Shell
$places = [Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs')
Get-ChildItem $places -Recurse -Filter '*.lnk' | ForEach-Object { $shell.CreateShortcut($_.FullName).TargetPath } | Where-Object { $_ -like '*NeueMasterTool.exe' }""").stdout.splitlines()
        if not found:
            fail("the installer made no shortcut to the app")
        self.program = Path(found[0].strip())

    def installed(self):
        code = r"""$i = New-Object -ComObject WindowsInstaller.Installer
@($i.RelatedProducts('{4E7A1C52-9B3D-4F0E-8A6B-2D51C0E3F7A9}')) | ForEach-Object { $i.ProductInfo($_, 'VersionString') }"""
        return run("powershell", "-NoProfile", "-Command", code).stdout.split()

    def starts(self):
        os.startfile(str(self.program))

    def running(self):
        said = run("tasklist", "/FI", "IMAGENAME eq NeueMasterTool.exe", "/NH", "/FO", "CSV", fails=True).stdout
        return re.findall(r'"NeueMasterTool\.exe","(\d+)"', said)

    def ends(self):
        # By the cross in its own window's bar. `taskkill` without /F also closes a window nobody sees, of the launcher Java puts before
        # the app: the launcher then ends with an error box of its own and takes the app with it, which never hears that it is to close
        # (run 52367327101).
        window = self.window()
        if not window:
            fail("the app has no window to close")
        user.PostMessageW(window[2], 0x10, 0, 0)

    def window(self):
        found = []

        def each(window, _):
            words = ctypes.create_unicode_buffer(256)
            user.GetWindowTextW(window, words, 256)
            if user.IsWindowVisible(window) and words.value == TITLE:
                at = wintypes.RECT()
                user.GetWindowRect(window, ctypes.byref(at))
                corner = wintypes.POINT(0, 0)
                user.ClientToScreen(window, ctypes.byref(corner))
                found.append(((at.left, at.top), (corner.x, corner.y), window))
            return True

        user.EnumWindows(EACH(each), 0)
        return found[0] if found else None

    def over(self, x, y):
        """The outermost window that a press at this point would reach, and what it is called."""
        user.WindowFromPoint.argtypes, user.WindowFromPoint.restype = [wintypes.POINT], wintypes.HWND
        user.GetAncestor.argtypes, user.GetAncestor.restype = [wintypes.HWND, wintypes.UINT], wintypes.HWND
        there = user.GetAncestor(user.WindowFromPoint(wintypes.POINT(x, y)), 2)
        words, kind = ctypes.create_unicode_buffer(256), ctypes.create_unicode_buffer(256)
        user.GetWindowTextW(wintypes.HWND(there), words, 256)
        user.GetClassNameW(wintypes.HWND(there), kind, 256)
        return there, f"{words.value!r} ({kind.value})"

    def raised(self, window, above):
        """Above every other window, or among them again; it moves nowhere and is not made the one that has the keys."""
        user.SetWindowPos(wintypes.HWND(window), wintypes.HWND(-1 if above else -2), 0, 0, 0, 0, 0x1 | 0x2 | 0x10)
        time.sleep(0.5)

    def clicks(self, x, y):
        # Windows lets a program that is not in front itself bring no window there, and tells it by the answer alone. A press then goes to
        # what lies over the app: on GitHub's machines the console of the program that runs this walk.
        window = self.window()[2]
        user.SetForegroundWindow(window)
        time.sleep(1)
        there, called = self.over(x, y)
        covered = there != window
        if covered:
            say(f"  {called} lay over the app at {x},{y}: the app is put above it")
            self.raised(window, True)
            there, called = self.over(x, y)
            if there != window:
                fail(f"nothing was pressed: {called} lies over the app at {x},{y} still")
        user.SetCursorPos(x, y)
        time.sleep(0.5)
        user.mouse_event(2, 0, 0, 0, 0)
        time.sleep(0.1)
        user.mouse_event(4, 0, 0, 0, 0)
        if covered:
            self.raised(window, False)

    def shot(self, to):
        take = ("Add-Type -AssemblyName System.Windows.Forms, System.Drawing;"
                "$b=[Windows.Forms.Screen]::PrimaryScreen.Bounds;$i=New-Object Drawing.Bitmap $b.Width,$b.Height;"
                "[Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size);$i.Save($env:TO)")
        subprocess.run(["powershell", "-NoProfile", "-Command", take], env={**os.environ, "TO": str(to)}, timeout=60)


class Mac:
    bundle = Path("/Applications/NeueMasterTool.app")
    data = Path.home() / "Library/Application Support/NeueMasterTool"

    def read(self, path):
        return path.read_text(errors="replace")

    def installs(self, file):
        with tempfile.TemporaryDirectory() as at:
            run("hdiutil", "attach", "-nobrowse", "-noautoopen", "-readonly", "-mountpoint", at, file)
            run("ditto", Path(at) / self.bundle.name, self.bundle)
            run("hdiutil", "detach", at, "-quiet", "-force")

    def installed(self):
        found = sorted(Path("/Applications").glob("NeueMasterTool*.app*"))
        return [run("/usr/libexec/PlistBuddy", "-c", "Print :CFBundleShortVersionString", one / "Contents/Info.plist").stdout.strip() for one in found]

    def starts(self):
        run("open", self.bundle)

    def running(self):
        return run("pgrep", "-f", f"{self.bundle}/Contents/MacOS/", fails=True).stdout.split()

    def ends(self):
        # As a logout ends it; an Apple event may be refused to a script (switch-mac.sh).
        run("pkill", "-TERM", "-f", f"{self.bundle}/Contents/MacOS/", fails=True)

    def window(self):
        pids = {int(pid) for pid in self.running()}
        every = Quartz.CGWindowListCopyWindowInfo(Quartz.kCGWindowListOptionOnScreenOnly, Quartz.kCGNullWindowID) or []
        for one in every:
            at = one["kCGWindowBounds"]
            if one.get("kCGWindowOwnerPID") in pids and one.get("kCGWindowLayer") == 0 and at["Width"] > 400:
                corner = (round(at["X"]), round(at["Y"]))
                return corner, corner, None
        return None

    def clicks(self, x, y):
        run("open", self.bundle)
        time.sleep(1)
        for kind in (Quartz.kCGEventMouseMoved, Quartz.kCGEventLeftMouseDown, Quartz.kCGEventLeftMouseUp):
            event = Quartz.CGEventCreateMouseEvent(None, kind, (x, y), Quartz.kCGMouseButtonLeft)
            Quartz.CGEventPost(Quartz.kCGHIDEventTap, event)
            time.sleep(0.3)

    def shot(self, to):
        subprocess.run(["screencapture", "-x", str(to)], timeout=60)


class Linux:
    program = Path("/opt/neue-master-tool/bin/NeueMasterTool")
    data = Path(os.environ.get("XDG_DATA_HOME", str(Path.home() / ".local/share"))) / "neue-master-tool"

    def read(self, path):
        return path.read_text(errors="replace")

    def installs(self, file):
        # As a person's own tool does it, with what the package asks for.
        run(*([] if os.getuid() == 0 else ["sudo"]), "apt-get", "install", "-y", "-q", "--allow-downgrades", file.resolve())

    def installed(self):
        held = run("dpkg-query", "-W", "-f", "${Status} ${Version}\n", "neue-master-tool", fails=True).stdout
        return re.findall(r"^install ok installed (\S+)", held, re.M)

    def starts(self):
        subprocess.Popen([str(self.program)], stdout=open(OUT / "app.txt", "a"), stderr=subprocess.STDOUT, start_new_session=True)

    def running(self):
        return run("pgrep", "-f", f"^{self.program}", fails=True).stdout.split()

    def ends(self):
        for pid in self.running():
            os.kill(int(pid), 15)

    def window(self):
        found = run("xdotool", "search", "--onlyvisible", "--name", f"^{TITLE}$", fails=True).stdout.split()
        if not found:
            return None
        # The corner of its frame, as the window's tree counts: xdotool takes the height of a title bar twice.
        said = run("xwininfo", "-id", found[-1]).stdout
        inside = [int(re.search(rf"Absolute upper-left {axis}:\s*(-?\d+)", said)[1]) for axis in "XY"]
        # Left, right, top and bottom; none where no window manager says any.
        frame = re.search(r"= (\d+), \d+, (\d+)", run("xprop", "-id", found[-1], "_NET_FRAME_EXTENTS", fails=True).stdout)
        corner = (inside[0] - int(frame[1]), inside[1] - int(frame[2])) if frame else tuple(inside)
        return corner, corner, found[-1]

    def clicks(self, x, y):
        run("xdotool", "mousemove", x, y)
        time.sleep(0.5)
        run("xdotool", "click", 1)

    def shot(self, to):
        subprocess.run(["import", "-window", "root", str(to)], timeout=60)


if WINDOWS:
    import ctypes
    from ctypes import wintypes

    user = ctypes.windll.user32
    user.SetProcessDPIAware()
    EACH = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
elif MAC:
    import Quartz
HERE = Windows() if WINDOWS else Mac() if MAC else Linux()


CARDS = ("db.ygoprodeck.com", "images.ygoprodeck.com")


def shut():
    """Whether this machine reaches nobody who has cards: a public repository keeps the pictures, and none may show a real one."""
    def here(name):
        try:
            return socket.gethostbyname(name).startswith(("127.", "0."))
        except OSError:
            return True

    return all(map(here, CARDS))


def picture(name):
    if not shut():
        return
    try:
        HERE.shot(OUT / f"{name}.png")
    except (OSError, subprocess.SubprocessError) as why:
        say(f"(no picture: {why})")


class Desk:
    """Claude at your desk's server in the app, asked from this computer."""

    def __init__(self):
        self.token = json.loads(HERE.read(HERE.data / "secrets/credentials.json"))["operator:token"]
        self.session = None

    def asks(self, method, params):
        headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream", "Authorization": f"Bearer {self.token}"}
        if self.session:
            headers["Mcp-Session-Id"] = self.session
        body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with opener.open(urllib.request.Request(f"http://127.0.0.1:{PORT}/mcp", body, headers), timeout=90) as came:
            self.session = came.headers.get("Mcp-Session-Id") or self.session
            text = came.read().decode()
        if text.startswith(("event:", "data:")):
            text = [line[5:] for line in text.splitlines() if line.startswith("data:")][-1]
        return json.loads(text)

    def calls(self, tool, **given):
        came = self.asks("tools/call", {"name": tool, "arguments": given})
        if "result" not in came:
            fail(f"{tool}: {came}")
        return "\n".join(part.get("text", "") for part in came["result"]["content"])


PORT = 47619
# When nothing more is waited for: the job has 110 minutes, and an update a quarter of an hour.
BY = time.monotonic() + 80 * 60


def version():
    """The version that says it is alive, once its server is open."""
    try:
        said = json.loads(HERE.read(HERE.data / "operator/alive.json"))
    except (OSError, ValueError):
        return None
    return said.get("version") if said.get("serverAt") else None


def library():
    return HERE.data / "kai_master_tool.db"


def kept():
    with tempfile.TemporaryDirectory() as at:
        for file in library().parent.glob("kai_master_tool.db*"):
            shutil.copy(file, at)
        opened = sqlite3.connect(Path(at) / library().name)
        try:
            deck = opened.execute("SELECT id, name, main FROM deckEntity").fetchall()
            return deck, opened.execute("PRAGMA integrity_check").fetchone()[0]
        finally:
            opened.close()


def closes():
    HERE.ends()
    until("the app closes", lambda: not HERE.running(), 90)
    time.sleep(2)


def lays():
    """What the older app has before it updates: a deck, a file, the setup behind it, and the desk's server on."""
    HERE.starts()
    until("the older app makes its library", lambda: library().is_file() and (HERE.data / "logs/neue.log").is_file()
          and "first frame drawn" in HERE.read(HERE.data / "logs/neue.log"), 180)
    time.sleep(8)
    closes()
    opened = sqlite3.connect(library())
    row = opened.execute("SELECT prefValue FROM preferenceEntity WHERE prefKey = 'neue.ui'").fetchone()
    settings = json.loads(row[0]) if row else {}
    settings.setdefault("start", {})["seen"] = "999.0.0"
    settings.setdefault("operator", {})["on"] = True
    settings["operator"]["port"] = PORT
    with opened:
        opened.execute("INSERT OR REPLACE INTO preferenceEntity(prefKey, prefValue) VALUES ('neue.ui', ?)", (json.dumps(settings),))
        opened.execute("INSERT INTO deckEntity(id, name, main, createdAtEpochMs, updatedAtEpochMs) VALUES (?, ?, ?, 1, 1)", DECK)
    opened.close()
    made = HERE.data / MADE
    made.parent.mkdir(parents=True, exist_ok=True)
    made.write_text("Made up by the walk: thr\u00e9e lanterns.\n", encoding="utf-8")


def stands(desk, words):
    """Where the first thing in the window called by `words` stands, that can be pressed."""
    for line in desk.calls("desk_tree").splitlines():
        named = re.search(r'"([^"]*)"', line)
        box = re.search(r"\((\d+),(\d+) (\d+)\D(\d+)\)", line[named.end():]) if named else None
        if box and re.fullmatch(words, named[1]) and "disabled" not in line:
            return [int(n) for n in box.groups()]
    return None


def presses(desk, words, came):
    """It, pressed in its middle until `came`: a system may keep the first press for bringing the window to the front."""
    for _ in range(4):
        x, y, wide, tall = until(f"{words} stands in the window", lambda: stands(desk, words), 90)
        corner = until("the window", HERE.window, 30)[0]
        at = (corner[0] + x + wide // 2, corner[1] + y + tall // 2)
        say(f"{words} at {x},{y} {wide}x{tall}, pressed at {at[0]},{at[1]}")
        HERE.clicks(*at)
        end = time.monotonic() + 10
        while time.monotonic() < end:
            if came():
                return
            time.sleep(1)
    fail(f"{words} was pressed, and nothing came of it")


LIMIT = "https://api.github.com/rate_limit"


def github_answers(asks):
    """How many asks GitHub still allows this machine's address, which on GitHub's own it shares with strangers: waited for until there
    are `asks`, or not tried. To ask that costs none."""
    while True:
        with urllib.request.urlopen(LIMIT, timeout=60) as came:
            core = json.load(came)["resources"]["core"]
        if core["remaining"] >= asks:
            return
        waits = max(core["reset"] - time.time(), 0) + 5
        if time.monotonic() + waits > BY:
            not_tried(f"GitHub allows this machine's address {core['remaining']} more asks, and more only in {waits / 60:.0f} minutes")
        say(f"GitHub allows this machine's address {core['remaining']} more asks: waited {waits / 60:.0f} minutes for more")
        time.sleep(waits)


def finds(desk, to):
    """The app's own look at GitHub, which its bar learns of too. Whoever shares the address may have been quicker."""
    for _ in range(6):
        github_answers(4)
        said = desk.calls("desk_update")
        if "403" not in said and "429" not in said:
            break
        say(f"the app says: {said}")
        time.sleep(20)
    else:
        not_tried("GitHub refused the app each time, for the asks of others at this address")
    say(f"desk_update: {said}")
    if f"Would install {to}" not in said and not (sys.platform == "linux" and to in said):
        fail(f"it does not find {to}")


def by_press(desk, to):
    # In a small window the bar says "Update" alone; the update's own window names the version.
    install = "Install|Download"
    presses(desk, rf"Update( {re.escape(to)})?\W*", lambda: stands(desk, install))
    if to not in desk.calls("desk_tree"):
        fail(f"the update's window does not name {to}")
    picture("2-the-window")

    def begun():
        # The button says "Downloading", or the app is gone already.
        try:
            return not stands(desk, install)
        except OSError:
            return True

    presses(desk, install, begun)
    picture("3-pressed")


def by_desk(desk, to):
    last = desk.calls("desk_inbox")
    for _ in range(4):
        said = desk.calls("desk_update", confirm=True, wait_minutes=5)
        say(f"desk_update, confirmed: {said}")
        # It goes on by itself, and says in its inbox why where it does not.
        end = time.monotonic() + 600
        while time.monotonic() < end:
            time.sleep(5)
            try:
                told = desk.calls("desk_inbox")
            except (OSError, ValueError):
                return  # It closes, for the new one.
            why = re.findall(r"Not installed[^\n]*", told)
            if why and told != last:
                last = told
                say(f"its inbox: {why[-1]}")
                break
        else:
            fail("desk_update did nothing in ten minutes")
        if "403" not in why[-1] and "429" not in why[-1]:
            fail("it did not install")
        github_answers(4)
    not_tried("GitHub refused the app each time, for the asks of others at this address")


def over_an_open_app(old, deck):
    """Windows alone: an installer run by hand over the open app, as the release's page tells whom an update left with the old version.
    The older one, since the newer is there. Whoever does so may lose nothing, and what the app did is said."""
    HERE.starts()
    until("the app is open", lambda: HERE.window() and version(), 120)
    time.sleep(10)
    began = time.monotonic()
    try:
        ended = subprocess.run(["msiexec", "/i", str(old), "/quiet", "/norestart"], timeout=300).returncode
    except subprocess.TimeoutExpired:
        ended = "nothing in five minutes"
    picture("6-an-installer-over-it")
    tail = HERE.read(HERE.data / "logs/neue.log").splitlines()[-3:]
    said = "closed itself, and its log says so" if any(re.match(r"\S+ \S+\s+closed", line) for line in tail) else "did not say that it closed"
    say(f"an installer run over the open app: ended with {ended} after {time.monotonic() - began:.0f} s; the app {said}; "
        f"open still: {bool(HERE.running())}; installed: {HERE.installed()}")
    if HERE.running():
        closes()
        # The files that were in use wait for a restart of the computer. What stands there until then:
        HERE.starts()
        end = time.monotonic() + 60
        while time.monotonic() < end and not HERE.window():
            time.sleep(1)
        time.sleep(5)
        picture("7-opened-after-it")
        say(f"opened after it, with no restart of the computer: {'its window comes' if HERE.window() else 'NO WINDOW COMES'}")
        if HERE.window():
            closes()
        else:
            run("taskkill", "/F", "/IM", "NeueMasterTool.exe", fails=True)
            time.sleep(3)
        # As the page has it: Neue closed, and the installer run.
        ended = run("msiexec", "/i", old, "/passive", "/norestart", fails=True).returncode
        HERE.starts()
        until("the app opens after its installer was run with it closed", lambda: HERE.window() and HERE.running(), 90)
        time.sleep(5)
        picture("8-installed-again-closed")
        say(f"the installer run again with Neue closed: ended with {ended}, installed: {HERE.installed()}, and it opens")
        closes()
    if kept() != (deck, "ok"):
        fail(f"the decks were {deck} and are {kept()}")


def main():
    global OUT
    parser = argparse.ArgumentParser()
    parser.add_argument("--from", dest="old", type=Path, required=True)
    parser.add_argument("--to", required=True)
    parser.add_argument("--road", choices=["press", "desk"], required=True)
    parser.add_argument("--out", type=Path, required=True)
    asked = parser.parse_args()
    if os.environ.get("NEUE_THROWAWAY") != "1":
        sys.exit("NEUE_THROWAWAY=1 says this machine may be changed")
    if HERE.data.exists() or HERE.installed():
        sys.exit(f"there is a Neue here already ({HERE.data}): nothing is done")
    asked.out.mkdir(parents=True, exist_ok=True)
    OUT = asked.out.resolve()
    old = re.search(r"-(\d+\.\d+\.\d+)", asked.old.name)[1]

    HERE.installs(asked.old.resolve())
    lays()
    before = kept()
    HERE.starts()
    until(f"{old} says it is alive", lambda: version() == old, 180)
    say(f"{old} installed, opened on a made-up deck, its server open")
    picture("1-the-older-app")
    desk = Desk()
    finds(desk, asked.to)
    if asked.road == "press":
        by_press(desk, asked.to)
    else:
        by_desk(desk, asked.to)

    if not WINDOWS and not MAC:
        # The package is handed over, and the person installs it.
        package = Path(tempfile.gettempdir()) / f"neue-master-tool-{asked.to}.deb"
        until("the package is there", package.is_file, 600)
        time.sleep(5)
        picture("4-handed-over")
        closes()
        HERE.installs(package)
        HERE.starts()
    seconds = 900
    until(f"{asked.to} says it is alive", lambda: version() == asked.to, seconds)
    say(f"{asked.to} says it is alive: {HERE.read(HERE.data / 'operator/alive.json').strip()}")
    # The script's last words come after it, and a rollback would too.
    time.sleep(20)
    picture("5-the-newer-app")
    log = HERE.data / "operator/update.log"
    for line in HERE.read(log).splitlines() if log.is_file() else []:
        say(f"the update's log: {line}")
    if HERE.installed() != [asked.to]:
        fail(f"installed: {HERE.installed()}, not {asked.to} alone")
    if version() != asked.to or not HERE.running():
        fail("it does not run")
    if asked.road == "desk" and f"alive {asked.to}" not in HERE.read(log):
        fail("the update's log does not say that the new version is alive")
    until("its backup of before", lambda: list((HERE.data / "backups").glob(f"*Before {asked.to} from {old}*")), 60)
    deck, whole = kept()
    if whole != "ok" or deck != before[0]:
        fail(f"the decks were {before[0]} and are {deck}; the library is {whole}")
    if (HERE.data / MADE).read_text(encoding="utf-8") != "Made up by the walk: thr\u00e9e lanterns.\n":
        fail("the made-up file is not as it was")
    closes()
    say(f"{old} to {asked.to} by its own updater ({asked.road}): {asked.to} alone is installed, it opened again{'' if WINDOWS or MAC else ' when it was opened'}, "
        "its backup of before is there, the deck and the file are as they were")
    if WINDOWS and asked.road == "press":
        over_an_open_app(asked.old.resolve(), deck)


if __name__ == "__main__":
    main()
