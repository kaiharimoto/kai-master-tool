"""A release of the Rust preview put over the release before it, with the real installers, as it happens on somebody's computer.

    update-walk.py --old <installer> --new <installer> --ends <installer> [--button] [--data <folder>]

`--old` is installed as a person installs it and given a folder of made-up things. `--new` differs from it in its version alone, and
`--ends` is a newer one still, whose program ends as soon as it is started. The app then puts the newer over itself by its own road:
Claude's update (`desk_update`), whose GitHub is this walk's own (`walk_pretends.py`), handing over the real files with their real
sums. The app is as it is released: only this machine is told to trust the walk's certificate.

On Windows and the Macs, in this order:
 1. the download is cut off half way: nothing changes, and what came of it is gone on with;
 2. the newer version stands in the old one's place, and says so;
 3. the one that ends at once is put back;
 4. on Windows, a file of the app's is held open by another program as the installer runs;
 5. the older again, and *Update* and *Install* pressed with the mouse, as a person does: it closes, and the newer opens.
    An installer that is broken as it was published first: the older opens again.
With `--button` the fifth alone.
On Linux the app does not install itself: the system's own tool puts half a package, then the whole one, over the running app, and the
app is started again by its own word.

It tries the preview's own packages. The app that takes the Kotlin one's place has others (`rust/packaging/app/`), whose installer for
Windows is written otherwise on purpose: the road is the same, the installer is not proved by this.

After each: one version, one program, one entry and one shortcut, the old process gone, and the folder whole. It installs and removes the
preview for this user, so it runs only on a machine made to be thrown away: NEUE_THROWAWAY=1.
"""

import argparse
import faulthandler
import hashlib
import http.client
import json
import os
import re
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
from pathlib import Path

import walk_pretends as pretends
from walk_app import App, comes_back, fail, said
from walk_press import Hand, released
from walk_systems import THIS, run

# Longer than an update's script waits for a new version to be alive (`SERVER_SECONDS`), with two installers after it.
PUT_BACK = 600
NAME = "Neue (Rust preview)"
MADE_UP = {
    "ai/decks/made-up-deck.md": b"- a made-up note\n",
    "ai/guides/made-up-deck.book.json": b'{"made":"up"}',
    "duel/replays/made-up.json": b'{"made":"up"}',
    "present/made-up/made-up.txt": "Laterne\n".encode(),
}


class Published(pretends.GitHub):
    """The made-up GitHub with real files on it. `cut` drops the line after so many bytes of the next one, once."""

    def __init__(self, folder):
        super().__init__(folder, {}, False)
        self.files, self.cut, self.begun = {}, None, []

    def publishes(self, version, file):
        tag, body = f"neue-rs-v{version}", file.read_bytes()
        self.files[file.name] = body
        of = pretends.release(tag, version)
        of["assets"] = [{"name": file.name, "browser_download_url": f"{pretends.AT}/download/{tag}/{file.name}", "size": len(body),
                         "digest": "sha256:" + hashlib.sha256(body).hexdigest()}]
        self.releases.append(of)

    def answers(self, inside, host):
        asked = inside.makefile("rb")
        while line := asked.readline().decode():
            heads = {}
            while head := asked.readline().decode().strip():
                name, _, value = head.partition(":")
                heads[name.lower()] = value.strip()
            path = line.split(" ")[1]
            if host == pretends.HOSTS[2]:
                if not self.hands(inside, urllib.parse.unquote(path.rsplit("/", 1)[1]), heads.get("range")):
                    return
                continue
            if host == pretends.HOSTS[1]:
                body, kind = b"", f"302 Found\r\nLocation: https://{pretends.HOSTS[2]}/{path.rsplit('/', 1)[1]}"
            else:
                answer = self.answer(path.removeprefix("/repos/kaiharimoto/kai-master-tool"))
                body = json.dumps(answer if answer is not None else {"message": "Not Found"}).encode()
                kind = f"{'200 OK' if answer is not None else '404 Not Found'}\r\nContent-Type: application/json"
            inside.sendall(f"HTTP/1.1 {kind}\r\nContent-Length: {len(body)}\r\n\r\n".encode() + body)

    def hands(self, inside, name, wanted):
        """One file from where it is asked for. Whether the line still stands."""
        body = self.files[name]
        start = int(re.fullmatch(r"bytes=(\d+)-", wanted)[1]) if wanted else 0
        self.begun.append((name, start))
        head = f"206 Partial Content\r\nContent-Range: bytes {start}-{len(body) - 1}/{len(body)}" if wanted else "200 OK"
        inside.sendall(f"HTTP/1.1 {head}\r\nContent-Length: {len(body) - start}\r\n\r\n".encode())
        cut, self.cut = self.cut, None
        inside.sendall(body[start:cut])
        return cut is None


class Linux:
    program = Path("/opt/neue-rs-preview/neue-preview")
    package = "neue-rs-preview"

    def data(self, app):
        return app.home / "share" / "neue-rs-preview"

    def sudo(self, *words, fails=False):
        return run(*([] if os.getuid() == 0 else ["sudo"]), *words, fails=fails)

    def installs(self, file, fails=False):
        """As a person's own tool does it. Whether it did."""
        return self.sudo("apt-get", "install", "-y", "-q", str(file), fails=fails).returncode == 0

    def there(self):
        """The versions the system holds, and everything that opens the app."""
        held = run("dpkg-query", "-W", "-f", "${Status} ${Version}\n", self.package, fails=True).stdout.splitlines()
        opens = [str(one) for one in Path("/usr/share/applications").glob("*neue-rs*")]
        return [line.split()[-1] for line in held if line.startswith("install ok installed")], opens

    def beside(self):
        return [one for one in self.program.parent.iterdir() if one.name not in ("neue-preview", "ffmpeg")]

    def removes(self):
        self.sudo("apt-get", "remove", "-y", "-q", self.package)


class Windows:
    program = Path(os.environ.get("LOCALAPPDATA", ".")) / "Programs/Neue Rust Preview/neue-preview.exe"
    # Two lists of installed apps, Windows Installer's own, and the shortcuts with what each opens.
    ASKS = r"""
$ErrorActionPreference = 'Stop'
$installer = New-Object -ComObject WindowsInstaller.Installer
$held = @(foreach ($code in @($installer.RelatedProducts('{8E048CB1-6437-4F7F-86E2-2FEEE39438D1}'))) { [string]$installer.ProductInfo($code, 'VersionString') })
$lists = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'
$listed = @(Get-ChildItem $lists -ErrorAction SilentlyContinue | ForEach-Object { Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue } | Where-Object { $_.DisplayName -eq 'Neue (Rust preview)' } | ForEach-Object { [string]$_.DisplayVersion })
$shell, $itself = (New-Object -ComObject WScript.Shell), (New-Object -ComObject Shell.Application)
# WScript.Shell reads no name in letters the system's old code page has not, and says nothing; the shell itself does.
function Opens($link) {
  $says = $shell.CreateShortcut($link.FullName).TargetPath
  if (-not $says) { $says = $itself.Namespace($link.DirectoryName).ParseName($link.Name).GetLink.Path }
  [string]$says
}
$places = [Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs')
$opens = @(Get-ChildItem $places -Recurse -Filter 'Neue*.lnk' -ErrorAction SilentlyContinue | ForEach-Object { Opens $_ })
$said = @{ held = $held; listed = $listed; opens = $opens } | ConvertTo-Json -Compress
# In letters every code page has: a person's folder may be called otherwise, and this shell says it in the computer's old one.
[regex]::Replace($said, '[^\x00-\x7F]', { param($one) '\u{0:x4}' -f [int][char]$one.Value })
"""

    def data(self, _):
        return Path(os.environ["LOCALAPPDATA"]) / "NeueRsPreview"

    def installs(self, file, fails=False):
        THIS.let_go(self.program)
        ended = run("msiexec", "/i", str(file), "/passive", "/norestart", fails=fails).returncode
        return ended == 0

    def there(self):
        came = json.loads(run("powershell", "-NoProfile", "-Command", self.ASKS).stdout)
        if came["listed"] != came["held"]:
            fail(f"Settings lists {came['listed']}, and Windows Installer holds {came['held']}")
        return came["held"], [one for one in came["opens"] if Path(one) == self.program] + [
            f"{one} (another program)" for one in came["opens"] if Path(one) != self.program]

    def beside(self):
        return [one for one in self.program.parent.iterdir() if one.name not in ("neue-preview.exe", "ffmpeg")]

    def removes(self):
        code = r"(New-Object -ComObject WindowsInstaller.Installer).RelatedProducts('{8E048CB1-6437-4F7F-86E2-2FEEE39438D1}')"
        for product in run("powershell", "-NoProfile", "-Command", code).stdout.split():
            THIS.let_go(self.program)
            run("msiexec", "/x", product, "/quiet", "/norestart")

    def holds(self, path):
        """Another program that has `path` open and lets nobody else change it, as one that looks through files does."""
        words = f"$f = [IO.File]::Open('{path}', 'Open', 'Read', 'Read'); 'held'; Start-Sleep 3600"
        # In a console of its own: an installer asks a program that holds a file to end by a Ctrl C to everything in its console, and this
        # walk and whatever began it would end with it, without a word.
        apart = subprocess.CREATE_NO_WINDOW
        holder = subprocess.Popen(["powershell", "-NoProfile", "-Command", words], stdout=subprocess.PIPE, text=True, creationflags=apart)
        if holder.stdout.readline().strip() != "held":
            fail(f"{path} could not be held open")
        return holder


class Mac:
    bundle = Path("/Applications/Neue Rust Preview.app")
    program = bundle / "Contents/MacOS/neue-preview"

    def data(self, _):
        return Path.home() / "Library/Application Support/NeueRsPreview"

    def installs(self, file, fails=False):
        with tempfile.TemporaryDirectory() as at:
            if run("hdiutil", "attach", "-nobrowse", "-noautoopen", "-readonly", "-mountpoint", at, str(file), fails=fails).returncode:
                return False
            try:
                run("ditto", str(next(Path(at).glob("*.app"))), str(self.bundle))
            finally:
                run("hdiutil", "detach", at, "-quiet", "-force")
        return True

    def there(self):
        bundles = [one for one in Path("/Applications").glob("Neue Rust Preview*")]
        about = self.bundle / "Contents/Info.plist"
        # Asked of a file that is not there, it answers with a sentence.
        held = run("/usr/libexec/PlistBuddy", "-c", "Print :CFBundleShortVersionString", str(about)).stdout.split() if about.is_file() else []
        return held, [str(one) for one in bundles]

    def beside(self):
        return []

    def removes(self):
        run("rm", "-rf", str(self.bundle))


HERE = {"linux": Linux, "win32": Windows, "darwin": Mac}[sys.platform]()


class Installed(App):
    """The installed app, its operator on and its door shut."""

    def lays(self):
        super().lays()
        library = sqlite3.connect(self.library)
        row = library.execute("SELECT prefValue FROM preferenceEntity WHERE prefKey = 'neue.ui'").fetchone()
        settings = json.loads(row[0])
        settings["operator"].update(door=False, hostname="")
        with library:
            library.execute("UPDATE preferenceEntity SET prefValue = ? WHERE prefKey = 'neue.ui'", (json.dumps(settings),))
        library.close()
        for name, body in MADE_UP.items():
            path = self.data / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(body)

    def decks(self):
        library = sqlite3.connect(self.library.as_uri() + "?mode=ro", uri=True, timeout=30)
        try:
            return library.execute("SELECT * FROM deckEntity ORDER BY 1").fetchall()
        finally:
            library.close()

    def told(self):
        """Every message of the app's own to Claude, as it wrote them."""
        return self.reads("operator/inbox.jsonl").splitlines()

    def asks(self, tool, given=None, refused=False):
        result = self.rpc("tools/call", {"name": tool, "arguments": given or {}})
        if bool(result.get("isError")) != refused:
            fail(f"{tool} {given} was {'answered' if refused else 'refused'}: {said(result)[:1500]}")
        return said(result)

    def waits(self, what, has, seconds=120):
        until = time.monotonic() + seconds
        while not (found := has()):
            if time.monotonic() > until:
                fail(f"never {what} in {seconds} s\nupdate.log: {self.reads('operator/update.log')}\n"
                     f"told: {self.told()[-3:]}\n{self.log()[-3000:]}")
            time.sleep(1)
        return found

    def ended(self):
        """What the update's script said last. A version writes there too, as it starts for the first time."""
        lines = [line.strip() for line in self.reads("operator/update.log").splitlines() if line.strip() and not line.startswith("started ")]
        return lines[-1] if lines else ""


def sum_of(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def stands(app, version, decks, what, runs=True):
    """`version` alone is installed, runs, and has the person's things as they were."""
    held, opens = HERE.there()
    if held != [version]:
        fail(f"{what}: the system holds {held}, not {version} alone")
    if len(opens) != 1 or "another program" in opens[0]:
        fail(f"{what}: it is opened by {opens}, and by one alone it should be")
    if left := HERE.beside():
        fail(f"{what}: beside the program there is {[one.name for one in left]}")
    for name, body in MADE_UP.items():
        if app.reads(name).encode() != body:
            fail(f"{what}: {name} is not as it was: {app.reads(name)[:200]!r}")
    if app.decks() != decks:
        fail(f"{what}: the decks are not as they were: {app.decks()}")
    if runs:
        own = THIS.own(app)
        if own != [app.pid]:
            fail(f"{what}: it runs as {own}, and should as {app.pid} alone")
        if json.loads(app.reads("operator/alive.json")).get("version") != version or version not in app.asks("desk_status").split("\n\n")[0]:
            fail(f"{what}: what runs says that it is another: {app.reads('operator/alive.json')} {app.asks('desk_status')[:400]}")
    print(f"{what}: {version}, one entry, {'one process, ' if runs else ''}the folder whole", flush=True)


def by_itself(app, github, of):
    """Windows and the Macs: the app puts the next version over itself."""
    old, new, bad = of["old"], of["new"], of["ends"]
    decks, was = app.decks(), sum_of(HERE.program)
    offered = app.asks("desk_update")
    if f"Would install {new.version}" not in offered:
        fail(f"it is not offered {new.version}: {offered}")

    # Cut off: the first to be fetched is the old one's own installer, the way back. The next has half of it.
    github.cut = len(github.files[old.file.name]) // 2
    before = app.pid
    app.asks("desk_update", {"confirm": True})
    app.waits("said that the download was cut off", lambda: any("Not installed" in line for line in app.told()))
    if app.pid != before or app.ended() or sum_of(HERE.program) != was:
        fail(f"a download cut off changed something: {app.ended()}")
    stands(app, old.version, decks, "A download cut off")

    updates(app, new)
    if not app.ended().endswith(f"alive {new.version}"):
        fail(f"the update ended with: {app.ended()}")
    if sum_of(HERE.program) == was:
        fail("the program is the old one still")
    if not any(name == old.file.name and start > 0 for name, start in github.begun):
        fail(f"what was cut off was not gone on with: {github.begun}")
    stands(app, new.version, decks, "The newer over the older")

    github.publishes(bad.version, bad.file)
    good = sum_of(HERE.program)
    updates(app, bad, PUT_BACK)
    if f"rolled back {bad.version} to {new.version}" not in app.ended():
        fail(f"the update to one that ends at once ended with: {app.ended()}")
    if sum_of(HERE.program) != good:
        fail("what was put back is not the program that was there")
    stands(app, new.version, decks, "One that ends at once, put back")

    github.releases.pop()
    if sys.platform == "win32":
        held_open(app, old, new, decks)
    by_its_button(app, github, old, new, decks)


def updates(app, to, seconds=300, but=()):
    """The app told to put `to` over itself, until its script has said how that ended and an app is open again. `but`: programs of this walk's
    that hold its files."""
    before, began, gone = app.reads("operator/alive.json"), app.ran(), app.pid
    written = app.reads("operator/update.log")
    THIS.let_go(HERE.program, but)
    app.asks("desk_update", {"confirm": True})
    app.waits("closed for its update", lambda: not THIS.alive(gone), seconds)
    app.ends(began)
    over = r"(alive|rolled back|failed) \d"
    app.waits("said how the update ended", lambda: re.search(over, app.reads("operator/update.log")[len(written):]), seconds)
    comes_back(app, before)
    if app.reads("operator/quit"):
        fail("the update's hold was not let go")
    print("\n".join(f"  update.log: {line}" for line in app.reads("operator/update.log")[len(written):].splitlines() if line.strip()), flush=True)


def older_again(app, old, decks):
    app.closes()
    HERE.removes()
    HERE.installs(old.file)
    app.comes_up()
    stands(app, old.version, decks, "The older again")


def by_its_button(app, github, old, new, decks):
    """The person's own Update, by the mouse: its button says *Install* where the app does it by itself, and *Download* where it cannot. An
    installer that is broken as it was published opens the older one again; the whole one the newer, in its place."""
    older_again(app, old, decks)
    hand = Hand(NAME, HERE.program, getattr(HERE, "bundle", None), Path(tempfile.mkdtemp(prefix="pressed-")))
    of = [int(n) for n in new.version.split(".")]
    later = ".".join(str(n) for n in (of[0], of[1], of[2] + 50))
    broken = new.file.with_name(new.file.name.replace(new.version, later))
    broken.write_bytes(new.file.read_bytes()[: new.file.stat().st_size // 2])
    github.publishes(later, broken)
    app.closes()
    app.comes_up()
    was = sum_of(HERE.program)
    pressed(app, hand, later, broken=True)
    if sum_of(HERE.program) != was:
        fail("half an installer changed the program")
    stands(app, old.version, decks, "A broken installer, by its own button: the older again")

    github.releases.pop()
    app.closes()
    app.comes_up()
    pressed(app, hand, new.version)
    stands(app, new.version, decks, "The newer over the older, by its own button")


def pressed(app, hand, version, broken=False):
    """*Update* and *Install* pressed for `version`, until an app is open again."""
    hand.presses(app, rf"Update( to)?( {re.escape(version)})?", lambda: hand.stands(app, "Install"))
    before, began, gone, closed = app.reads("operator/alive.json"), app.ran(), app.pid, app.log().count("closed")

    def begun():
        # It says "Downloading", or the app is gone already.
        try:
            return not hand.stands(app, "Install")
        except (OSError, http.client.HTTPException):
            return True

    THIS.let_go(HERE.program)
    hand.presses(app, "Install", begun)
    app.waits("closed for its update", lambda: not THIS.alive(gone), 300)
    app.ends(began)
    if app.log().count("closed") <= closed:
        fail("the app did not say that it closed")
    # Windows Installer may say in a box of its own that it cannot read a package, and the script waits for it to be put away.
    until = time.monotonic() + 60
    while app.reads("operator/alive.json") == before and time.monotonic() < until:
        time.sleep(1)
    if sys.platform == "win32" and app.reads("operator/alive.json") == before:
        print("  Windows Installer stands after a minute, with a box or its work", flush=True)
        if broken:
            run("taskkill", "/F", "/IM", "msiexec.exe", fails=True)
    comes_back(app, before)
    if app.reads("operator/quit"):
        fail("the update's hold was not let go")


def held_open(app, old, new, decks):
    """The older again, and a file of the app's open in another program as the newer is put over it. Whatever comes of that, what is said
    is what is so."""
    older_again(app, old, decks)
    of = next((one for one in sorted(HERE.program.parent.rglob("*")) if one.is_file() and one != HERE.program), HERE.program)
    holder = HERE.holds(of)
    try:
        updates(app, new, but=(holder.pid,))
        print(f"  held open: {of.name}; its holder {'lives' if holder.poll() is None else 'was ended'}", flush=True)
        stayed = f"so {old.version} stays" in app.ended()
        if not stayed and f"alive {new.version}" not in app.ended():
            fail(f"with a file held open the update ended with: {app.ended()}")
        stands(app, old.version if stayed else new.version, decks, "A file held open")
    finally:
        holder.kill()
        holder.wait(30)


def by_the_system(app, github, of):
    """Linux: the person's own tool puts the next version over the running app."""
    old, new = of["old"], of["new"]
    decks = app.decks()
    offered = app.asks("desk_update")
    if f"Would install {new.version}" not in offered or "Install it by hand" not in offered:
        fail(f"it does not say that {new.version} is to be installed by hand: {offered}")
    app.asks("desk_update", {"confirm": True}, refused=True)

    half = new.file.with_name("half-" + new.file.name)
    half.write_bytes(new.file.read_bytes()[: new.file.stat().st_size // 2])
    if HERE.installs(half, fails=True):
        fail("half a package was taken")
    stands(app, old.version, decks, "Half a package, refused")

    HERE.installs(new.file)
    if not THIS.alive(app.pid):
        fail("the app was ended by the package put over it")
    app.rpc("ping")
    before, began = app.reads("operator/alive.json"), app.ran()
    app.asks("desk_restart")
    app.ends(began)
    comes_back(app, before)
    stands(app, new.version, decks, "The newer over the older, started again by its own word")


class Package:
    def __init__(self, file):
        self.file = file.resolve()
        self.version = re.search(r"\d+\.\d+\.\d+", file.name)[0]


# A whole walk takes five minutes. The app holds some 200 MB in it.
LONGEST, MOST = 20 * 60, 3000


def watched(app, to):
    """Ends the walk where it stands still, or where the app takes the machine's memory, and says what was so: what the machine's own limit
    ends leaves no word, and twice the machine itself was lost (runs 52918955371 and 53036534924)."""
    began, most = time.monotonic(), 0

    def goes(after):
        # Whatever else hangs, a print to a program that no longer reads included.
        last = threading.Timer(after, os._exit, (1,))
        last.daemon = True
        last.start()

    def held():
        """The most that one of the app's processes holds, in MB; none where nobody can tell just now."""
        try:
            return max((round(THIS.holds(pid)[0]) for pid in THIS.own(app)), default=0)
        except (SystemExit, Exception):
            # It ended between two questions.
            return 0

    def looks():
        nonlocal most
        while True:
            time.sleep(10)
            now = held()
            if now > most + 100:
                most = now
                print(f"  the app holds {now} MB", flush=True)
            if now > MOST:
                ends(f"the app holds {now} MB")
            if time.monotonic() - began > LONGEST:
                ends(f"the walk stood still: it is not over after {LONGEST // 60} minutes")

    def ends(why):
        goes(120)
        # In a file first, for a print may be what hangs.
        if to:
            to.mkdir(parents=True, exist_ok=True)
            with open(to / "stood-still.txt", "w", encoding="utf-8") as file:
                file.write(f"{why}\n")
                file.flush()
                faulthandler.dump_traceback(file=file, all_threads=True)
        print(f"FAILED: {why}\nWhere it stands:", flush=True)
        faulthandler.dump_traceback(file=sys.stdout, all_threads=True)
        try:
            print(f"update.log: {app.reads('operator/update.log')[-2000:]}\n{app.log()[-3000:]}", flush=True)
            if sys.platform == "win32":
                print(run("tasklist", "/V", "/FO", "CSV", "/NH", fails=True).stdout, flush=True)
            if to:
                released().HERE.shot(to / "stood-still.png")
            for pid in THIS.own(app):
                THIS.kills(pid)
        except (SystemExit, Exception) as also:
            print(f"(and no more to show: {also})", flush=True)
        os._exit(1)

    goes(LONGEST + 180)
    threading.Thread(target=looks, daemon=True).start()


def main():
    ask = argparse.ArgumentParser()
    for name in ("old", "new", "ends"):
        ask.add_argument(f"--{name}", type=Path, required=True)
    ask.add_argument("--button", action="store_true", help="on Windows and the Macs, the person's own Update alone")
    ask.add_argument("--data", type=Path, help="where the app's folder is copied to at the end, without its keys")
    given = ask.parse_args()
    if os.environ.get("NEUE_THROWAWAY") != "1":
        raise SystemExit("update-walk: it installs and removes an app here. NEUE_THROWAWAY=1 says that it may")
    of = {name: Package(getattr(given, name)) for name in ("old", "new", "ends")}
    folder = Path(tempfile.mkdtemp(prefix="update-walk-")).resolve()
    github = Published(folder / "github")
    for one in ("old", "new"):
        github.publishes(of[one].version, of[one].file)
    if HERE.there()[0]:
        raise SystemExit(f"update-walk: {NAME} is installed here already")
    HERE.installs(of["old"].file)

    def place(app):
        if (data := HERE.data(app)).exists():
            raise SystemExit(f"update-walk: {data} is there already, and may be somebody's")
        return [str(HERE.program)], data

    app = Installed("Rust", of["old"].version, "neue-rs-store.db", folder / "home", place)
    app.out = github
    watched(app, given.data)
    try:
        app.process = app.start()
        app.pid = app.process.pid
        app.opened("drew its window", lambda: "first frame drawn" in app.log() and app.library.is_file())
        time.sleep(3)
        app.closes()
        app.lays()
        app.comes_up()
        decks = app.decks()
        stands(app, of["old"].version, decks, "Installed")
        if sys.platform == "linux":
            by_the_system(app, github, of)
        elif given.button:
            by_its_button(app, github, of["old"], of["new"], decks)
        else:
            by_itself(app, github, of)
        app.closes()
        HERE.removes()
        if HERE.there() != ([], []) or HERE.program.exists():
            fail(f"it is left once it is removed: {HERE.there()}")
        if app.decks() != decks or any(app.reads(name).encode() != body for name, body in MADE_UP.items()):
            fail("removing the app changed the person's folder")
        print("Removed: nothing of the program left, the folder whole", flush=True)
    finally:
        for pid in [*THIS.own(app), *app.ran()]:
            if THIS.alive(pid):
                THIS.kills(pid)
        if given.data and app.data.is_dir():
            import shutil

            keep = shutil.ignore_patterns("secrets", "*.lock", "updates")
            shutil.copytree(app.data, given.data, ignore=keep, dirs_exist_ok=True)


if __name__ == "__main__":
    sys.stdout.reconfigure(line_buffering=True, encoding="utf-8")
    main()
