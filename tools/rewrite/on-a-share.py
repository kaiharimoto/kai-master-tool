"""What a data folder on a share holds, on Windows (B1601): the lock, the rename, a thousand small saves, and the share taken away in the
middle of one and brought back. The app's own doors do the work (`rust/crates/neue-store/tests/on_a_share.rs`); this makes the share.

    on-a-share.py [--many 1000] [--pretend]

It shares a folder of its own with this same computer and maps a drive to it, so it runs only on a machine made to be thrown away, by an
administrator: NEUE_THROWAWAY=1. The share, the drive and the folder are taken down at the end, whatever happened.

First three faults are put in on purpose, and each must be found: a lock that is another file's, a file written over in its place, and a
save that is said to be done before it is. Then all of it without them, by the share's own path and by the drive. What must hold ends it
with 1 where it does not; the rest is figures.

A share on the computer itself has no slow line, no other maker's server and no Offline Files: none of those is tried here.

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
# How long a save may wait for a share that is not there, and a part for its end.
AWAY, LONG = 300, 1200


# What the test harness says of itself.
HARNESS = ("panicked at", "running 1 test", "RUST_BACKTRACE", "failures:", "FAILED", "a_part", "error: io error")


class Fell(Exception):
    """Something that must hold did not."""


def said(words):
    print(words, flush=True)


def powershell(line, may_fail=False):
    run = subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference = 'Stop'; " + line], capture_output=True, text=True, timeout=120)
    if run.returncode and not may_fail:
        raise RuntimeError(f"{line}\n{run.stdout}{run.stderr}")
    return run.stdout.strip()


class Share:
    """The folder, shared as `name`, and the drive that is mapped to it."""

    def __init__(self, folder):
        self.folder, self.name, self.drive = folder, f"neue-trial-{os.getpid()}", None
        self.ways = {}

    def open(self):
        self.there()
        self.drive = next(f"{letter}:" for letter in "ZYXWVUTSR" if not os.path.exists(f"{letter}:\\"))
        path = f"\\\\localhost\\{self.name}"
        subprocess.run(["net", "use", self.drive, path, "/persistent:no"], check=True, capture_output=True, timeout=120)
        self.ways = {"the share's path": Path(path + "\\"), "the drive": Path(self.drive + "\\")}

    def there(self):
        powershell(f"New-SmbShare -Name '{self.name}' -Path '{self.folder}' -FullAccess ([Security.Principal.WindowsIdentity]::GetCurrent().Name) | Out-Null")

    def away(self):
        # Whoever has a file open there is cut off, as by a server that goes.
        powershell(f"Remove-SmbShare -Name '{self.name}' -Force; Get-SmbSession | Close-SmbSession -Force -ErrorAction SilentlyContinue")

    def close(self):
        if self.drive:
            subprocess.run(["net", "use", self.drive, "/delete", "/y"], capture_output=True, timeout=120)
        powershell(f"Get-SmbShare | Where-Object Name -eq '{self.name}' | Remove-SmbShare -Force", may_fail=True)


class Pretend:
    def __init__(self, folder):
        self.folder, self.ways = folder, {"a plain folder": folder}

    def open(self):
        pass

    def there(self):
        self.folder.with_name("away").rename(self.folder)

    def away(self):
        self.folder.rename(self.folder.with_name("away"))

    def close(self):
        pass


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

    def ends(self, long=LONG):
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


def cut(program, share, at, planted=""):
    """The share taken away in the middle of a save, and brought back."""
    fresh(share.folder)
    holder = Part(program, "holds", at)
    if holder.hears(60) != "held":
        raise Fell("the folder could not be held")
    writer, done, went = Part(program, "goes-on", at, planted), 0, None
    while (one := writer.hears(AWAY)) is not None:
        if one.startswith("done "):
            done = int(one[5:])
            if done == 60 and went is None:
                went = time.monotonic()
                share.away()
        else:
            stopped = one
            break
    else:
        raise Fell("the writer ended without a word")
    if went is None:
        raise Fell(f"it stopped before the share was taken away: {stopped}")
    words = [f"away: {stopped}, {time.monotonic() - went:.1f} s after it was taken away was begun"]
    writer.ends(60)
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
    # Not what must hold: the app holds the folder anew where its library went away.
    words.append(f"the lock of a program that lived through it: {'kept' if found == 'taken' else 'gone'}")
    holder.stops()
    return words + Part(program, f"is-there {done}", at).ends()


def built():
    line = ["cargo", "test", "--locked", "-p", "neue-store", "--test", "on_a_share", "--no-run", "--message-format=json-render-diagnostics"]
    run = subprocess.run(line, cwd=RUST, stdout=subprocess.PIPE, text=True, check=True)
    for one in map(json.loads, run.stdout.splitlines()):
        if one.get("executable") and one["target"]["name"] == "on_a_share":
            return one["executable"]
    raise RuntimeError("cargo named no program")


def tried(program, share, many):
    bad, plain = [], Path(tempfile.mkdtemp(prefix="neue-plain-"))

    def one(name, does):
        try:
            for words in does():
                said(f"  {name}: {words}")
        except Fell as why:
            bad.append(name)
            said(f"  {name}: DOES NOT HOLD. {why}")

    def part(words, at, planted=""):
        fresh(plain if at == plain else share.folder)
        return Part(program, words, at, planted).ends()

    first = next(iter(share.ways.values()))
    said("Faults put in on purpose:")
    # Each by the words it has to be found in: a share that could not be used at all is no fault found.
    faults = {
        "lock": ("two programs hold one folder", lambda: part("locks", first, "lock")),
        "torn": ("half a file was read", lambda: part("renames", first, "torn")),
        "early": ("were said to be done", lambda: cut(program, share, first, "early")),
    }
    for fault, (by, does) in faults.items():
        try:
            does()
        except Fell as why:
            if by not in str(why):
                bad.append(f"the fault {fault}")
            said(f"  {fault}: {'found' if by in str(why) else 'NOT FOUND, for something else came first'}. {why}")
        else:
            bad.append(f"the fault {fault}")
            said(f"  {fault}: NOT FOUND, so what follows says nothing")
    try:
        said("This computer's own disk:")
        one("saves", lambda: part(f"saves {many}", plain))
    finally:
        shutil.rmtree(plain, ignore_errors=True)
    for way, at in share.ways.items():
        said(f"By {way}:")
        one("lock", lambda: part("locks", at))
        one("rename", lambda: part("renames", at))
        one("saves", lambda: part(f"saves {many}", at))
        one("cut", lambda: cut(program, share, at))
    if len(share.ways) > 1:
        # Two programs that came to one folder by two ways, and one that has it as its own disk's.
        for way, at in [*list(share.ways.items())[1:], ("the server's own disk", share.folder)]:
            holder = Part(program, "holds", first)
            holder.hears(60)
            one(f"held by the share's path, tried by {way}", lambda: Part(program, "tries", at).ends())
            holder.stops()
    return bad


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("--many", type=int, default=1000)
    asked.add_argument("--pretend", action="store_true")
    asked = asked.parse_args()
    if not asked.pretend and (os.environ.get("NEUE_THROWAWAY") != "1" or os.name != "nt"):
        sys.exit("NEUE_THROWAWAY=1 says this machine may be changed, and it has to be Windows")
    program = built()
    # A run that is called off takes its share down as well.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    home = Path(tempfile.mkdtemp(prefix="neue-share-")).resolve()
    folder = home / "shared"
    folder.mkdir()
    share = (Pretend if asked.pretend else Share)(folder)
    try:
        share.open()
        bad = tried(program, share, asked.many)
    finally:
        for part in Part.all:
            part.stops()
        share.close()
        shutil.rmtree(home, ignore_errors=True)
    said("Does not hold: " + ", ".join(bad) if bad else "All that must hold does.")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
