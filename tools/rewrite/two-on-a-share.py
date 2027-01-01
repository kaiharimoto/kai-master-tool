"""Two computers with one data folder on a share (B1601): the line cut while each of them writes, one that sleeps, and one that is refused.

    two-on-a-share.py [--pretend] [--only <a part of a try's name>]

Each computer is a program of its own that opens the folder as the app does and lives on with it (`rust/crates/neue-host/tests/two_on_a_share.rs`).
This makes the share, cuts the line of one of them, and holds what they say: nobody opens what another has, nothing is written over another's
work, and nothing that was said to be saved is gone.

On Windows both reach one folder over the network: the first by `\\\\localhost`, the second by `\\\\127.0.0.1`, which are two servers to
Windows and so two lines, and by a share of its own, so that one is cut and the other is not. The server sees two that have nothing of each other. It is
one machine all the same. What it cannot show: two clocks that differ, for both programs go by the one there is; a server that lets go of a lock
late, for the session is closed at once here and no time runs out; a laptop's own sleep, for a program is stopped and not the computer; a slow line, a box that
runs Samba, and Offline Files. It runs on a
machine made to be thrown away, by an administrator (NEUE_THROWAWAY=1), and takes down what is its own at the end.

`--pretend` has a plain folder for the share and tells a program that its line is cut: the script and the app's part of it, on Linux or a Mac.

Two faults are put in on purpose first, and each must be found: a save that is said before it is made, and a computer that writes over what another
did meanwhile. Each try takes a minute or more, for that long is another computer's file watched.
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
WINDOWS = os.name == "nt"
# How long a word is waited for: a minute is watched at a start, and a share that is gone may take Windows a minute to give up.
SOON, LONG = 90, 300


class Fell(Exception):
    """Something that must hold did not."""


FALLS = (Fell, RuntimeError, OSError, subprocess.SubprocessError)


def said(words):
    print(words, flush=True)


def holds(what, words):
    if not what:
        raise Fell(words)


def powershell(line):
    run = subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", f"$ErrorActionPreference = 'Stop'; {line}; exit 0"], stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace", timeout=180)
    if run.returncode:
        raise RuntimeError(f"powershell ended with {run.returncode}: {' '.join((run.stdout + ' ' + run.stderr).split())[:600]}")
    return run.stdout.strip()


class Program:
    """One computer at work."""

    all = []

    def __init__(self, computer, part, answer="no", waits=5, planted=""):
        around = dict(os.environ, NEUE_TRIAL_PART=part, NEUE_TRIAL_AT=str(computer.at), NEUE_TRIAL_HERE=str(computer.here), NEUE_TRIAL_NAME=computer.name, NEUE_TRIAL_ANSWER=answer, NEUE_TRIAL_WAITS=str(waits), NEUE_TRIAL_PLANTED=planted, NEUE_THROWAWAY="1", RUST_BACKTRACE="0")
        self.name, self.words, self.rest, self.heard = computer.name, queue.Queue(), [], []
        self.run = subprocess.Popen([computer.program, "a_part", "--exact", "--ignored", "--nocapture"], env=around, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
        Program.all.append(self)
        threading.Thread(target=self.reads, daemon=True).start()

    def reads(self):
        for line in self.run.stdout:
            _, is_said, words = line.rstrip("\r\n").partition("share: ")
            if is_said:
                self.words.put(words)
            elif line.strip():
                self.rest.append(line.rstrip())
        self.words.put(None)

    def next(self, long):
        try:
            word = self.words.get(timeout=max(0.01, long))
        except queue.Empty:
            return None
        if word is None:
            self.words.put(None)
            raise Fell(f"{self.name} ended: {' '.join(self.rest)[-400:]}; it had said {self.heard[-4:]}")
        self.heard.append(word)
        return word

    def until(self, begins, long=SOON, never=()):
        """The next thing it says that begins so; and none of `never` before it."""
        end = time.monotonic() + long
        while (left := end - time.monotonic()) > 0:
            word = self.next(left)
            if word is None:
                break
            holds(not any(word.startswith(one) for one in never), f"{self.name} says {word!r}, before {begins!r}")
            if word.startswith(begins):
                return word
        raise Fell(f"{self.name}: {begins!r} did not come within {long} s; it said {self.heard[-4:]}")

    def quiet(self, long, never):
        """Nothing that begins with one of `never`, for so long."""
        end = time.monotonic() + long
        while (left := end - time.monotonic()) > 0:
            word = self.next(left)
            holds(word is None or not any(word.startswith(one) for one in never), f"{self.name} says {word!r}")

    def asks(self, what):
        try:
            self.run.stdin.write(what + "\n")
            self.run.stdin.flush()
        except OSError as why:
            raise Fell(f"{self.name} is not there to be asked for {what!r}: {why}; it had said {self.heard[-4:]}, and {' '.join(self.rest)[-500:]}") from None

    def saves(self, many):
        """So many more saves heard; the last of them."""
        for _ in range(many):
            last = int(self.until("saved ", LONG).split()[1])
        return last

    def all_it_said(self):
        """What it has said by now heard; the last it said to be saved, or none."""
        try:
            while self.next(0.1) is not None:
                pass
        except Fell:
            pass
        return max((int(word.split()[1]) for word in self.heard if word.startswith("saved ")), default=None)

    def closes(self):
        self.asks("close")
        self.until("closed")
        self.ends()

    def ends(self):
        if self.run.wait(SOON):
            raise Fell(f"{self.name}: {' '.join(self.rest)[-600:]}")

    def sleeps(self, asleep):
        if WINDOWS:
            import ctypes

            kernel, ntdll = ctypes.windll.kernel32, ctypes.windll.ntdll
            kernel.OpenProcess.restype = ctypes.c_void_p
            # To suspend it and to wake it, and nothing else.
            handle = ctypes.c_void_p(kernel.OpenProcess(0x0800, False, self.run.pid))
            holds(handle.value, f"{self.name} cannot be sent to sleep")
            went = (ntdll.NtSuspendProcess if asleep else ntdll.NtResumeProcess)(handle)
            kernel.CloseHandle(handle)
            holds(went == 0, f"{self.name} could not be {'sent to sleep' if asleep else 'woken'}: {went:#x}")
        else:
            self.run.send_signal(signal.SIGSTOP if asleep else signal.SIGCONT)

    def stops(self):
        if self.run.poll() is None:
            self.run.kill()
            self.run.wait(60)


class Computer:
    def __init__(self, program, name, at, here):
        self.program, self.name, self.at, self.here = program, name, at, here
        here.mkdir(parents=True, exist_ok=True)

    def does(self, part, **how):
        return Program(self, part, **how)


class Pretend:
    """A plain folder, and a program that is told that its line is cut."""

    def __init__(self, home):
        self.folder = home / "neue-trial-share"
        self.folder.mkdir()
        self.at = {"Attic": self.folder / "data", "Cellar": self.folder / "data"}

    def cuts(self, program):
        program.asks("cut")

    def mends(self, program):
        program.asks("mended")

    def whole(self):
        """As it was before a try."""

    def takes_down(self):
        return {}


class Shares:
    """The folder shared twice, and each computer with a line of its own to it."""

    def __init__(self, home):
        self.folder = home / "neue-trial-share"
        self.folder.mkdir()
        self.names = {"Attic": f"neue-trial-a-{os.getpid()}", "Cellar": f"neue-trial-b-{os.getpid()}"}
        servers = {"Attic": "localhost", "Cellar": "127.0.0.1"}
        self.at = {name: Path(f"\\\\{servers[name]}\\{share}\\data") for name, share in self.names.items()}
        for share in self.names.values():
            self.there(share)

    def its(self, share):
        return f"Get-SmbShare | Where-Object {{ $_.Name -eq '{share}' -and $_.Path -eq '{self.folder}' }}"

    def is_shared(self, name):
        return bool(powershell(f"({self.its(self.names[name])}).Name").strip())

    def there(self, share):
        # Temporary: it goes with the server's end, were this one ended by force.
        powershell(f"if (-not ({self.its(share)})) {{ New-SmbShare -Temporary:$true -Name '{share}' -Path '{self.folder}' -FullAccess ([Security.Principal.WindowsIdentity]::GetCurrent().Name) | Out-Null }}")

    def sessions(self):
        return powershell("(Get-SmbSession | ForEach-Object { \"$($_.ClientComputerName) has $($_.NumOpens) open\" }) -join ', '") or "none"

    def session_of(self, name):
        """The server's number for the line that `name` has: the one in which a file stands that is opened by its own way. Not told by an address, of
        which Windows has two for this machine."""
        of = f"whose-{name}"
        with (self.at[name].parent / of).open("w"):
            found = powershell(f"(Get-SmbOpenFile | Where-Object {{ $_.Path -like '*{of}' -or $_.ShareRelativePath -like '*{of}' }} | Select-Object -ExpandProperty SessionId -Unique) -join ' '").split()
        holds(len(found) == 1, f"which line is {name}'s is not known: {found or 'none'}")
        return found[0]

    def cuts(self, program):
        """Its share gone, and its session with every file it had open: as a server does to who is away. The other's stands."""
        share, before = self.names[program.name], self.sessions()
        lines = {name: self.session_of(name) for name in self.names if self.is_shared(name)}
        holds(len(set(lines.values())) == len(lines), f"both have one line to the server ({lines}): to cut one would cut the other, and this trial would show nothing")
        powershell(f"{self.its(share)} | Remove-SmbShare -Force; Close-SmbSession -SessionId {lines[program.name]} -Force -ErrorAction SilentlyContinue")
        said(f"    {program.name} is cut. The server's sessions before: {before}; after: {self.sessions()}")

    def mends(self, program):
        self.there(self.names[program.name])

    def whole(self):
        for share in self.names.values():
            self.there(share)

    def takes_down(self):
        return {f"the share {share}": lambda share=share: powershell(f"{self.its(share)} | Remove-SmbShare -Force") for share in self.names.values()}


ASKS, SAVED, LOST = "asked ", "saved ", "log another computer"


def opens(computer, **how):
    """It opened, and how many cards its deck has; not a question on the way."""
    one = computer.does("opens", **how)
    return one, int(one.until("open ", LONG, never=(ASKS, "taken", "told")).split()[1])


def after_a_minute(computer, other, answer, waits=60):
    """Opened where `other` left it open: watched for a minute, and then asked about."""
    began = time.monotonic()
    one = computer.does("opens", answer=answer, waits=waits)
    one.until("window Seeing whether", LONG)
    words = one.until(ASKS, LONG, never=("open ",))
    took = time.monotonic() - began
    holds(other in words, f"{other} is not named: {words}")
    holds(took >= 60, f"it was asked after {took:.0f} s, before three renewals of an open one")
    return one, took


def stands(seat, decks, beside=0):
    """Each of `decks` is in the library, which is sound; and so many are kept beside it, or more."""
    words = seat["Cellar"].does("decks", waits=60).until("decks ", LONG)
    found, rest = words.removeprefix("decks ").split(" beside ")
    found = [int(one) for one in found.split()]
    holds(all(any(one in found for one in (deck if isinstance(deck, tuple) else (deck,))) for deck in decks), f"{decks} are to be there: {words}")
    holds(len(found) - 1 + int(rest) >= beside, f"what was typed and not saved is nowhere: {words}")
    return words


def refused(way, seat, _):
    """One has it, and the other is told who and since when; then the other way round, with no question after a close."""
    attic, _n = opens(seat["Attic"])
    told = seat["Cellar"].does("opens").until("taken ", LONG, never=("open ", ASKS))
    holds("\u201cAttic\u201d since" in told, f"who has it is not said: {told}")
    attic.asks("deck 45")
    attic.until("saved 45")
    attic.closes()
    cellar, cards = opens(seat["Cellar"])
    holds(cards == 45, f"it opened with {cards} cards, and 45 were saved")
    told = seat["Attic"].does("opens").until("taken ", LONG, never=("open ", ASKS))
    holds("\u201cCellar\u201d since" in told, f"who has it is not said: {told}")
    cellar.closes()
    return stands(seat, [45])


def nobody(way, seat, planted):
    """The line cut in the middle of a row of saves, and nobody there meanwhile: it goes on by itself, and nothing that was said is gone."""
    attic, _n = opens(seat["Attic"], planted=planted)
    attic.asks("goes-on")
    last = attic.saves(40)
    way.cuts(attic)
    began = time.monotonic()
    while time.monotonic() - began < 45:
        word = attic.next(1)
        last = int(word.split()[1]) if word and word.startswith(SAVED) else last
    attic.asks("how")
    how = attic.until("so ", LONG)
    holds("line cut" in how and "so owes line" in how, f"its line was not cut, so this showed nothing: {how}")
    way.mends(attic)
    back = time.monotonic()
    attic.until("log the network drive is back as it was", LONG, never=(LOST, "again"))
    took = time.monotonic() - back
    first = attic.saves(1)
    holds(first in (last + 1, last + 2), f"{last} was said before the cut, and {first} came after it")
    last = attic.saves(20)
    attic.asks("stays")
    attic.asks("how")
    last = max([last] + [int(word.split()[1]) for word in attic.heard if word.startswith(SAVED)])
    attic.closes()
    last = max(int(word.split()[1]) for word in attic.heard if word.startswith(SAVED))
    return f"{how}; held again {took:.0f} s after it was back; {stands(seat, [(last, last + 1)])}"


def another(way, seat, planted):
    """The line of one cut in the middle of a row of saves, and the other opens the folder: asked first, and its work stands."""
    attic, _n = opens(seat["Attic"], planted=planted)
    attic.asks("goes-on")
    attic.saves(40)
    way.cuts(attic)
    time.sleep(5)
    no, took = after_a_minute(seat["Cellar"], "Attic", "no")
    no.until("not opened", never=("open ",))
    no.ends()
    cellar, _t = after_a_minute(seat["Cellar"], "Attic", "yes")
    cards = int(cellar.until("open ", LONG).split()[1])
    last = attic.all_it_said()
    holds(cards in (last, last + 1), f"{last} was said to be saved, and {cards} are there for the other")
    cellar.asks("deck 2500")
    cellar.until("saved 2500", LONG)
    way.mends(attic)
    attic.until(LOST, LONG, never=(SAVED,))
    attic.quiet(30, (SAVED, "again"))
    cellar.asks("deck 2600")
    cellar.until("saved 2600", LONG)
    cellar.closes()
    attic.until("again", LONG, never=(SAVED,))
    attic.until("closed", LONG)
    attic.ends()
    words = stands(seat, [2600], beside=1)
    attic, cards = opens(seat["Attic"])
    attic.closes()
    return f"asked after {took:.0f} s; {words}; the first opens again with {cards}"


def each(way, seat, _):
    """Both are cut, each while it writes, one after the other: the first comes back to the second's work, which was said to be saved."""
    attic, _n = opens(seat["Attic"])
    attic.asks("goes-on")
    attic.saves(30)
    way.cuts(attic)
    time.sleep(5)
    last = attic.all_it_said()
    cellar, _t = after_a_minute(seat["Cellar"], "Attic", "yes")
    cards = int(cellar.until("open ", LONG).split()[1])
    holds(cards in (last, last + 1), f"{last} was said to be saved by the first, and {cards} are there for the other")
    cellar.asks("deck 1000")
    cellar.until("saved 1000", LONG)
    cellar.asks("goes-on")
    last = cellar.saves(30)
    way.cuts(cellar)
    time.sleep(5)
    last = cellar.all_it_said()
    way.mends(attic)
    attic.until("again", LONG, never=(SAVED,))
    attic.until("closed", LONG)
    attic.ends()
    again, _t = after_a_minute(seat["Attic"], "Cellar", "yes")
    # Its own deck, which it could not save, is open beside the second's.
    again.until("open ", LONG)
    way.mends(cellar)
    cellar.until(LOST, LONG, never=(SAVED, "again"))
    again.asks("deck 2700")
    again.until("saved 2700", LONG)
    again.closes()
    cellar.until("again", LONG, never=(SAVED,))
    cellar.until("closed", LONG)
    return stands(seat, [(last, last + 1), 2700], beside=1)


def asleep(way, seat, _):
    """One sleeps with a change that is owed, its line is cut and is there again before it wakes, and the other has the folder by then."""
    attic, _n = opens(seat["Attic"])
    attic.asks("deck 60")
    attic.until("saved 60")
    attic.asks("goes-on")
    last = attic.saves(10)
    if isinstance(way, Pretend):
        way.cuts(attic)
        time.sleep(1)
    attic.sleeps(True)
    try:
        if not isinstance(way, Pretend):
            way.cuts(attic)
            way.mends(attic)
        cellar, _t = after_a_minute(seat["Cellar"], "Attic", "yes")
        cards = int(cellar.until("open ", LONG).split()[1])
        holds(cards >= last, f"{last} was said to be saved before it slept, and {cards} are there for the other")
        cellar.asks("deck 2800")
        cellar.until("saved 2800", LONG)
    finally:
        attic.sleeps(False)
    if isinstance(way, Pretend):
        way.mends(attic)
    said_before = len(attic.heard)
    attic.until(LOST, LONG)
    woke = [word for word in attic.heard[said_before:] if word.startswith(SAVED)]
    # What it had been told before it slept may be read only now.
    holds(len(woke) <= 1 + cards - last, f"it woke and saved: {woke}")
    attic.quiet(30, (SAVED, "again"))
    cellar.closes()
    attic.until("again", LONG, never=(SAVED,))
    attic.until("closed", LONG)
    return stands(seat, [2800], beside=1)


def listed(way, seat, _):
    """How long it is until one sees the file another computer wrote in `open/`: Windows keeps a folder's listing for some seconds."""
    opened, _n = opens(seat["Cellar"])
    opened.closes()
    looks = seat["Attic"].does("listed made0000.json")
    looks.until("looks")
    time.sleep(3)
    began = time.monotonic()
    (Path(seat["Cellar"].at) / "open" / "made0000.json").write_text("{}", encoding="utf-8")
    words = looks.until("seen ", 70)
    return f"{words}, in ms from before it was written by some 3 s; it took {time.monotonic() - began:.1f} s"


TRIES = {
    "one at a time": refused,
    "what another sees": listed,
    "cut, and nobody came": nobody,
    "cut, and another came": another,
    "each of them cut": each,
    "asleep": asleep,
}
# Each by the try it is put in, and by the words it has to be found in.
FAULTS = {
    "early": (nobody, ("are to be there", "was said before the cut")),
    "over": (another, ("are to be there", "says 'saved", "decks")),
}


def built():
    line = ["cargo", "test", "--locked", "-p", "neue-host", "--test", "two_on_a_share", "--no-run", "--message-format=json-render-diagnostics"]
    run = subprocess.run(line, cwd=RUST, stdout=subprocess.PIPE, text=True, check=True)
    for one in map(json.loads, run.stdout.splitlines()):
        if one.get("executable") and one["target"]["name"] == "two_on_a_share":
            return one["executable"]
    raise RuntimeError("cargo named no program")


def tried(program, home, way, only):
    bad = []

    def once(does, planted=""):
        """A folder of its own, as two computers that never saw it have it."""
        until = time.monotonic() + 30
        while True:
            try:
                for one in way.folder.iterdir():
                    shutil.rmtree(one)
                break
            except OSError as why:
                # Whoever was ended by force may have a file open at the server for a moment yet.
                if time.monotonic() > until:
                    raise Fell(f"the folder could not be emptied: {why}") from None
                time.sleep(0.5)
        (way.folder / "data").mkdir()
        kept = Path(tempfile.mkdtemp(prefix="kept-", dir=home))
        seat = {name: Computer(program, name, at, kept / name) for name, at in way.at.items()}
        begun = len(Program.all)
        seed = seat["Cellar"].does("seeds")
        seed.until("seeded")
        seed.ends()
        try:
            return does(way, seat, planted)
        finally:
            for one in Program.all[begun:]:
                one.stops()
            way.whole()

    for fault, (does, by) in FAULTS.items():
        if only and only not in "faults":
            continue
        try:
            once(does, fault)
        except FALLS as why:
            found = any(words in str(why) for words in by)
            said(f"The fault {fault}: {'found' if found else 'NOT FOUND, for something else came first'}. {why}")
        else:
            found = False
            said(f"The fault {fault}: NOT FOUND, so what follows says nothing")
        if not found:
            bad.append(f"the fault {fault}")
    for name, does in TRIES.items():
        if only and only not in name:
            continue
        began = time.monotonic()
        try:
            words = once(does)
            said(f"{name}: holds, in {time.monotonic() - began:.0f} s. {words}")
        except FALLS as why:
            bad.append(name)
            said(f"{name}: DOES NOT HOLD. {why}")
    return bad


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("--pretend", action="store_true")
    asked.add_argument("--only", default="")
    asked = asked.parse_args()
    if not asked.pretend and (os.environ.get("NEUE_THROWAWAY") != "1" or not WINDOWS):
        sys.exit("NEUE_THROWAWAY=1 says this machine may be changed, and it has to be Windows")
    if asked.pretend and WINDOWS:
        sys.exit("--pretend lets a lock go as Linux and a Mac do")
    program = built()
    for name in ("SIGTERM", "SIGBREAK"):
        if hasattr(signal, name):
            signal.signal(getattr(signal, name), lambda *_: sys.exit(143))
    home, way, bad = Path(tempfile.mkdtemp(prefix="neue-two-")).resolve(), None, ["the run, which did not come to its end"]
    try:
        way = (Pretend if asked.pretend else Shares)(home)
        bad = tried(program, home, way, asked.only)
    except FALLS as why:
        said(f"It could not go on: {why}")
    finally:
        for name in ("SIGINT", "SIGTERM", "SIGBREAK"):
            if hasattr(signal, name):
                signal.signal(getattr(signal, name), signal.SIG_IGN)
        steps = {f"the {n}th program": one.stops for n, one in enumerate(Program.all, 1)} | (way.takes_down() if way else {})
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
