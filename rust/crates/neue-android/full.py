#!/usr/bin/env python3
"""A phone whose disk is really full (B1810, B1815, B1869): what stands of what the person did on it, and what the app says.

    full.py --apk <apk> <out-folder>                       on the emulator `adb` reaches, and on nothing else
    full.py --here <a small disk's folder> <out-folder>    on the stand-in, its data on a disk of its own of some 80 MB:
                                                           mount -t tmpfs -o size=80m tmpfs <folder>

Four times over: a duel played and the app put away while there is room, so that the older state is on the disk; then the disk filled by a
file of this walk's own, a card taken out of the deck and something more said at the table; then the app put away and ended there, as
Android ends one. Opened again, it is asked for the deck, and for what was said at the table.
  the last byte   filled whole, the room given back before the app opens again
  still full      opened again while there is still no room, and room made only then
  dealt over      another duel dealt over the one that was played, before the app is put away
  a little        the same with 150 KB left free, which is too little for some of what is written and enough for the rest

What the app said is written down each time. What is gone ends the walk red, also where that was said: a little room is enough to keep it.
"""

import argparse
import os
import re
import shutil
import sqlite3
import sys
import tempfile
import time

import day
import versions
from day import DECK, STORE, Gone

FILLER = "/data/local/tmp/neue-filler"
SPACE = "/data/local/tmp/neue-space"
LEFT_KB = 200  # fewer than these are free once the disk is called full
LITTLE_KB = 150


class Phone(versions.Device):
    """The emulator, its disk filled by a file of the shell's, which has no more right to the last of it than an app."""

    def free(self):
        """Bytes an app may still write."""
        blocks, size = self.shell("stat -f -c '%a %S' /data").split()[:2]
        return int(blocks) * int(size)

    def fills(self, leaves=0):
        self.empties()
        self.shell(f"head -c {leaves * 1024} /dev/zero > {SPACE}")
        most = self.free() // (1024 * 1024) - 8
        said = self.shell(f"fallocate -l {most}M {FILLER}", seconds=300).strip()
        # What the system gives back as it comes to it is taken again, until nothing more is.
        for _ in range(20):
            self.shell(f"for kb in 1024 256 64 16 4; do while head -c ${{kb}}k /dev/zero >> {FILLER} 2> /dev/null; do :; done; done; sync", seconds=300)
            time.sleep(1)
            if self.free() < 16 * 1024:
                break
        else:
            raise Gone(f"the disk is not full: {self.free() // 1024} KB are free: {said[:200]}")
        self.shell(f"rm -f {SPACE}; sync")

    def empties(self):
        self.shell(f"rm -f {FILLER} {SPACE}; sync")

    def notes(self, since):
        with self.lock:
            return [words.partition("the note says: ")[2] for tag, words in self.said[since:] if "the note says: " in words]


class StandIn(versions.StandIn):
    """The app on this computer, its folder on a small disk."""

    def __init__(self, out, small):
        super().__init__(out, None)
        shutil.rmtree(self.folder)
        self.folder, self.small = tempfile.mkdtemp(prefix="neue-full-", dir=small), small

    def free(self):
        disk = os.statvfs(self.small)
        return disk.f_bavail * disk.f_frsize

    def fills(self, leaves=0):
        self.empties()
        most = self.free() - leaves * 1024
        with open(os.path.join(self.small, "filler"), "wb") as to:
            os.posix_fallocate(to.fileno(), 0, most)

    def empties(self):
        if os.path.exists(os.path.join(self.small, "filler")):
            os.remove(os.path.join(self.small, "filler"))

    def lines(self):
        with open(os.path.join(self.out, "neue.txt"), encoding="utf-8", errors="replace") as of:
            return of.read().splitlines()

    def mark(self):
        return len(self.lines())

    def notes(self, since):
        return [line.partition("the note says: ")[2] for line in self.lines()[since:] if line.startswith("the note says: ")]


class Full(day.Day):
    def __init__(self, phone, out, here):
        super().__init__(phone, out, 1, here)
        self.untried = 0
        # The deck on the builder, by its id in the library, and every one there is. A copy that is opened is a deck of its own.
        self.deck, self.decks_there, self.copied = DECK, set(), False

    def skip(self, words):
        self.untried += 1
        self.note(f"- not tried: {words}")

    def white(self, when):
        """Nothing here is about its paper."""

    def told(self, when, since):
        """What the app said to the person since then, written down and given back."""
        notes = [note for note in self.phone.notes(since) if note]
        self.note(f"- said {when}: {' / '.join(notes) or 'nothing'}")
        return " / ".join(notes)

    def room(self, when):
        self.note(f"- {self.phone.free() // 1024} KB are free {when}")

    def stored(self):
        """What is on the disk: how many cards the library has in the deck, what was said at the table in play and in the replays, and the
        copies of decks nobody saved."""
        phone = self.phone
        with tempfile.TemporaryDirectory() as folder:
            for end in ("", "-wal"):
                data = phone.file(STORE + end)
                if data:
                    with open(os.path.join(folder, STORE + end), "wb") as to:
                        to.write(data)
            store = sqlite3.connect(os.path.join(folder, STORE))
            there = {of for (of,) in store.execute("SELECT id FROM deckEntity")}
            new = there - self.decks_there
            if self.copied and new:
                self.deck, self.copied = new.pop(), False
            self.decks_there = there
            row = store.execute("SELECT main, extra, side FROM deckEntity WHERE id = ?", (self.deck,)).fetchone()
            store.close()
        cards = sum(len(re.findall(r"\d+", part or "")) for part in row) if row else 0
        read = lambda path: (phone.file(path) or b"").decode("utf-8", "replace")
        replays = "\n".join(read(f"duel/replays/{name}") for name in phone.files("duel/replays"))
        return cards, read("duel/current.json"), replays, phone.files("recovered")

    def says(self, words):
        """`words` said at the table, which has to stand there."""
        phone = self.phone
        phone.more("duel")
        phone.named("duel:bar:command")
        phone.tap("duel:bar:command")
        phone.types(f"say {words}")
        phone.wait(1)
        phone.enter()
        phone.wait(1.5)
        if phone.stands("duel:spot:shut", 1):
            phone.tap("duel:spot:shut")

    def takes_one_out(self):
        phone = self.phone
        self.comes_home()
        before = phone.page()["total"]
        l, t, r, b = phone.named("card:main:0")
        for _ in range(3):
            phone.double((l + r) // 2, (t + b) // 2)
            phone.wait(2)
            if phone.page()["viewing"] == "nothing":
                break
            phone.back()
            phone.wait(1)
        self.cards = phone.page()["total"]
        if self.cards != before - 1:
            raise Gone(f"the deck held {before} cards and holds {self.cards}")

    def deals_over(self, name):
        """Another duel dealt over the one that was played. Whether one was."""
        phone = self.phone
        phone.tap("duel:bar:new")
        if phone.stands("duel:setup:who:1", 2):
            phone.tap("duel:setup:who:1")
        phone.tap("duel:setup:deal", 6)
        phone.picture(f"{name}-dealt-over")
        return any(phone.stands(named, 2) for named in ("duel:dice:0", "duel:opening:first"))

    def put_away(self, name):
        try:
            self.phone.home()
        except Gone as why:
            self.held(False, f"{name}: {why}")
        self.phone.wait(4)

    def one(self, name, leaves=0, opens_full=False, over=False):
        phone = self.phone
        slug = name.replace(" ", "-")
        older, newer = f"lanterns before {slug}", f"lanterns on {slug}"
        # While there is room.
        phone.empties()
        self.comes_home()
        phone.more("duel")
        if not phone.stands("duel:table", 4):
            self.comes_home()
            self.duels(1)
        self.says(older)
        phone.back()
        self.comes_home()
        self.put_away(name)
        cards, duel, _, before = self.stored()
        if cards != phone.page()["total"] or older not in duel:
            raise Gone(f"with room on the disk it kept {cards} cards, and the duel {'whole' if older in duel else 'not whole'}")
        phone.front()
        phone.wait(5)
        # And with none.
        phone.fills(leaves)
        free = phone.free()
        self.held(free < LEFT_KB * 1024, f"{name}: the disk is full, {free // 1024} KB are free")
        try:
            since = phone.mark()
            self.takes_one_out()
            phone.wait(8)
            deck = self.told("of the deck", since)
            phone.picture(f"{slug}-deck")
            since = phone.mark()
            self.says(newer)
            dealt = over and self.deals_over(slug)
            table = self.told("at the table" + (", where another duel was dealt" if dealt else ", where no other duel was dealt" if over else ""), since)
            self.room("before it is put away")
            self.put_away(name)
            if not phone.ended():
                raise Gone("the system did not end it")
            self.room("after its end")
            if not opens_full:
                phone.empties()
            since = phone.mark()
            phone.front()
            opened = phone.stands("card:main:0", 60)
            self.held(opened, f"{name}: it opens again" + (" with the disk still full" if opens_full else ""))
            phone.wait(8)
            again = self.told("as it opened again", since)
            phone.picture(f"{slug}-opened-again")
            self.stands(name, newer, before, deck, table, dealt, again)
        finally:
            phone.empties()
        phone.wait(15)
        # What the full disk left behind hinders nothing once there is room.
        self.comes_home()
        phone.more("duel")
        if phone.stands("duel:table", 4):
            self.says(f"lanterns after {slug}")
            phone.back()
        self.takes_one_out()
        phone.wait(6)
        self.put_away(name)
        cards, duel, _, _ = self.stored()
        self.held(cards == self.cards, f"{name}: with room again the deck is kept: {cards} cards of {self.cards}")
        self.held(f"lanterns after {slug}" in duel, f"{name}: and the duel")
        phone.front()
        phone.wait(5)

    def stands(self, name, newer, before, deck, table, dealt, again):
        """What is there of what was done on the full disk; where it is not, whether the person was told."""
        phone = self.phone
        shows = phone.page()["total"]
        cards, duel, replays, copies = self.stored()
        new = [copy for copy in copies if copy not in before]
        words = f"{name}: the deck as it was left had {self.cards} cards; the app shows {shows}, the library has {cards}, beside it lie {new or 'no copies'}"
        if shows == self.cards:
            self.held(True, f"{words}: it stands")
        elif new and "kept as" in again:
            self.held(True, f"{words}: a copy of it is offered")
            self.opens_the_copy(name)
        else:
            self.held(False, f"{words}: the change is gone, and " + ("nobody was told" if not deck + again else
                      "as it opened again that was said" if again else "that was said before its end and not as it opened again"))
        where = "on the table" if newer in duel else "among the replays" if newer in replays else ""
        if where:
            self.held(True, f"{name}: what was said at the table stands {where}")
        else:
            self.held(False, f"{name}: what was said at the table is gone" + (", with the duel another was dealt over" if dealt else "") +
                      (": that it could not be kept was said" if table else ", and nobody was told"))

    def opens_the_copy(self, name):
        phone = self.phone
        at = next((at for words, at in reversed(phone.told()) if words == "Open" and at), None)
        if not at:
            self.held(False, f"{name}: the offer of the copy has nothing to press")
            return
        phone.press(*at)
        phone.wait(4)
        shows, self.copied = phone.page()["total"], True
        self.held(shows == self.cards, f"{name}: Open brings the copy, of {shows} cards")
        phone.picture(f"{name.replace(' ', '-')}-copy")

    def lives(self):
        phone = self.phone
        phone.begins()
        phone.wait(3)
        self.held(phone.stands("card:main:0", 60), "opened on the made-up scene")
        for name, how in (("the last byte", {}), ("still full", {"opens_full": True}), ("dealt over", {"over": True}),
                          ("a little", {"leaves": LITTLE_KB, "over": True})):
            self.note(f"\n### {name.capitalize()}\n")
            self.step(name, lambda: self.one(name, **how))
        phone.empties()
        crashes = phone.ends()
        self.crashed(crashes)


def main():
    asked = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    asked.add_argument("out")
    asked.add_argument("--apk")
    asked.add_argument("--here", metavar="SMALL")
    given = asked.parse_args()
    if bool(given.here) == bool(given.apk):
        asked.error("one of --apk and --here")
    if given.here:
        disk = os.statvfs(given.here)
        if disk.f_blocks * disk.f_frsize > 1 << 30:
            asked.error(f"{given.here} is no small disk: it would be filled to its last byte")
    else:
        day.emulator_or_nothing()

    def last(walk):
        walk.note(f"\n{walk.failed} failed, {walk.untried} not tried." if walk.failed or walk.untried else "\nAll of it held.")
        return not walk.failed and not walk.untried

    makes = (lambda: StandIn(given.out, given.here)) if given.here else (lambda: Phone(given.out, given.apk))
    right = day.walks(given.out, 2, makes, lambda phone: Full(phone, given.out, bool(given.here)),
                      lambda _: "## A phone whose disk is full, in the Rust app\n", last)
    sys.exit(0 if right else 1)


if __name__ == "__main__":
    main()
