"""What a data folder on a share holds, on Windows (B1601): the lock, the rename, a thousand small saves, and the share taken away in the
middle of one and brought back. The app's own doors do the work (`rust/crates/neue-store/tests/on_a_share.rs`); this makes the share.

    on-a-share.py [--many 1000] [--minutes 3] [--pretend]

It shares a folder of its own with this same computer and maps a drive to it, so it runs only on a machine made to be thrown away, by an
administrator: NEUE_THROWAWAY=1. Its share, its drive and its folder are taken down at the end, each by itself, also where it fell or was called
off, and what stayed is said. Ended by force, it leaves them.

First five faults are put in on purpose, and each must be found: a lock that is another file's, a file written over in its place, one taken
away before the next has its name, a save that never goes through, and one that is said to be done before it is. Then all of it without them, by the share's own path and by the drive. What must hold ends it
with 1 where it does not; the rest is figures.

It is cut three ways: the share taken away for a moment; taken away for some minutes, with the lines closed that have a file open in it; and
the machine's file server stopped and started again, with what stood on it: for a while this machine shares no file at all. A program lives through each with the folder held, and is asked whether its own line
still stands, and then to hold the folder anew, which the server must know of. Of the last two its line must be seen to be cut, or they showed nothing.

A share on the computer itself has no second computer, no slow line, no other maker's server and no Offline Files: none of those is tried here.

`--pretend` takes a plain folder for the share, and renames it away and back: the script itself tried, on any system.
"""

import argparse
import json
import os
import queue
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

RUST = Path(__file__).resolve().parents[2] / "rust"
# How long a save may wait for a share that is not there, a part for its end, and the thousand saves for theirs.
AWAY, SOON, LONG = 300, 240, 1200


# What the test harness says of itself.
HARNESS = ("panicked at", "running 1 test", "RUST_BACKTRACE", "failures:", "FAILED", "a_part", "error: io error")


class Fell(Exception):
    """Something that must hold did not."""


def said(words):
    print(words, flush=True)


def ran(line, long=120):
    """A program of the system's, run to its end; what it said where it failed."""
    run = subprocess.run(line, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace", timeout=long)
    if run.returncode:
        raise RuntimeError(f"{line[0]} ended with {run.returncode}: {' '.join((run.stdout + ' ' + run.stderr).split())[:600]}")
    return run.stdout.strip()


def powershell(line):
    # Ended by a word of its own: else one that was let fail in silence, as the last there is, is a fault without a word.
    return ran(["powershell", "-NoProfile", "-NonInteractive", "-Command", f"$ErrorActionPreference = 'Stop'; {line}; exit 0"])


# What a step may fall on, that is said and gone on from.
FALLS = (Fell, RuntimeError, OSError, subprocess.SubprocessError)


class Share:
    """The folder, shared as `name`, and the drive that is mapped to it."""

    def __init__(self, folder):
        self.folder, self.name = folder, f"neue-trial-{os.getpid()}"
        self.path, self.ways, self.gone, self.fell = f"\\\\localhost\\{self.name}", {}, True, None
        # Nobody else's share, though it had this name: by its folder too.
        self.cuts, self.stopped, self.stood = True, False, []
        self.its = f"Get-SmbShare | Where-Object {{ $_.Name -eq '{self.name}' -and $_.Path -eq '{folder}' }}"

    def open(self):
        self.there()
        self.ways = {"the share's path": Path(self.path + "\\")}
        fell = "no letter is free"
        for letter in "ZYXWVUTSR":
            # A letter that is somebody's, also one remembered for a share that is away, is refused, and the next one asked for.
            if os.path.exists(f"{letter}:\\"):
                continue
            try:
                ran(["net", "use", f"{letter}:", self.path, "/persistent:no"])
            except (RuntimeError, subprocess.TimeoutExpired) as why:
                fell = why
                continue
            self.ways["the drive"] = Path(f"{letter}:\\")
            return
        # Its own path is still to be tried.
        self.fell = f"no drive could be mapped: {fell}"

    def there(self):
        if self.stopped:
            self.serves()
        if self.gone:
            # A server that has just begun may not take one yet. Temporary: it goes with the server's end, were this one ended by force.
            until = time.monotonic() + 60
            while True:
                try:
                    powershell(f"if (-not ({self.its})) {{ New-SmbShare -Temporary:$true -Name '{self.name}' -Path '{self.folder}' -FullAccess ([Security.Principal.WindowsIdentity]::GetCurrent().Name) | Out-Null }}")
                    break
                except RuntimeError:
                    if time.monotonic() > until:
                        raise
                    time.sleep(2)
            self.gone = False

    def serves(self):
        """The file server started again, and what ran on it."""
        powershell("Start-Service LanmanServer" + "".join(f"; Start-Service '{one}'" for one in self.stood))
        self.stopped = False

    def away(self, how):
        self.gone = True
        if how == "restart":
            self.stood = powershell("Get-Service LanmanServer -DependentServices | Where-Object Status -eq 'Running' | ForEach-Object Name").split()
            self.stopped = True
            powershell("Stop-Service LanmanServer -Force")
            return
        # Whoever has a file open in it is cut off, as by a server that goes. In a long cut their whole session goes, with whatever else
        # the same user has open by it.
        lines = "foreach ($id in ($open.SessionId | Select-Object -Unique)) { Close-SmbSession -SessionId $id -Force -ErrorAction SilentlyContinue }"
        powershell(f"$open = @(Get-SmbOpenFile | Where-Object {{ ([string]$_.Path).StartsWith('{self.folder}\\') }}); {self.its} | Remove-SmbShare -Force; $open | Close-SmbOpenFile -Force -ErrorAction SilentlyContinue; " + (lines if how == "long" else ""))

    def takes_down(self):
        """Each step by itself, and only what is its own: the drive by what it is mapped to."""
        server = {"the file server, which is stopped": self.serves} if self.stopped else {}
        return server | {
            f"a drive mapped to {self.path}": lambda: powershell(f"Get-SmbMapping | Where-Object RemotePath -eq '{self.path}' | Remove-SmbMapping -Force"),
            f"the share {self.name}": lambda: powershell(f"{self.its} | Remove-SmbShare -Force"),
        }


class Pretend:
    def __init__(self, folder):
        self.folder, self.ways, self.gone, self.fell = folder, {"a plain folder": folder}, False, None
        # Whoever has a file open in a folder that is renamed has it still.
        self.cuts = False

    def open(self):
        if os.name != "nt":
            link = self.folder.with_name("link")
            link.symlink_to(self.folder)
            self.ways["a link to it"] = link

    def there(self):
        if self.gone:
            self.folder.with_name("away").rename(self.folder)
            self.gone = False

    def away(self, _):
        self.folder.rename(self.folder.with_name("away"))
        self.gone = True

    def takes_down(self):
        return {}


class Part:
    """A part at work in a program of its own."""

    all = []

    def __init__(self, program, part, at, planted=""):
        around = dict(os.environ, NEUE_SHARE_PART=part, NEUE_SHARE_AT=str(at), NEUE_SHARE_PLANTED=planted, RUST_BACKTRACE="0")
        self.part, self.words, self.rest = part, queue.Queue(), []
        self.run = subprocess.Popen([program, "a_part", "--exact", "--ignored", "--nocapture"], env=around, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
        Part.all.append(self)
        threading.Thread(target=self.reads, daemon=True).start()

    def reads(self):
        for line in self.run.stdout:
            _, is_said, words = line.rstrip("\r\n").partition("share: ")
            if is_said:
                self.words.put(words)
            elif line.strip():
                self.rest.append(line.rstrip())
        self.words.put(None)

    def hears(self, long):
        """The next thing it says; None once it has ended."""
        try:
            return self.words.get(timeout=long)
        except queue.Empty:
            raise Fell(f"{self.part}: not a word for {long} s") from None

    def asks(self, what=""):
        """Whether the line of a part that lives through a cut still stands, in its own words; or what it says of being asked for `what`."""
        self.run.stdin.write(what + "\n")
        self.run.stdin.flush()
        if (word := self.hears(AWAY)) is None:
            raise Fell(f"{self.part}: it has ended: {' '.join(self.rest)[-300:]}")
        return word

    def ends(self, long=SOON):
        """All it says until its end, which must be a good one."""
        until, words = time.monotonic() + long, []
        while (one := self.hears(max(1, until - time.monotonic()))) is not None:
            words.append(one)
        if self.run.wait(60):
            raise Fell(f"{self.part}: " + " | ".join(line.strip() for line in self.rest if not any(plain in line for plain in HARNESS))[:600])
        return words

    def stops(self):
        if self.run.poll() is None:
            self.run.kill()
            self.run.wait(60)


def fresh(folder):
    """The shared folder emptied, from this computer's own side. Whoever was ended by force may have a file open for a moment yet."""
    until = time.monotonic() + 30
    while True:
        try:
            for one in folder.iterdir():
                one.unlink()
            return
        except OSError as why:
            if time.monotonic() > until:
                raise Fell(f"the folder could not be emptied: {why}") from None
            time.sleep(0.5)


def cut(program, share, at, planted="", how="brief", minutes=0):
    """The share taken away in the middle of a save, `how` and for so long, and brought back, whatever comes between."""
    fresh(share.folder)
    parts = []
    try:
        return cut_by(program, share, at, planted, parts, how, minutes)
    finally:
        # The way back first: whoever waits for the share ends by it.
        for step in [share.there, *[part.stops for part in parts]]:
            try:
                step()
            except FALLS as why:
                said(f"  after a cut: {why}")


def cut_by(program, share, at, planted, parts, how, minutes):
    holder = Part(program, "lives", at)
    parts.append(holder)
    if holder.hears(60) != "held":
        raise Fell("the folder could not be held")
    if (line := holder.asks()) != "line stands":
        raise Fell(f"before any cut: {line}")
    writer, done, went = Part(program, "goes-on", at, planted), 0, None
    parts.append(writer)
    while (one := writer.hears(AWAY)) is not None:
        if one.startswith("done "):
            done = int(one[5:])
            if done == 60 and went is None:
                went = time.monotonic()
                share.away(how)
        else:
            stopped = one
            break
    else:
        raise Fell("the writer ended without a word")
    if went is None:
        raise Fell(f"it stopped before the share was taken away: {stopped}")
    words = [f"away: {stopped}, {time.monotonic() - went:.1f} s after it was taken away was begun"]
    writer.ends(60)
    lines = [holder.asks()]
    if minutes:
        time.sleep(minutes * 60)
        lines.append(holder.asks())
    words.append(f"while it was away, for {time.monotonic() - went:.0f} s, to one that lived through it: {'; then '.join(lines)}")
    if how != "brief" and share.cuts and not all(line.startswith("line cut") for line in lines):
        raise Fell(f"its line was not cut, so this showed nothing: {'; then '.join(lines)}")
    share.there()
    back = time.monotonic()
    while True:
        try:
            found = Part(program, "tries", at).ends(AWAY)[0]
            if not found.startswith("cannot"):
                break
        except (Fell, IndexError):
            found = "nothing"
        if time.monotonic() - back > AWAY:
            raise Fell(f"the share was brought back and is not to be used: {found}")
        time.sleep(1)
    words.append(f"back: used again after {time.monotonic() - back:.1f} s")
    # A figure: where it is gone, whoever lived through it has to hold the folder anew before a byte is written.
    # Another program of this computer is answered by this computer's own end of the line, which may go by what it remembers of one that is
    # dead. What another computer would be told is what the server has, and that is asked on the server's own disk.
    there = Part(program, "tries", share.folder).ends(AWAY)[0]
    line = holder.asks()
    lost = ", so IT CAN WRITE WITH THE FOLDER ANOTHER'S" if line == "line stands" and there != "taken" else ""
    kept = {True: "kept", False: "gone"}
    words.append(f"once it is back: the lock of the one that lived through it is {kept[found == 'taken']} to another program here and {kept[there == 'taken']} at the server, and its {line}{lost}")
    # What the app is to do before its next write: it must not be shut out by its own dead hold, and the server must know of the new one.
    anew = holder.asks("anew")
    there = Part(program, "tries", share.folder).ends(AWAY)[0]
    words.append(f"held anew: {anew}; {kept[there == 'taken']} at the server")
    if not anew.startswith("held") or there != "taken":
        raise Fell("the folder could not be held anew: " + " | ".join(words))
    holder.stops()
    return words + Part(program, f"is-there {done}", at).ends()


def keeps_out(program, first, at):
    """The folder held by the share's path, and tried by another way to it."""
    holder = Part(program, "holds", first)
    try:
        if (word := holder.hears(60)) != "held":
            raise Fell(f"the folder could not be held: {word}")
        if (found := Part(program, "tries", at).ends()) != ["taken"]:
            raise Fell(f"two programs hold one folder: it was {found} to the second")
        return ["the second was kept out"]
    finally:
        holder.stops()


def built():
    line = ["cargo", "test", "--locked", "-p", "neue-store", "--test", "on_a_share", "--no-run", "--message-format=json-render-diagnostics"]
    run = subprocess.run(line, cwd=RUST, stdout=subprocess.PIPE, text=True, check=True)
    for one in map(json.loads, run.stdout.splitlines()):
        if one.get("executable") and one["target"]["name"] == "on_a_share":
            return one["executable"]
    raise RuntimeError("cargo named no program")


def tried(program, share, many, minutes):
    bad, plain = [], share.folder.with_name("plain")
    plain.mkdir()
    if share.fell:
        bad.append("the drive")
        said(share.fell)

    def one(name, does):
        try:
            for words in does():
                said(f"  {name}: {words}")
        except FALLS as why:
            bad.append(name)
            said(f"  {name}: DOES NOT HOLD. {why}")

    def part(words, at, planted="", long=SOON):
        fresh(plain if at == plain else share.folder)
        return Part(program, words, at, planted).ends(long)

    first = next(iter(share.ways.values()))
    said("Faults put in on purpose:")
    # Each by the words it has to be found in: a share that could not be used at all is no fault found.
    faults = {
        "lock": ("two programs hold one folder", lambda: part("locks", first, "lock")),
        "torn": ("half a file was read", lambda: part("renames", first, "torn")),
        "gap": ("no file was there between two", lambda: part("renames", first, "gap")),
        "never": ("a save was refused for", lambda: part("renames", first, "never")),
        "early": ("were said to be done", lambda: cut(program, share, first, "early")),
    }
    for fault, (by, does) in faults.items():
        try:
            does()
        except FALLS as why:
            if by not in str(why):
                bad.append(f"the fault {fault}")
            said(f"  {fault}: {'found' if by in str(why) else 'NOT FOUND, for something else came first'}. {why}")
        else:
            bad.append(f"the fault {fault}")
            said(f"  {fault}: NOT FOUND, so what follows says nothing")
    said("This computer's own disk:")
    one("rename", lambda: part("renames", plain))
    one("saves", lambda: part(f"saves {many}", plain, long=LONG))
    for way, at in share.ways.items():
        said(f"By {way}:")
        one("lock", lambda: part("locks", at))
        one("rename", lambda: part("renames", at))
        one("saves", lambda: part(f"saves {many}", at, long=LONG))
        one("cut for a moment", lambda: cut(program, share, at))
        one(f"cut for {minutes} minutes", lambda: cut(program, share, at, how="long", minutes=minutes))
        one("the server started again", lambda: cut(program, share, at, how="restart"))
    if len(share.ways) > 1:
        # Two programs that came to one folder by two ways, and one that has it as its own disk's.
        for way, at in [*list(share.ways.items())[1:], ("the server's own disk", share.folder)]:
            one(f"held by the share's path, tried by {way}", lambda at=at: keeps_out(program, first, at))
    return bad


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("--many", type=int, default=1000)
    asked.add_argument("--minutes", type=float, default=3)
    asked.add_argument("--pretend", action="store_true")
    asked = asked.parse_args()
    if not asked.pretend and (os.environ.get("NEUE_THROWAWAY") != "1" or os.name != "nt"):
        sys.exit("NEUE_THROWAWAY=1 says this machine may be changed, and it has to be Windows")
    program = built()
    # A run that is called off takes its share down as well: Ctrl+Break on Windows, after a Ctrl+C.
    for name in ("SIGTERM", "SIGBREAK"):
        if hasattr(signal, name):
            signal.signal(getattr(signal, name), lambda *_: sys.exit(143))
    home = Path(tempfile.mkdtemp(prefix="neue-share-")).resolve()
    folder = home / "shared"
    folder.mkdir()
    share, bad = (Pretend if asked.pretend else Share)(folder), ["the run, which did not come to its end"]
    try:
        share.open()
        bad = tried(program, share, asked.many, asked.minutes)
    except FALLS as why:
        said(f"It could not go on: {why}")
    finally:
        # Not to be called off in the middle of it.
        for name in ("SIGINT", "SIGTERM", "SIGBREAK"):
            if hasattr(signal, name):
                signal.signal(getattr(signal, name), signal.SIG_IGN)
        steps = {f"the part {part.part}, the {n}th": part.stops for n, part in enumerate(Part.all, 1)} | share.takes_down()
        for what, step in (steps | {f"the folder {home}": lambda: shutil.rmtree(home)}).items():
            try:
                step()
            except FALLS as why:
                bad.append(f"the taking down of {what}")
                said(f"It stayed: {what}. {why}")
    said("Does not hold: " + ", ".join(bad) if bad else "All that must hold does.")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
