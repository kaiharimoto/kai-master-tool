#!/usr/bin/env python3
"""A whole duel by finger: dealt, a monster summoned by a drag, a card Set, an effect activated and answered in the Shortcut window,
an attack, life points, a pile opened, a move taken back, the table's menu, the app put away and ended and brought back, the replay.

    duel.py --apk <apk> <out-folder> --form upright|lying|tablet     on an emulator `adb` reaches, and on nothing else
    duel.py --here <out-folder> --form upright|lying|tablet          on the stand-in (examples/stand_in.rs), nothing measured

Every card is made up: the scene the app carries, and an effect written here for each of its monsters. Where a thing stands is read
from what the app says of its page (src/named.rs), and what came of each press from the duel the app keeps in its own files.

Writes into <out-folder>: summary.md, presses.csv (each press: how long until the screen answered, and the frames after it), a
picture of every step and the app's log. It holds the moves; the times are said, and held to nothing: an emulator's screen is drawn
by a processor.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import time

import day

HERE = day.HERE
# The monsters of the scene's deck, by passcode.
MONSTERS = range(900000001, 900000014)
# Those with ATK: the first has 0, and an attack by it comes to nothing that could be applied.
ATTACKERS = MONSTERS[1:]
SIZES = {"upright": ((1080, 2201), "2.625"), "lying": ((1080, 2201), "2.625"), "tablet": ((2560, 1600), "2.0")}
FORMS = {"upright": "phone upright", "lying": "phone lying down", "tablet": "tablet"}
PHASES = ("DRAW", "STANDBY", "MAIN1", "BATTLE", "MAIN2", "END")
KEPT = "duel/current.json"


def effect(card):
    """An effect written for a made-up monster: on the field, a monster from the Deck to the hand."""
    found = {"from": [{"area": "DECK"}], "where": {"t": "kind", "type": "MONSTER"}}
    search = {"id": "e1", "label": "Search", "kind": "IGNITION", "from": ["MONSTER_ZONE"], "does": [{"op": {"t": "add", "pick": found}}]}
    return json.dumps({"card": card, "vocab": 1, "name": "Made up", "effects": [search]})


class Emulator(day.Emulator):
    """The app on an emulator, with every line it says kept by when it said it."""

    def __init__(self, out, apk):
        if "1" not in (self.asks("ro.kernel.qemu"), self.asks("ro.boot.qemu")):
            raise SystemExit("This is no emulator: nothing was done to it.")
        self.times = []  # (milliseconds since the app began, what was said)
        super().__init__(out, apk)

    @staticmethod
    def asks(what):
        return subprocess.run(["adb", "shell", "getprop", what], capture_output=True, text=True, check=False).stdout.strip()

    def hears(self):
        for line in self.cat.stdout:
            self.log.write(line)
            found = re.match(r"\w/(\w+)\s*: (?:#\d+ (?:\+(\d+)ms)? ?)?(.*)", line)
            if found:
                with self.lock:
                    if found[2]:
                        self.times.append((int(found[2]), found[1], found[3][:40]))
                    self.heard(found[1], found[3].rstrip())

    def begins(self):
        super().begins()
        local = os.path.join(self.out, "effects")
        os.makedirs(local, exist_ok=True)
        for card in MONSTERS:
            with open(os.path.join(local, f"{card}.json"), "w", encoding="utf-8") as to:
                to.write(effect(card))
        self.adb("push", local, "/data/local/tmp/")
        self.shell(f"run-as {self.pkg} mkdir -p files/neue-rs-preview/effects")
        self.shell(f"run-as {self.pkg} sh -c 'cp /data/local/tmp/effects/*.json files/neue-rs-preview/effects/'")

    def drags(self, x, y, to_x, to_y, then=lambda: None):
        """A finger that goes there slowly, as one that carries a card, and rests before it lets go."""
        self.shell(f"input motionevent DOWN {x} {y}")
        for step in range(1, 9):
            self.shell(f"input motionevent MOVE {x + (to_x - x) * step // 8} {y + (to_y - y) * step // 8}")
        then()
        self.shell(f"input motionevent UP {to_x} {to_y}")

    def holds_at(self, x, y):
        self.shell(f"input swipe {x} {y} {x} {y} 900")

    def since(self):
        with self.lock:
            return len(self.times)

    def answered(self, since):
        """From a finger's lift to the frame that came of it, the longest and the middle time between two frames after, and how many."""
        with self.lock:
            told = self.times[since:]
        lifts = [ms for ms, tag, words in told if tag == "NeueTouch" and re.match(r"finger \d+ Up", words)]
        if not lifts:
            return None
        frames = [ms for ms, tag, words in told if tag == "NeueFrame" and " frame " in words and ms >= lifts[-1]]
        if not frames:
            return None
        gaps = sorted(b - a for a, b in zip(frames, frames[1:]) if b - a < 1000)
        return frames[0] - lifts[-1], gaps[-1] if gaps else 0, gaps[len(gaps) // 2] if gaps else 0, len(frames)


class StandIn(day.StandIn):
    """The same on this computer, at a form's size."""

    def __init__(self, out, form):
        super().__init__(out, None)
        self.size, self.density = SIZES[form]

    def opens(self):
        program = os.path.join(HERE, "..", "..", "target", "debug", "examples", "stand_in")
        errors = open(os.path.join(self.out, "neue.txt"), "a", encoding="utf-8")
        words = [program, os.path.join(self.folder, "data"), *map(str, self.size), self.density]
        self.app = subprocess.Popen(words, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=errors, text=True)
        if self.app.stdout.readline().strip() != "ready":
            raise day.Gone("the stand-in did not open")

    def begins(self):
        super().begins()
        folder = os.path.join(self.folder, "data", "effects")
        os.makedirs(folder, exist_ok=True)
        for card in MONSTERS:
            with open(os.path.join(folder, f"{card}.json"), "w", encoding="utf-8") as to:
                to.write(effect(card))

    def drags(self, x, y, to_x, to_y, then=lambda: None):
        self.does(f"at down {x} {y}")
        for step in range(1, 9):
            self.does(f"at move {x + (to_x - x) * step // 8} {y + (to_y - y) * step // 8}")
            self.does("wait 60")
        then()
        self.does(f"at up {to_x} {to_y}")

    def holds_at(self, x, y):
        self.does(f"at down {x} {y}")
        self.does("wait 900")
        self.does(f"at up {x} {y}")

    def since(self):
        return 0

    def answered(self, _):
        return None


def middle(box):
    return (box[0] + box[2]) // 2, (box[1] + box[3]) // 2


class Duel:
    """The duel, a step at a time."""

    def __init__(self, phone, out, form):
        self.phone, self.out, self.form = phone, out, form
        self.failed, self.steps, self.presses, self.monster = 0, 0, [], 0
        self.summary = open(os.path.join(out, "summary.md"), "w", encoding="utf-8")

    def note(self, words):
        print(words, flush=True)
        self.summary.write(words + "\n")
        self.summary.flush()

    # What is read.

    def boxes(self):
        return self.phone.page()["boxes"]

    def kept(self):
        """The duel as the app keeps it: its header and each entry's action."""
        text = self.phone.file(KEPT)
        if not text:
            raise day.Gone(f"no {KEPT} among the app's files")
        whole = json.loads(text)
        cursor = whole.get("cursor")
        entries = whole["entries"] if cursor is None else whole["entries"][:cursor]
        return whole["header"], [entry["action"] for entry in entries]

    def until(self, what, right, seconds=12):
        """The last actions once `right` of them, which is what the step was for."""
        end = time.time() + seconds
        while True:
            actions = self.kept()[1]
            if right(actions):
                return actions
            if time.time() > end:
                last = [{k: v for k, v in a.items() if k != "toss"} for a in actions[-3:]]
                raise day.Gone(f"{what} did not come: the duel ends with {json.dumps(last)}")
            self.phone.wait(0.4)

    def hand(self):
        """The cards in the near hand, by their number at the table, with the passcode of each and where a finger meets it."""
        boxes, main = self.boxes(), self.kept()[0]["seats"][0]["main"]
        l, t, r, b = boxes["duel:hand:0"]
        found = {}
        for name, at in boxes.items():
            uid = int(name[10:]) if name.startswith("duel:card:") else 0
            x, y = middle(at)
            # The top of a pile lies beside a hand, or under its end.
            piled = any(p[0] <= x <= p[2] and p[1] <= y <= p[3] for n, p in boxes.items() if n.startswith("duel:pile:"))
            if 0 < uid <= len(main) and l <= x <= r and y >= t - (b - t) // 2 and at[3] > at[1] and not piled:
                # Its left edge: the card after it lies over the rest.
                found[uid] = (main[uid - 1], (at[0] + (at[2] - at[0]) // 5, y))
        return found

    # What a finger does.

    def pressed(self, name, does, then=1.2):
        """One press, and how soon the screen answered it."""
        since = self.phone.since()
        does()
        self.phone.wait(then)
        took = self.phone.answered(since)
        if took:
            self.presses.append((name, *took))

    def tap(self, name, then=1.2):
        at = middle(self.phone.named(name))
        self.pressed(name, lambda: self.phone.press(*at), then)

    def away(self):
        """A press on nothing puts away what stands over the table."""
        l, t, r, b = self.phone.named("duel:score:0")
        self.phone.press((l + r) // 2, b + 12)
        self.phone.wait(1)

    def step(self, name, does):
        self.steps += 1
        failed = None
        try:
            said = does()
        except (day.Gone, subprocess.TimeoutExpired, KeyError) as why:
            failed = why
            self.failed += 1
        self.phone.picture(f"{self.steps:02}-{re.sub(r"[^a-z]+", "-", name.lower())}")
        self.note(f"- **failed: {name}: {failed}**" if failed else f"- ok: {name}" + (f": {said}" if said else ""))
        return failed is None

    # The steps.

    def opens(self):
        phone = self.phone
        if self.form == "lying":
            phone.more("rotate")
            phone.wait(4)
        form = phone.page()["form"]
        if form != FORMS[self.form]:
            raise day.Gone(f"it is a {form}, and not a {FORMS[self.form]}")
        self.goes_to_the_table()
        return form

    def goes_to_the_table(self):
        phone = self.phone
        if self.form == "tablet":
            if "shell:go:duel" not in self.boxes():
                # The page's title opens the index.
                phone.press(int(120 * phone.page()["size"][0] / 2560), int(48 * phone.page()["size"][0] / 2560))
                phone.wait(1.5)
            phone.tap("shell:go:duel", 2)
        else:
            phone.more("duel")
        phone.wait(1)

    def deals(self):
        """Dealt again where the hand has nothing to attack with, which one in a hundred has."""
        for _ in range(5):
            said = self.deals_once()
            if any(code in ATTACKERS for code, _ in self.hand().values()):
                return said
        raise day.Gone("no hand of five had a monster to attack with")

    def deals_once(self):
        self.tap("duel:bar:new")
        # Both sides, whose dice are thrown: a first duel is offered as a test hand, and an older app asks nothing.
        if self.phone.stands("duel:setup:who:1", 2):
            self.tap("duel:setup:who:1")
        self.tap("duel:setup:deal", 4)
        for _ in range(8):
            for seat in (0, 1):
                self.tap(f"duel:dice:{seat}", 4)
            if self.phone.stands("duel:opening:first", 4):
                break
        else:
            raise day.Gone("nobody won the roll")
        rolls = [a for a in self.kept()[1] if a["t"] == "opening-roll"][-2:]
        won = max(rolls, key=lambda a: sum(a["values"]))["seat"]
        self.tap("duel:opening:first" if won == 0 else "duel:opening:second", 2)
        self.until("the first turn", lambda a: a[-1]["t"] != "opening-roll")
        return f"seat {won} won the roll, and five cards are in the hand" if len(self.hand()) == 5 else f"{len(self.hand())} cards in the hand"

    def to_phase(self, phase):
        for _ in range(6):
            actions = self.kept()[1]
            turns = [i for i, a in enumerate(actions) if a["t"] in ("end", "go-first")]
            now = [a["phase"] for a in actions[turns[-1] if turns else 0:] if a["t"] == "phase"]
            if now and now[-1] == phase:
                return
            boxes, named = self.boxes(), f"duel:phase:{PHASES.index(phase)}"
            if "duel:phase:next" in boxes:
                self.tap("duel:phase:next")
            elif named in boxes:
                self.tap(named)
            else:
                # A phone lying down with no room for the phase next: every phase is in the menu of the one it is.
                self.tap("duel:phase:now")
                self.tap(f"menu:duelphase:phase:{PHASES.index(phase)}")
        raise day.Gone(f"{phase} is not come to")

    def summons(self):
        self.to_phase("MAIN1")
        uid, (_, at) = next((uid, card) for uid, card in self.hand().items() if card[0] in ATTACKERS)
        to = middle(self.phone.named("duel:zone:0:m3"))
        self.pressed("a card dropped", lambda: self.phone.drags(*at, *to, then=lambda: self.phone.picture("02-carried")), 1.5)
        self.monster = uid
        self.until("the summon", lambda a: a[-1]["t"] == "move" and a[-1]["uid"] == uid and a[-1]["to"].get("index") == 2)

    def sets(self):
        cards = self.hand()
        uid, (_, at) = next(((u, c) for u, c in cards.items() if c[0] not in MONSTERS), next(iter(cards.items())))
        self.pressed("a card in the hand", lambda: self.phone.press(*at))
        self.phone.picture("verbs")
        self.tap("say:Set", 1.5)
        self.until("the Set", lambda a: any(m["t"] == "move" and m["uid"] == uid and "DOWN" in (m.get("pos") or "") for m in a[-2:]))

    def activates(self):
        self.tap(f"duel:card:{self.monster}")
        self.tap("say:Shortcut", 1.5)
        self.until("the link", lambda a: a[-1]["t"] == "chain" and a[-1]["uid"] == self.monster)

    def answers(self):
        at = middle(self.phone.named("duel:chain"))
        self.pressed("the chain, held", lambda: self.phone.holds_at(*at), 1.5)
        self.phone.picture("chain-menu")
        written = next((name for name in ("say:Resolve_as_written", "duel:link:1") if name in self.boxes()), None)
        if not written:
            raise day.Gone(f"no menu over the chain: {' '.join(sorted(n for n in self.boxes() if 'duel' in n))[:500]}")
        self.tap(written, 2)
        self.phone.picture("shortcut-window")
        offered = [n for n in self.boxes() if n.startswith("duel:shortcut:")]
        picks = [n for n in offered if n.startswith("duel:shortcut:pick:")]
        if not picks:
            raise day.Gone(f"the window offers {offered}")
        self.tap(picks[0])
        if "duel:shortcut:enter" in self.boxes():
            self.tap("duel:shortcut:enter", 2)
        self.until("the card found", lambda a: any(x["t"] == "move" and x["to"].get("kind") == "HAND" for x in a[-5:]) and a[-1]["t"] == "resolve")
        return f"{len(picks)} cards offered"

    def opens_a_pile(self):
        self.tap("duel:pile:0:Deck", 1.5)
        cards = [n for n in self.boxes() if n.startswith("duel:card:")]
        self.phone.picture("pile-open")
        self.tap("duel:strip:close")
        if "duel:strip:close" in self.boxes():
            raise day.Gone("the pile does not shut")
        return f"{len(cards)} cards on the table and in it"

    def loses_life(self):
        self.tap("duel:score:0")
        self.phone.picture("life-pad")
        self.tap("duel:lp:-1000")
        self.until("the loss", lambda a: a[-1]["t"] == "lp" and a[-1].get("delta") == -1000)
        if "duel:lp:close" in self.boxes():
            self.tap("duel:lp:close")

    def takes_back(self):
        before = len(self.kept()[1])
        self.tap("duel:bar:undo")
        self.until("the move taken back", lambda a: len(a) == before - 1)
        self.tap("duel:bar:redo")
        self.until("and made again", lambda a: len(a) == before)

    def attacks(self):
        self.tap("duel:phase:end", 2.5)
        self.tap("duel:phase:end", 2.5)
        self.until("the third turn", lambda a: sum(x["t"] == "end" for x in a) >= 2)
        self.to_phase("BATTLE")
        at, to = middle(self.phone.named(f"duel:card:{self.monster}")), middle(self.phone.named("duel:score:1"))
        self.pressed("an attack dropped", lambda: self.phone.drags(*at, *to, then=lambda: self.phone.picture("attack-carried")), 1.5)
        self.until("the attack", lambda a: any(x["t"] == "attack" for x in a[-3:]))
        self.phone.picture("attack-declared")
        if self.phone.stands("duel:battle:apply", 3):
            self.tap("duel:battle:apply", 2)
        self.until("the damage", lambda a: any(x["t"] == "lp" and x["seat"] == 1 for x in a[-3:]))

    def opens_the_menu(self):
        self.tap("duel:bar:table")
        rows = [n for n in self.boxes() if n.startswith("menu:")]
        if len(rows) < 4:
            raise day.Gone(f"the menu holds {rows}")
        self.phone.picture("menu")
        self.phone.back()
        self.phone.wait(1)
        return f"{len(rows)} rows"

    def comes_back(self):
        phone, before = self.phone, self.kept()[1]
        phone.home()
        phone.wait(3)
        ended = phone.ended()
        phone.front()
        phone.wait(6)
        if not phone.stands("duel:table", 5):
            self.goes_to_the_table()
        phone.named("duel:table", 10)
        if self.kept()[1] != before:
            raise day.Gone("the duel is not as it was left")
        if f"duel:card:{self.monster}" not in self.boxes():
            raise day.Gone("the monster is not on the table")
        return "the process ended out of sight" if ended else "the process was not ended"

    def replays(self):
        name = "duel:bar:replays"
        if name not in self.boxes():
            # No room for it in the bar.
            x = middle(self.phone.named("duel:bar:table"))[0]
            self.tap("duel:bar:table")
            tall = self.phone.page()["size"][1]
            for _ in range(8):
                at = next(((n, b) for n, b in self.boxes().items() if n.startswith("menu:") and n.endswith(":replays")), None)
                # Whole in sight: on a phone lying down the menu's last rows stand below the screen.
                if at and at[1][3] - at[1][1] >= 80:
                    name = at[0]
                    break
                self.phone.swipe(x, tall * 3 // 4, x, tall // 4)
                self.phone.wait(0.8)
        self.tap(name, 2)
        self.phone.picture("library")
        self.tap("duel:library:keep", 2)
        kept = next((n for n in self.boxes() if n.startswith("duel:library:watch:")), None)
        if not kept:
            raise day.Gone("the duel is not in the library")
        self.tap(kept, 3)
        self.phone.named("duel:replay:timeline")
        steps = [n for n in self.boxes() if n.startswith("duel:replay:")]
        self.phone.picture("replay")
        return " ".join(sorted(steps))

    def lives(self):
        self.phone.begins()
        self.phone.wait(3)
        steps = [
            ("the table", self.opens), ("dealt", self.deals), ("a monster summoned by a drag", self.summons), ("a card Set by its verb", self.sets),
            ("an effect activated", self.activates), ("answered in the Shortcut window", self.answers), ("a pile opened and shut", self.opens_a_pile),
            ("life points lost", self.loses_life), ("taken back and made again", self.takes_back), ("an attack by a drag", self.attacks),
            ("the table's menu", self.opens_the_menu), ("ended out of sight and brought back", self.comes_back), ("the replay", self.replays),
        ]
        for name, does in steps:
            if not self.step(name, does) and name in ("the table", "dealt"):
                break
        self.times()
        crashes = self.phone.ends()
        if crashes:
            self.failed += 1
            self.note(f"- **failed: the crash buffer: {crashes[:600]}**")

    def times(self):
        if not self.presses:
            return
        with open(os.path.join(self.out, "presses.csv"), "w", encoding="utf-8") as to:
            to.write("press,answered_ms,longest_frame_ms,middle_frame_ms,frames\n")
            to.writelines(",".join(map(str, press)) + "\n" for press in self.presses)
        first = sorted(press[1] for press in self.presses)
        long = sorted(press[2] for press in self.presses)
        self.note(f"\n{len(first)} presses: answered in {first[len(first) // 2]} ms in the middle and {first[-1]} at most; the longest "
                  f"time between two frames {long[len(long) // 2]} ms in the middle and {long[-1]} at most\n")
        self.note("| Press | Answered, ms | Longest between frames, ms | Middle, ms | Frames |\n| --- | --- | --- | --- | --- |")
        for name, *numbers in self.presses:
            self.note(f"| {name} | " + " | ".join(map(str, numbers)) + " |")


def main():
    asked = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    asked.add_argument("out")
    asked.add_argument("--apk")
    asked.add_argument("--here", action="store_true")
    asked.add_argument("--form", choices=FORMS, required=True)
    given = asked.parse_args()
    if given.here == bool(given.apk):
        asked.error("one of --apk and --here")
    os.makedirs(given.out, exist_ok=True)
    phone = StandIn(given.out, given.form) if given.here else Emulator(given.out, given.apk)
    duel = Duel(phone, given.out, given.form)
    duel.note(f"## A duel by finger, {FORMS[given.form]}\n")
    try:
        duel.lives()
    except day.Gone as why:
        duel.failed += 1
        duel.note(f"- **failed: it ends here: {why}**")
        phone.ends()
    duel.note(f"\n{duel.failed} failed." if duel.failed else "\nAll of it held.")
    duel.summary.close()
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.path.join(given.out, "summary.md"), encoding="utf-8") as of, \
                open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as to:
            to.write(of.read())
    sys.exit(1 if duel.failed else 0)


if __name__ == "__main__":
    main()
