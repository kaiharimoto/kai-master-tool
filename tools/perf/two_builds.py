#!/usr/bin/env python3
"""Two builds of the Rust app beside each other, on one computer: what a start costs, a page turned, a search typed, the pointer and the
wheel over a deck, and what is held in memory, before it is used and after. The same hand does the same to each, in turn and several times
over, each time on a fresh copy of one folder.

    tools/perf/two_builds.py <a> <b> <night> <out> [rounds=5] [WxH=1920x1080]

<a> and <b> are two `neue-preview`, <night> is `cargo build --release -p neue-host --example night` of the older one: it fills the folder
with a made-up library of 14,000 cards. Linux alone, as root, with Xvfb, openbox and xdotool; the app has no network but this computer.

What is read is the system's own count, never the app's: how long a thread ran (`/proc`), and what memory it asked for and wrote.
`window` is what the window's thread ran for a thing done, in ms; `all` every thread, to 10 ms; `until` a time by the clock. The app has two cores, the hands the others. The middle of the rounds is told, and the least and the most.
"""
import json
import os
import pathlib
import re
import shutil
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "soak"))
import hands  # noqa: E402

SCENE = HERE.parents[1] / "fixtures" / "ui" / "builder"
PAGES = [("1", False, "Builder"), ("2", False, "Decks"), ("3", False, "Siding"), ("4", False, "Format"), ("5", False, "Prep"),
         ("6", False, "Present"), ("7", False, "Duel"), ("8", False, "World"), ("9", False, "Shootout"), ("m", True, "Mapper")]
# The window's thread lies still once it has not run for this long, in seconds.
STILL = 0.12


class App:
    def __init__(self, app, folder):
        self.home = pathlib.Path(tempfile.mkdtemp(prefix="two-builds-"))
        shutil.copytree(folder, self.home / "data")
        env = {**os.environ, "NEUE_RS_DATA_DIR": str(self.home / "data")}
        self.began = time.perf_counter()
        self.app = subprocess.Popen(["taskset", "-c", "0,1", app], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
        self.pid = self.app.pid
        self.hands = hands.hands()(self.pid)

    def ran(self):
        """How long the window's thread has run, in ms."""
        return int(pathlib.Path(f"/proc/{self.pid}/schedstat").read_text().split()[0]) / 1e6

    def all_ran(self):
        words = pathlib.Path(f"/proc/{self.pid}/stat").read_text().rsplit(")", 1)[1].split()
        return (int(words[11]) + int(words[12])) * 1000 / os.sysconf("SC_CLK_TCK")

    def held(self):
        """What it asked for and wrote, in MB. The program's own file is left out: how much of that is in memory is the system's doing."""
        told = pathlib.Path(f"/proc/{self.pid}/smaps_rollup").read_text()
        return int(re.search(r"^Anonymous: +(\d+) kB", told, re.M).group(1)) / 1024

    def stills(self, most=20.0, still=STILL):
        """Waits until the window's thread lies still: when it last ran, in seconds from now."""
        began, last, was = time.perf_counter(), 0.0, self.ran()
        while (now := time.perf_counter() - began) - last < still and now < most:
            time.sleep(0.002)
            if (ran := self.ran()) != was:
                last, was = time.perf_counter() - began, ran
        return last

    def costs(self, does, after=0.4):
        self.stills()
        window, every = self.ran(), self.all_ran()
        does()
        self.stills()
        time.sleep(after)
        self.stills()
        return {"window": self.ran() - window, "all": self.all_ran() - every}

    def ends(self):
        self.hands.close()
        try:
            self.app.wait(30)
        except subprocess.TimeoutExpired:
            self.app.kill()
        log = "".join(file.read_text(errors="replace") for file in sorted((self.home / "data" / "logs").glob("*.log")))
        shutil.rmtree(self.home, ignore_errors=True)
        return log


def once(app, folder):
    """Everything done to one app, by what it is."""
    # In the corner before it opens: over the deck its cards lean, and only the first app of all would find it there.
    subprocess.run(["xdotool", "mousemove", "3", "3"], check=True)
    did, one = {}, App(app, folder)
    while not one.hands.find():
        if one.app.poll() is not None:
            sys.exit(f"{app} ended before it had a window")
        time.sleep(0.01)
    did["start: a window"] = {"until": (time.perf_counter() - one.began) * 1000}
    one.stills(60, 1.0)
    did["start: until it lay still"] = {"window": one.ran(), "all": one.all_ran()}
    time.sleep(8)
    did["start: all of it, after 8 s"] = {"window": one.ran(), "all": one.all_ran()}
    one.hands.front()
    time.sleep(2)
    did["memory: opened"] = {"MB": one.held()}
    key, (width, height) = one.hands.key, one.hands.screen()
    for time_of in ("first", "again"):
        for letter, shift, name in PAGES[1:] + PAGES[:1]:
            did[f"page, {time_of}: {name}"] = one.costs(lambda: key(letter, ctrl=True, shift=shift))
    key("slash")
    time.sleep(0.5)
    letters = [one.costs(lambda letter=letter: key(letter)) for letter in "lantern"]
    did["search: seven letters"] = {what: sum(letter[what] for letter in letters) for what in letters[0]}
    did["search: the worst of them"] = {what: max(letter[what] for letter in letters) for what in letters[0]}
    for name in ["back"] * 7 + ["escape"] * 2:
        key(name)

    def moves():
        for i in range(120):
            one.hands.move(width * (0.25 + 0.4 * (i % 40) / 40), height * (0.2 + 0.1 * (i // 40)))
            time.sleep(0.008)

    def turns():
        for i in range(30):
            one.hands.wheel(down=i % 10 < 5)
            time.sleep(0.03)

    time.sleep(1)
    did["the pointer over the deck"] = one.costs(moves)
    one.hands.move(width * 0.4, height * 0.3)
    did["the wheel over the deck"] = one.costs(turns)
    one.hands.move(width * 0.08, height * 0.6)
    did["the wheel over the pool"] = one.costs(turns)
    # Out of the way, and until nobody was there for a while.
    one.hands.move(3, 3)
    time.sleep(75)
    did["memory: used, and at rest"] = {"MB": one.held()}
    ran, every = one.ran(), one.all_ran()
    time.sleep(30)
    did["30 s at rest"] = {"window": one.ran() - ran, "all": one.all_ran() - every}
    first = re.search(r"first frame drawn, (\d+) ms", one.ends())
    if first:
        did["start: first frame, by its log"] = {"until": int(first.group(1))}
    return did


def quiet(data):
    """Ai off, whose face moves in the bar for a minute after every touch, and no pictures fetched: the window's thread lies still then."""
    with sqlite3.connect(next(data.glob("*.db"))) as store:
        (said,) = store.execute("select prefValue from preferenceEntity where prefKey = 'neue.ui'").fetchone()
        settings = json.loads(said)
        settings.setdefault("ai", {})["enabled"] = False
        settings["hdArt"] = False
        store.execute("update preferenceEntity set prefValue = ? where prefKey = 'neue.ui'", (json.dumps(settings),))
    store.close()


def table(took, names):
    print(f"\n{'':34}{'':8}{names[0]:>26}{names[1]:>26}  change")
    for thing in took[0][0]:
        for what in took[0][0][thing]:
            both = [[one[thing][what] for one in rounds if thing in one] for rounds in took]
            middle = [statistics.median(of) for of in both]
            told = [f"{m:9.1f} ({min(of):.1f}–{max(of):.1f})" for m, of in zip(middle, both)]
            # Apart: the least of the one is more than the most of the other, so that chance alone hardly did it.
            apart = "" if min(both[1]) <= max(both[0]) and min(both[0]) <= max(both[1]) else "  apart"
            by = f"{(middle[1] / middle[0] - 1) * 100:+6.1f} %" if middle[0] else "      –"
            print(f"{thing:34}{what:8}{told[0]:>26}{told[1]:>26}  {by}{apart}")


def main(argv):
    if len(argv) not in (5, 6, 7):
        sys.exit(__doc__)
    if os.environ.get("NEUE_TWO_ALONE") != "1":
        os.environ["NEUE_TWO_ALONE"] = "1"
        os.execvp("unshare", ["unshare", "--net", sys.executable, *argv])
    apps, night, out = [str(pathlib.Path(p).resolve()) for p in argv[1:3]], str(pathlib.Path(argv[3]).resolve()), pathlib.Path(argv[4])
    rounds, size = int(argv[5]) if len(argv) > 5 else 5, argv[6] if len(argv) > 6 else "1920x1080"
    out.mkdir(parents=True, exist_ok=True)
    os.sched_setaffinity(0, {2, 3})
    os.environ["DISPLAY"] = display = f":{90 + os.getpid() % 100}"
    screen = subprocess.Popen(["Xvfb", display, "-screen", "0", f"{size}x24", "-nolisten", "tcp"], stderr=subprocess.DEVNULL)
    time.sleep(2)
    manager = subprocess.Popen(["openbox"], stderr=subprocess.DEVNULL)
    took = [[], []]
    try:
        with tempfile.TemporaryDirectory() as home:
            data = pathlib.Path(home) / "data"
            env = {**os.environ, "NEUE_RS_DATA_DIR": str(data), "TMPDIR": home}
            subprocess.run([night, str(SCENE), "http://127.0.0.1:29118/v1", "29119", "x" * 43], env=env, check=True)
            quiet(data)
            for turn in range(rounds):
                # Neither is always the one that comes after the other.
                for which in ((0, 1) if turn % 2 == 0 else (1, 0)):
                    took[which].append(once(apps[which], data))
                    print(f"round {turn + 1}, {pathlib.Path(apps[which]).name}", flush=True)
                    (out / "took.json").write_text(json.dumps(took, indent=1))
    finally:
        manager.terminate()
        screen.terminate()
    table(took, [pathlib.Path(app).name for app in apps])


if __name__ == "__main__":
    main(sys.argv)
