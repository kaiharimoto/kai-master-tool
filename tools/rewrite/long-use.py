#!/usr/bin/env python3
"""The same thing done two hundred times, and what it leaves behind.

A page, a dialog or a pane is opened and shut again and again in the real window (held as `window-walk.py` holds it, with
`ten-minutes.py`'s account), a new start of the program for each, and every ten rounds the memory the program asked for, its threads and its open files are read. What a cache holds comes in the first rounds and stays; what goes on growing
after a hundred is a leak, or a cache without a bound.

    cargo build --release -p neue-host --example seeded && cargo build --release -p neue-app --bin neue-preview    (in rust/, apart)
    PROFILE=release /usr/bin/python3 tools/rewrite/long-use.py --out <folder> [--rounds 200] [--only decks,zen]

`said.txt` has a line for each: the memory at the start, after ten rounds, half way and at the end, and what each round of the second
half added. `grown.tsv` has every reading.
"""

import argparse
import importlib.util
import os
import pathlib
import shutil
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
of = importlib.util.spec_from_file_location("ten_minutes", HERE / "ten-minutes.py")
ten = importlib.util.module_from_spec(of)
of.loader.exec_module(ten)
walk, run = ten.walk, ten.run

# How long a page is looked at before the next key, in seconds.
LOOK = 0.22


class Long(ten.Person):
    # None but where a place is looked up: with one, the whole page is told of at every frame, which is another thing to measure.
    listened = False

    def begins_again(self, room):
        self.start()
        window = self.window()
        run("xdotool", "windowsize", "--sync", window, room[0], room[1] - 30)
        run("xdotool", "windowmove", window, 0, 20)
        time.sleep(2.5)

    def seen(self, n):
        """What is open, as a picture, in the first round and the last: that it opened at all."""
        if n in (1, self.rounds):
            self.picture(f"{self.name}-{n}")

    def keys(self, *keys):
        for key in keys:
            run("xdotool", "key", key)
            time.sleep(LOOK)

    def holds_now(self):
        """What the program asked for and holds, in MB, its threads and its open files. Not the pages of its own file: they count as its
        alone or as shared by whether another of it happens to run."""
        pid = self.app.pid
        if self.app.poll() is not None:
            raise AssertionError(f"the program ended by itself: {self.app.returncode}")
        rolled = dict(
            line.split(":") for line in pathlib.Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines()[1:] if ":" in line
        )
        own = sum(int(rolled[k].split()[0]) for k in ["Anonymous", "Swap"]) / 1024
        threads = len(os.listdir(f"/proc/{pid}/task"))
        return own, threads, len(os.listdir(f"/proc/{pid}/fd"))


def there_and_back(*there, back=("ctrl+1",)):
    def does(w, n):
        w.keys(*there)
        w.seen(n)
        w.keys(*back)

    return does


def words(w, n):
    """A search never made before, and every card again."""
    w.keys("ctrl+f", "ctrl+a")
    run("xdotool", "type", "--delay", "60", f"{['lantern', 'kettle', 'made up', 'turn'][n % 4]} {n}")
    time.sleep(0.4)
    w.seen(n)
    w.keys("ctrl+a", "BackSpace", "Escape")


def the_pool(w, n):
    """The pool scrolled on through cards not seen before."""
    w.turn((int(walk.ROOM[0] * 0.12), int(walk.ROOM[1] * 0.6)), 12)
    w.seen(n)


def another_deck(w, n):
    """A deck of the library opened, a row further down each time."""
    w.keys("ctrl+2")
    w.move(walk.ROOM[0] // 2, walk.ROOM[1] // 2)
    for _ in range(n % 40):
        run("xdotool", "click", 5)
    time.sleep(0.25)
    # The row's own paper, beyond its name and before what comes out under the pointer.
    w.click((int(walk.ROOM[0] * 0.45), int(walk.ROOM[1] * 0.5) + (n % 5) * 60))
    time.sleep(0.3)
    w.seen(n)


def the_look(w, n):
    w.keys("ctrl+shift+i")
    w.seen(n)


def edits(w, n):
    """A card taken out and put back: the history grows, and is bounded."""
    w.keys("Right", "Delete")
    w.seen(n)
    w.keys("ctrl+z", "ctrl+y", "ctrl+z")


def sizes(w, n):
    wide, high = walk.ROOM
    window = w.window()
    run("xdotool", "windowsize", window, wide - 40 * (n % 11), high - 30 - 25 * (n % 13))
    time.sleep(0.3)
    w.seen(n)


def zen(w, n):
    w.keys("z")
    time.sleep(1.2)
    w.seen(n)
    w.keys("Escape")
    time.sleep(0.5)


def the_book(w, n):
    """The guide from end to end."""
    w.click(w.guide)
    time.sleep(0.8)
    w.turn((walk.ROOM[0] // 2, walk.ROOM[1] // 2), 30)
    w.seen(n)
    w.keys("End", "Home", "Escape", "Escape")


def finds(w, name, role="push button"):
    """Where a button is, read as a screen reader reads it, which then is put away again."""
    walk.reader_on()
    at = w.at(name, role)
    walk.reader_on(False)
    time.sleep(1)
    return at


def finds_the_guide(w):
    w.guide = finds(w, "Guide")


def finds_the_duel(w):
    w.keys("ctrl+7", "ctrl+shift+n")
    w.begun = finds(w, "Shuffle and draw")
    w.keys("Escape", "ctrl+1")


def a_duel(w, n):
    """Shuffled and dealt, the dice thrown twice, and given up."""
    w.keys("ctrl+7", "ctrl+shift+n")
    w.click(w.begun)
    w.keys("shift+r")
    time.sleep(2.2)
    w.keys("Tab", "shift+r")
    w.seen(n)
    w.keys("slash")
    run("xdotool", "type", "/concede")
    w.keys("Return", "Escape", "ctrl+1")


def finds_the_replays(w):
    w.keys("ctrl+7")
    w.list = finds(w, "Replays.*")
    w.click(w.list)
    walk.reader_on()
    w.at("Watch", "push button")
    w.watch = [one.middle() for one in w.find("Watch", "push button")]
    walk.reader_on(False)
    w.keys("Escape", "ctrl+1")


def a_replay(w, n):
    """One of the kept duels opened, stepped through a little and shut."""
    w.keys("ctrl+7")
    w.click(w.list)
    w.click(w.watch[n % min(9, len(w.watch))])
    w.keys("Right", "Right", "Right", "End", "Home")
    w.seen(n)
    w.keys("Escape", "ctrl+1")


def finds_the_talks(w):
    w.keys("ctrl+i")
    w.more = finds(w, "More.*")
    w.click(w.more)
    w.talks = finds(w, "Conversations", "toggle button")
    w.click(w.more)


def a_talk(w, n):
    """Another of the kept conversations opened in Ai's panel."""
    w.click(w.more)
    w.click(w.talks)
    x, y = w.talks
    w.click((x, y + 70 + 50 * (n % 12)))
    w.seen(n)


def finds_the_programs(w):
    w.keys("ctrl+8")
    w.programs = [finds(w, name) for name in ["Terminal", "Editor", "Files", "Thoughts"]]


def the_programs(w, n):
    """The World's own windows opened, moved and shut."""
    for at in w.programs:
        w.click(at)
        if n == 1:
            w.shuts = getattr(w, "shuts", []) + [finds(w, "Close")]
    w.seen(n)
    for at in w.shuts[::-1]:
        w.click(at)


def finds_the_slides(w):
    w.keys("ctrl+6")
    w.opened = finds(w, "Open", ".*")
    w.click(w.opened)
    w.shown_by, w.all_of_them = finds(w, "Present"), finds(w, "All presentations")
    w.click(w.all_of_them)


def the_slides(w, n):
    """A presentation opened, presented and shut."""
    w.click(w.opened)
    w.click(w.shown_by)
    w.seen(n)
    w.keys("Escape")
    w.click(w.all_of_them)


def finds_chessy(w):
    w.keys("ctrl+i")
    w.face = finds(w, "Chessy.*|Ai, .*")


def chessys_room(w, n):
    """A press held on her face in the chat box, a hand over her, and out again."""
    w.move(*w.face)
    run("xdotool", "mousedown", 1)
    time.sleep(0.9)
    run("xdotool", "mouseup", 1)
    time.sleep(0.6)
    for k in range(8):
        w.move(walk.ROOM[0] * 3 // 4 + (40 if k % 2 else -40), walk.ROOM[1] // 2)
        time.sleep(0.08)
    w.seen(n)
    w.keys("Escape")
    time.sleep(0.4)


EACH = {
    "decks": there_and_back("ctrl+2"),
    "siding": there_and_back("ctrl+3"),
    "format": there_and_back("ctrl+4"),
    "prep": there_and_back("ctrl+5"),
    "present": there_and_back("ctrl+6"),
    "duel": there_and_back("ctrl+7"),
    "world": there_and_back("ctrl+8"),
    "shootout": there_and_back("ctrl+9"),
    "mapper": there_and_back("ctrl+shift+m"),
    "settings": there_and_back("ctrl+comma"),
    "palette": there_and_back("ctrl+k", back=("Escape",)),
    "help": there_and_back("F1", back=("Escape",)),
    "legality": there_and_back("i", back=("Escape",)),
    "export": there_and_back("ctrl+e", back=("Escape",)),
    "advanced-search": there_and_back("ctrl+shift+f", back=("Escape",)),
    "a-card-large": there_and_back("Right", "space", back=("Escape",)),
    "filters": there_and_back("f", back=("f",)),
    "groups": there_and_back("k", "shift+k", back=("k",)),
    "panes": there_and_back("ctrl+j", "ctrl+b", back=("ctrl+j", "ctrl+b")),
    "assistant": there_and_back("ctrl+i", back=("Escape",)),
    "whole-screen": there_and_back("F11", back=("F11",)),
    "letter-size": there_and_back("ctrl+equal", back=("ctrl+minus",)),
    "looks": the_look,
    "sizes": sizes,
    "searches": words,
    "pool": the_pool,
    "another-deck": another_deck,
    "edits": edits,
    "zen": zen,
    "a-duel": a_duel,
    "book": the_book,
}
# What only a folder with it can show (`--data`, and named in `--only`).
WITH = {
    "a-replay": a_replay,
    "a-talk": a_talk,
    "programs": the_programs,
    "slides": the_slides,
    "chessy": chessys_room,
}
BEFORE = {"book": finds_the_guide, "a-duel": finds_the_duel}
BEFORE |= {"a-replay": finds_the_replays, "a-talk": finds_the_talks, "programs": finds_the_programs}
BEFORE |= {"slides": finds_the_slides, "chessy": finds_chessy}


def told(out, name, seen):
    with open(out / "grown.tsv", "a") as grown:
        grown.writelines(f"{name}\t{n}\t{own:.1f}\t{threads}\t{files}\n" for n, (own, threads, files) in seen)
    of = dict(seen)
    last = max(of)
    half = min(of, key=lambda n: abs(n - last / 2))
    each = (of[last][0] - of[half][0]) * 1024 / max(1, last - half)
    line = f"{name:16} {of[0][0]:7.0f} {of[min(10, last)][0]:7.0f} {of[half][0]:7.0f} {of[last][0]:7.0f} {each:9.0f}"
    line += f"   {of[0][1]:3} {of[last][1]:3}   {of[0][2]:3} {of[last][2]:3}"
    with open(out / "said.txt", "a") as said:
        said.write(line + "\n")
    print(line, flush=True)


def inside(out, rounds, only, kept):
    w, bad = Long(out), 0
    if not kept:
        kept = out / "kept"
        run(walk.SEEDER, kept, "lived-in")
    print(f"{'':16} {'start':>7} {'ten':>7} {'half':>7} {'end':>7} {'KB/round':>9}   threads   files")
    for name, does in (EACH | WITH).items():
        if name not in (only or EACH):
            continue
        shutil.rmtree(w.data, ignore_errors=True)
        shutil.copytree(kept, w.data)
        w.name, w.rounds = name, rounds
        try:
            w.begins_again(walk.ROOM)
            if name in BEFORE:
                BEFORE[name](w)
            seen = [(0, w.holds_now())]
            for n in range(1, rounds + 1):
                does(w, n)
                if n % 10 == 0:
                    time.sleep(0.6)
                    seen.append((n, w.holds_now()))
            told(out, name, seen)
        except Exception as why:  # noqa: BLE001 the rest is still worth its numbers
            bad += 1
            print(f"FAIL  {name}: {why}", flush=True)
            w.picture(f"bad-{name}")
        w.app.terminate()
        w.app.wait(20)
    return 1 if bad else 0


def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--out", required=True, type=lambda p: pathlib.Path(p).resolve())
    ask.add_argument("--rounds", type=int, default=200)
    ask.add_argument("--only", default="")
    ask.add_argument("--data", default="", help="a made-up data folder to begin each from, in place of the seeder's")
    ask.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)
    said = ask.parse_args()
    if said.inside:
        return inside(said.out, said.rounds, [name for name in said.only.split(",") if name], said.data)
    more = ["--rounds", str(said.rounds), "--only", said.only, "--data", said.data and pathlib.Path(said.data).resolve()]
    return walk.held(said.out, [sys.executable, __file__, "--out", said.out, *more, "--inside"])


if __name__ == "__main__":
    sys.exit(main())
