#!/usr/bin/env python3
"""A whole duel by mouse in the real window on Linux, on two slow cores: the duel `rust/crates/neue-android/duel.py` plays by finger.
The opening roll, a monster summoned by a drag, a card Set, an effect activated and answered in the Shortcut window, a pile opened,
life points, a move taken back, an attack, the table's menu, another page and back, the program closed and opened, and the replay.

    tools/rewrite/window-duel.py --out <folder> [--fast]

The window, its screen and what is read of it are `window-walk.py`'s, with python3-xlib and python3-numpy beside what that needs, and
a machine of four cores. The program keeps to two of them, and on each something else is always at work, so it has half of each;
`--fast` leaves it alone. It writes what each press took to be seen and to come to rest, and a picture of every step. The moves
are held, and the times are said. A screen reader is on, by which the walk finds its way, and which costs the program some of its time.
"""

import argparse
import importlib.util
import json
import os
import pathlib
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
of_the_window = importlib.util.spec_from_file_location("window_walk", HERE / "window-walk.py")
window = importlib.util.module_from_spec(of_the_window)
of_the_window.loader.exec_module(window)

MONSTERS = range(900000001, 900000014)
# Those with ATK: the first has 0, and an attack by it comes to nothing that could be applied.
ATTACKERS = MONSTERS[1:]
PHASES = ["Draw", "Standby", "Main 1", "Battle", "Main 2", "End"]
SLOW = {0, 1}


def effect(card):
    """An effect written for a made-up monster, as `duel.py`'s."""
    found = {"from": [{"area": "DECK"}], "where": {"t": "kind", "type": "MONSTER"}}
    search = {"id": "e1", "label": "Search", "kind": "IGNITION", "from": ["MONSTER_ZONE"], "does": [{"op": {"t": "add", "pick": found}}]}
    return json.dumps({"card": card, "vocab": 1, "name": "Made up", "effects": [search]})


class Screen:
    """The screen looked at as fast as it can be, for when it changes."""

    def __init__(self):
        import numpy
        from Xlib import X, display

        self.np, self.x = numpy, X
        self.root = display.Display(os.environ["DISPLAY"]).screen().root

    def seen(self):
        w, h = window.ROOM
        raw = self.root.get_image(0, 0, w, h, self.x.ZPixmap, 0xFFFFFFFF).data
        return self.np.frombuffer(raw, self.np.uint8).reshape(h, w, 4)[::3, ::3, :3].astype(self.np.int16)

    def answers(self, before, does, longest=6.0, still=0.45):
        """How long after `does` the screen was another, and until it stood still, in milliseconds."""
        does()
        began, first, last, was = time.monotonic(), None, None, before
        while time.monotonic() - began < longest:
            now = self.seen()
            at = time.monotonic() - began
            if (abs(now - was).max(axis=2) > 24).mean() > 0.00015:
                first, last = first or at, at
            was = now
            if at - (last or 0) > still and (last or at > 1.5):
                break
        return tuple(None if at is None else round(at * 1000) for at in (first, last))


class Duel(window.Walk):
    def __init__(self, out, slow):
        super().__init__(out)
        self.slow, self.screen, self.presses, self.burns, self.monster = slow, Screen(), [], [], 0

    def start(self, *words, **more):
        super().start(*words, **more)
        if not self.slow:
            return
        for thread in os.listdir(f"/proc/{self.app.pid}/task"):
            os.sched_setaffinity(int(thread), SLOW)
        if not self.burns:
            for core in SLOW:
                self.burns.append(subprocess.Popen([sys.executable, "-c", "while True: pass"], preexec_fn=lambda c=core: os.sched_setaffinity(0, {c})))

    def ends(self):
        for burn in self.burns:
            burn.kill()

    # What is read.

    def kept(self):
        whole = json.loads((self.data / "duel/current.json").read_text())
        cursor = whole.get("cursor")
        return whole["header"], [entry["action"] for entry in whole["entries"][:cursor]]

    def until(self, what, right):
        def asks():
            try:
                return right(self.kept()[1])
            except (json.JSONDecodeError, FileNotFoundError):
                return False

        try:
            window.wait(what, asks, 10)
        except AssertionError:
            last = [{k: v for k, v in a.items() if k != "toss"} for a in self.kept()[1][-3:]]
            raise AssertionError(f"never came: {what}; the duel ends with {json.dumps(last)}") from None

    # What a hand does.

    def times(self, name, does):
        before = self.screen.seen()
        self.presses.append((name, *self.screen.answers(before, does)))

    def click(self, at, name, button=1):
        self.move(*at)
        time.sleep(0.5)
        self.times(name, lambda: window.run("xdotool", "click", button))

    def on(self, name, role=None, called=None):
        self.click(self.shown(name, role).middle(), called or name)

    def carries(self, start, end, name, picture):
        """Carried there slowly, held for a moment and let go."""
        self.move(*start)
        time.sleep(0.4)
        window.run("xdotool", "mousedown", 1)
        for i in range(1, 25):
            self.move(start[0] + (end[0] - start[0]) * i // 24, start[1] + (end[1] - start[1]) * i // 24)
            time.sleep(0.016)
        time.sleep(0.4)
        self.picture(picture)
        self.times(name, lambda: window.run("xdotool", "mouseup", 1))


# ---- the duel, a step at a time ---------------------------------------------------------------------------------------------


def opens(w):
    """The made-up library opened, an effect written for each of its monsters, and the Duel page."""
    window.run(window.SEEDER, w.data)
    (w.data / "effects").mkdir(exist_ok=True)
    for card in MONSTERS:
        (w.data / f"effects/{card}.json").write_text(effect(card))
    w.start()
    w.shown("Builder", "frame")
    time.sleep(2)
    w.press(w.shown("Builder: Open the index", "push button"))
    w.words("index")
    w.on("(07 )?Duel.*", "(push button|page tab|link|list item|toggle button|radio button)", "Duel in the index")
    w.shown("Duel", "frame")


def deals(w):
    """New duel, both decks the open one, the dice, and the first seat first. Again where the hand lacks what the walk plays."""
    for _ in range(6):
        deals_once(w)
        if held(w, "monster") and held(w, "spell"):
            return
    raise AssertionError("no hand of five had both a monster to attack with and a card to Set")


def deals_once(w):
    w.on("New", "push button")
    # Whose dice are thrown: a first duel is offered as a test hand.
    w.on("Both sides", "(push|toggle|radio) button")
    for whose in ["Your deck", "Across the table"]:
        w.press(w.shown(f"{whose},.*", "push button"))
        w.press(w.shown("deck.*", "menu item"))
    w.on("Shuffle and draw", "push button")
    for _ in range(8):
        for _ in range(2):
            w.key("shift+r")
            time.sleep(3.5)
            w.key("Tab")
        if won := w.find("Player (1|2) wins the roll.*", "label"):
            break
    w.on("Go first" if won[0].name.startswith("Player 1") else "Go second", "push button", "Go first")
    w.until("the first turn", lambda a: a[-1]["t"] in ("draw", "go-first"))


def zone(w, column, row):
    """The middle of the near side's column, 1 to 5, in a row: 0 the Spell & Trap Zones, 1 the Monster Zones."""
    left, right = w.shown("Extra Deck, .*", "list item"), w.shown("Deck, .*", "list item")
    grave = w.shown("GY, .*", "list item")
    (x, y), (u, _), (_, up) = left.middle(), right.middle(), grave.middle()
    return x + (u - x) * column // 6, up if row else y


def held(w, kind):
    """The first card in the near hand of a kind, and where a mouse meets it: the cards are read left to right."""
    names = {c["id"]: c["name"] for c in json.loads((window.REPO / "fixtures/ui/builder/pool.json").read_text())["data"]}
    monsters, attackers = ({names[code] for code in codes} for codes in (MONSTERS, ATTACKERS))
    for thing in w.find(r".*, in hand, \d+ of \d+", "list item"):
        name = thing.name.split(", in hand")[0]
        if name in attackers if kind == "monster" else name not in monsters:
            x, y, width, height = thing.box
            return name, (x + width // 5, y + height // 2)
    return None


def in_hand(w, kind):
    if found := held(w, kind):
        return found
    raise AssertionError(f"no {kind} in the hand")


def to_phase(w, name):
    if w.kept()[1][-1].get("phase") != name.upper().replace(" ", ""):
        w.on(name, "push button", f"{name}, the phase")


def summons(w):
    """A monster carried from the hand onto the third Monster Zone."""
    to_phase(w, "Main 1")
    w.monster, at = in_hand(w, "monster")
    w.carries(at, zone(w, 3, 1), "a card dropped", "carried")
    w.until("the summon", lambda a: a[-1]["t"] == "move" and a[-1]["to"].get("index") == 2)


def sets(w):
    """A card Set by the verb beside it."""
    _, at = in_hand(w, "spell")
    w.click(at, "a card in the hand")
    w.picture("verbs")
    w.on("Set.*", "(push button|menu item)", "Set")
    w.until("the Set", lambda a: any(m["t"] == "move" and "DOWN" in (m.get("pos") or "") for m in a[-2:]))


def activates(w):
    """The monster's effect by its verb, and its question answered in the Shortcut window."""
    w.click(zone(w, 3, 1), "the monster")
    w.on("Shortcut.*", "(push button|menu item)", "Shortcut")
    w.until("the link", lambda a: a[-1]["t"] == "chain")
    # A click on the chain resolves it by hand, its effect left to the players: as written, a mouse is asked after Shift Q.
    w.times("Shift Q", lambda: window.run("xdotool", "key", "shift+q"))
    w.on("By Shortcut.*", "(push button|menu item)", "By Shortcut")
    w.picture("shortcut-window")
    w.words("shortcut-window")
    w.click(w.shown("Made-up .* dk", "push button").middle(), "a card in the window")
    if adds := w.find("Add .*", "push button"):
        w.click(adds[0].middle(), "Add")
    w.until("the card found", lambda a: a[-1]["t"] == "resolve" and any(x["t"] == "move" and x["to"].get("kind") == "HAND" for x in a[-5:]))


def opens_a_pile(w):
    """The Deck opened over the field, and shut."""
    w.on("Deck, .*", "list item", "the Deck")
    w.picture("pile")
    w.times("a pile shut", lambda: window.run("xdotool", "key", "Escape"))


def loses_life(w):
    """Life points lost, taken back and lost again."""
    w.on("\\d+ Player 1", "push button", "the life points")
    w.on("[-\u2212]1000", "push button", "-1000")
    lost = lambda a: a[-1]["t"] == "lp" and a[-1].get("delta") == -1000  # noqa: E731
    w.until("the loss", lost)
    w.key("Escape")
    w.on("Undo", "push button")
    w.until("the loss taken back", lambda a: not lost(a))
    w.on("Redo", "push button")
    w.until("the loss made again", lost)


def attacks(w):
    """Two turns on, the monster carried onto the other player's life points, and the battle applied."""
    w.on("End turn", "push button")
    w.on("End turn", "push button")
    w.until("the third turn", lambda a: sum(x["t"] == "end" for x in a) >= 2)
    to_phase(w, "Battle")
    w.carries(zone(w, 3, 1), w.shown("Player 2 \\d+", "push button").middle(), "an attack dropped", "attack")
    w.until("the attack", lambda a: any(x["t"] == "attack" for x in a[-3:]))
    if applies := w.find("Apply .*", "push button"):
        w.click(applies[0].middle(), "Apply")
    w.until("the damage", lambda a: any(x["t"] == "lp" and x["seat"] == 1 for x in a[-3:]))


def opens_the_menu(w):
    """The table's menu."""
    w.on("Table", "push button")
    w.picture("menu")
    assert len(w.find(".*", "menu item")) >= 4, "the menu holds nothing"
    w.key("Escape")


def comes_back(w):
    """Another page and back, then the program closed and opened: the duel as it was."""
    before = w.kept()[1]
    w.times("another page", lambda: window.run("xdotool", "key", "ctrl+1"))
    w.shown("Builder", "frame")
    w.times("the duel again", lambda: window.run("xdotool", "key", "ctrl+7"))
    w.shown("Duel", "frame")
    w.close()
    w.start()
    w.key("ctrl+7")
    w.shown("Duel", "frame")
    assert w.kept()[1] == before, "the duel is not as it was left"
    w.shown(f"{w.monster}.*", "list item")


def replays(w):
    """The duel kept, opened from the library and stepped."""
    w.on("Replays", "push button")
    w.on("Keep the duel", "push button")
    w.words("library")
    w.on("Watch.*", "push button", "a replay opened")
    w.words("replay")
    for _ in range(3):
        w.times("a step of the replay", lambda: window.run("xdotool", "key", "Right"))


STEPS = [opens, deals, summons, sets, activates, opens_a_pile, loses_life, attacks, opens_the_menu, comes_back, replays]


def plays(out, slow):
    window.reader_on()
    w, failed = Duel(out, slow), []
    try:
        for n, step in enumerate(STEPS, 1):
            name = step.__name__.replace("_", "-")
            try:
                step(w)
                print(f"ok    {n:2} {name}: {step.__doc__.splitlines()[0]}", flush=True)
            except Exception as why:  # noqa: BLE001 the duel goes on, and says all it met
                failed.append(name)
                print(f"FAIL  {n:2} {name}: {why}", flush=True)
                w.words(f"{name}-shown")
                w.key("Escape", "Escape")
                if step in (opens, deals) or w.app is None or w.app.poll() is not None:
                    break
            w.picture(f"{n:02}-{name}")
        if w.app and w.app.poll() is None:
            w.app.terminate()
            w.app.wait(20)
    finally:
        w.ends()
    rows = [press for press in w.presses if press[1] is not None]
    with open(out / "presses.csv", "w", encoding="utf-8") as to:
        to.write("press,seen_ms,still_ms\n")
        to.writelines(",".join(map(str, press)) + "\n" for press in w.presses)
    firsts, lasts = sorted(p[1] for p in rows), sorted(p[2] for p in rows)
    said = [f"## A duel by mouse, on {'half of two cores' if slow else 'this machine'}", ""]
    said += [f"{len(rows)} presses: seen after {firsts[len(firsts) // 2]} ms in the middle and {firsts[-1]} at most; at rest after "
             f"{lasts[len(lasts) // 2]} and {lasts[-1]}." if rows else "Nothing pressed was seen.", ""]
    said += ["| Press | Seen, ms | At rest, ms |", "| --- | --- | --- |"] + [f"| {a} | {b} | {c} |" for a, b, c in w.presses]
    said += ["", f"{len(failed)} failed: {', '.join(failed)}." if failed else "All of it held."]
    (out / "summary.txt").write_text("\n".join(said) + "\n")
    print("\n".join(said))
    if where := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(where, "a", encoding="utf-8") as to:
            to.write("\n".join(said) + "\n")
    return 1 if failed else 0


def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--out", required=True, type=lambda p: pathlib.Path(p).resolve())
    ask.add_argument("--fast", action="store_true", help="the program is left all of the machine")
    ask.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)
    said = ask.parse_args()
    if said.inside:
        return plays(said.out, not said.fast)
    words = [sys.executable, __file__, "--out", said.out, "--inside"] + (["--fast"] if said.fast else [])
    return window.held(said.out, words)


if __name__ == "__main__":
    sys.exit(main())
