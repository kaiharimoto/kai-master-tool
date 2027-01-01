#!/usr/bin/env python3
"""What a person does in ten minutes, in the real window over a year's data, and how long each press takes to be answered.

The folder has fourteen thousand made-up cards, three hundred decks, a guide and a playbook. The window is held and pressed as
`window-walk.py` holds it, and the program writes down each press, key and turn of the wheel once the frame that answers it is on
the screen (`neue-app/src/times.rs`): on the processor, as every desk draws.

    cargo build --release -p neue-host --example seeded && cargo build --release -p neue-app --bin neue-preview    (in rust/, apart)
    PROFILE=release tools/rewrite/ten-minutes.py --out <folder> [--screen 3840x2160] [--rounds 3]

A line a page: how many presses, the middle one, the one nineteen of twenty are under and the worst, in milliseconds; then the
twenty worst, each with where its time went (done: the press itself with the page laid out where it was owed; laid out; painted and
handed to the screen). times.tsv beside them holds every one.
"""

import argparse
import importlib.util
import os
import pathlib
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
of = importlib.util.spec_from_file_location("window_walk", HERE / "window-walk.py")
walk = importlib.util.module_from_spec(of)
of.loader.exec_module(walk)
run = walk.run


class Person(walk.Walk):
    """Hands that do not wait for the window to be read: a page of data takes a screen reader's way longer than its own."""

    def begins(self, times):
        run(walk.SEEDER, self.data, "lived-in")
        more = {"NEUE_PREVIEW_TIMES": str(times)}
        if walk.ROOM[0] > 2000:
            more["WINIT_X11_SCALE_FACTOR"] = "2"
        began = time.monotonic()
        self.start(more=more)
        window = self.window()
        run("xdotool", "windowsize", "--sync", window, walk.ROOM[0], walk.ROOM[1] - 30)
        run("xdotool", "windowmove", window, 0, 20)
        time.sleep(3)
        return time.monotonic() - began

    def at(self, name, role=None):
        return self.shown(name, role, 20).middle()

    def click(self, at, button=1):
        self.move(*at)
        time.sleep(0.1)
        run("xdotool", "click", button)
        time.sleep(0.45)

    def turn(self, at, notches, down=True):
        self.move(*at)
        for _ in range(notches):
            run("xdotool", "click", 5 if down else 4)
            time.sleep(0.06)
        time.sleep(0.2)


def builds(w):
    """A deck looked at and changed: searched for, scrolled, added to, taken from, moved about, undone and saved."""
    pool, deck = w.at("Card pool", "list box"), w.at("Main deck, .*", "list box")
    w.turn(pool, 15)
    w.turn(pool, 15, down=False)
    for words in ["lantern", "made up 77", "kettle 1", "does nothing"]:
        w.key("ctrl+f", "ctrl+a")
        run("xdotool", "type", "--delay", "110", words)
        time.sleep(0.6)
        w.key("Down", "Down", "Return")
    w.key("ctrl+a", "BackSpace", "Escape")
    w.click(deck)
    w.key("Right", "Right", "Left", "Delete", "ctrl+z")
    w.drag(deck, (deck[0] + 200, deck[1]))
    for key in ["ctrl+z", "k", "shift+k", "shift+k", "shift+k", "k", "f", "f", "i", "Escape", "ctrl+j", "ctrl+j", "ctrl+s"]:
        w.key(key)
        time.sleep(0.35)
    w.key("space")
    time.sleep(0.5)
    w.key("Escape")


def looks_in_the_library(w):
    """Another deck found among three hundred, opened, and the first one opened again."""
    w.key("ctrl+2")
    time.sleep(1.2)
    middle = (walk.ROOM[0] // 2, walk.ROOM[1] // 2)
    w.turn(middle, 20)
    w.turn(middle, 20, down=False)
    w.click(w.at("(Find|Search).*", "entry"))
    run("xdotool", "type", "--delay", "110", "deck 21")
    time.sleep(0.8)
    w.picture("library")
    w.key("ctrl+a", "BackSpace", "Escape")
    w.key("ctrl+1")
    time.sleep(0.8)


def reads_the_guide(w):
    """The deck's guide read from end to end, and searched."""
    w.click(w.at("Guide", "push button"))
    time.sleep(1.5)
    w.picture("guide")
    middle = (walk.ROOM[0] // 2, walk.ROOM[1] // 2)
    w.turn(middle, 40)
    w.key("Next", "Next", "Prior", "End", "Home")
    w.turn(middle, 10)
    w.key("Escape")
    time.sleep(0.6)
    w.key("Escape")


def duels(w):
    """A duel begun, played by keys and by lines for a few turns, and given up."""
    w.key("ctrl+7")
    time.sleep(1)
    w.key("ctrl+shift+n")
    time.sleep(0.6)
    # Both sides, whose dice are thrown: a first duel is offered as a test hand.
    w.click(w.at("Both sides", "(push|toggle|radio) button"))
    w.click(w.at("Shuffle and draw", "push button"))
    time.sleep(1)
    for _ in range(6):
        for _ in range(2):
            w.key("shift+r")
            time.sleep(2.3)
            w.key("Tab")
        if won := w.find("Player (1|2) wins the roll.*", "label"):
            break
    w.click(w.at("Go first" if won[0].name.startswith("Player 1") else "Go second", "push button"))
    for turn in range(3):
        w.key("d", "n", "n", "n")
        for line in ["s h1 m3", "e h1 s2"]:
            w.key("slash")
            run("xdotool", "type", "--delay", "110", line)
            w.key("Return", "Escape")
        w.key("Up", "Right", "Right", "Down", "ctrl+z", "ctrl+y")
        w.key("shift+n", "Tab")
        time.sleep(0.4)
    w.picture("duel")
    w.key("slash")
    run("xdotool", "type", "/concede")
    w.key("Return")
    time.sleep(1)


def turns_the_pages(w):
    """Every page looked at once, and Settings searched."""
    for key in ["3", "4", "5", "6", "8", "9", "2", "1"]:
        w.key(f"ctrl+{key}")
        time.sleep(1)
    w.key("ctrl+shift+m")
    time.sleep(1)
    w.key("ctrl+comma")
    time.sleep(1)
    w.key("ctrl+f")
    run("xdotool", "type", "--delay", "110", "back up")
    w.key("Escape", "ctrl+1", "ctrl+k")
    run("xdotool", "type", "--delay", "110", "duel")
    w.key("Escape", "f1")
    time.sleep(0.8)
    w.key("Escape", "ctrl+shift+i")
    time.sleep(0.6)
    w.key("ctrl+shift+i", "F11")
    time.sleep(1)
    w.key("F11")
    time.sleep(1)


PART = [builds, looks_in_the_library, reads_the_guide, duels, turns_the_pages]


def tells(times, out):
    lines = [line.split("\t") for line in times.read_text().splitlines()]
    rows = [(was, now, what, *map(float, of)) for was, now, what, *of in lines]
    said = [f"{'page':12} {'presses':>7} {'p50':>7} {'p95':>7} {'worst':>7}"]
    by = {}
    for row in rows:
        by.setdefault(row[0], []).append(row[-1])
    for page, took in [*sorted(by.items()), ("all", [row[-1] for row in rows])]:
        took = sorted(took)
        at = lambda of: took[min(len(took) - 1, int(len(took) * of))]  # noqa: E731
        said.append(f"{page:12} {len(took):7} {at(0.5):7.1f} {at(0.95):7.1f} {took[-1]:7.1f}")
    said += ["", f"{'worst':>7} {'done':>7} {'laid':>7} {'painted':>7}  what"]
    for was, now, what, done, laid, painted, whole in sorted(rows, key=lambda row: -row[-1])[:20]:
        said.append(f"{whole:7.1f} {done:7.1f} {laid:7.1f} {painted:7.1f}  {what} on {was}" + (f", to {now}" if now != was else ""))
    (out / "said.txt").write_text("\n".join(said) + "\n")
    print("\n".join(said))


def inside(out, rounds):
    walk.reader_on()
    w, times = Person(out), out / "times.tsv"
    print(f"opened, read and made as large as the screen in {w.begins(times):.1f} s", flush=True)
    bad = 0
    for n in range(rounds):
        for part in PART:
            try:
                part(w)
            except Exception as why:  # noqa: BLE001 the rest is still worth its times
                bad += 1
                print(f"FAIL  {part.__name__} (round {n + 1}): {why}", flush=True)
                w.picture(f"bad-{n + 1}-{part.__name__}")
                w.words(f"bad-{n + 1}-{part.__name__}")
                w.key("Escape", "Escape", "ctrl+1")
    w.app.terminate()
    w.app.wait(20)
    tells(times, out)
    return 1 if bad else 0


def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--out", required=True, type=lambda p: pathlib.Path(p).resolve())
    ask.add_argument("--screen", default="1920x1080")
    ask.add_argument("--rounds", type=int, default=1)
    ask.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)
    said = ask.parse_args()
    walk.ROOM = tuple(int(n) for n in said.screen.split("x"))
    if said.inside:
        return inside(said.out, said.rounds)
    more = ["--screen", said.screen, "--rounds", str(said.rounds)]
    return walk.held(said.out, [sys.executable, __file__, "--out", said.out, *more, "--inside"])


if __name__ == "__main__":
    sys.exit(main())
