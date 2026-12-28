#!/usr/bin/env python3
"""The folder lent to sync, in use on both sides of the switch (docs/rust/R8.md, what Android keeps), for switch-android-keeps.sh:

    switch-folder.py lay <out>            a made-up PC's deck laid in the synced folder, before the old app is given it
    switch-folder.py after <out>          the new app has the folder still: the PC changed something meanwhile, Sync now is pressed, and both have all
    switch-folder.py here <out> <the stand-in>    the second on this computer, over a folder of its own

It prints what held and what did not, a line each, and ends with 1 where anything did not. What it presses and reads is day_six.py's, and like it it goes on
nothing but an emulator.
"""
import json
import os
import re
import shutil
import sys
import tempfile
import time

import day_six
from day_six import CARD, PC, PLACE, Gone

BEFORE = {"d-pc-one": ("Heron", [CARD, CARD + 1])}
MEANWHILE = {**BEFORE, "d-pc-two": ("Reed", [CARD + 2, CARD + 3, CARD + 4])}
COPY = "Reed copy"


def row(name):
    """A deck's row, which a reader of the screen may have in one with its counts and its day, and that it is on the builder (run 52382855461)."""
    return re.escape(name) + r"(\s+(On the builder|\d).*)?"


class Walk:
    def __init__(self, phone):
        self.phone, self.failed = phone, 0

    def held(self, right, words):
        print(words if right else f"FAILED: {words}", flush=True)
        self.failed += not right
        return right

    def lay(self, decks, at):
        fresh = tempfile.mkdtemp(prefix="neue-folder-")
        day_six.been(fresh, at, decks)
        if self.phone.here:
            shutil.copytree(fresh, self.phone.synced, dirs_exist_ok=True)
            return
        self.phone.shell(f"mkdir -p {PLACE}/NeueMasterTool/blobs {PLACE}/NeueMasterTool/devices")
        for kind in ("blobs", "devices"):
            self.phone.adb("push", f"{fresh}/NeueMasterTool/{kind}/.", f"{PLACE}/NeueMasterTool/{kind}/")

    def ours(self):
        """The decks this device's own list has, each by its name with its cards, read from the folder itself."""
        root = f"{self.phone.place(tempfile.mkdtemp(prefix='neue-folder-') + '/place')}/NeueMasterTool"
        lists = [json.load(open(f"{root}/devices/{name}")) for name in os.listdir(f"{root}/devices")]
        mine = [one for one in lists if one["device"] != PC]
        if not self.held(len(mine) == 1, f"the synced folder has {len(mine)} list of this device's"):
            return {}
        held = [json.load(open(f"{root}/blobs/{item['hash']}")) for path, item in mine[0]["items"].items()
                if path.startswith("decks/") and not item.get("deleted")]
        return {deck["name"]: deck["main"] for deck in held}

    def syncs(self, picture):
        said = self.phone.syncs()
        self.phone.picture(picture)
        self.held(said.startswith("Synced at"), f"Sync now says \"{said}\"")

    def after(self):
        phone = self.phone
        self.lay(MEANWHILE, int(time.time() * 1000))
        phone.front()
        phone.sees("Builder", 60)
        phone.wait(3)
        phone.clear()
        self.syncs("14-synced")
        phone.press("Decks", then=2)
        phone.picture("15-decks")
        for name, _ in MEANWHILE.values():
            self.held(bool(phone.sees(row(name), 5)), f"the other device's deck \"{name}\" is in the library")
        # A deck of this device's own: with no network there is no card list to build one from, and a copy asks for none.
        self.copies("Reed")
        phone.picture("16-a-deck-of-its-own")
        self.held(bool(phone.sees(row(COPY), 5)), f"\"{COPY}\" is made on this device")
        self.syncs("17-synced-again")
        ours = self.ours()
        self.held(ours.get(COPY) == MEANWHILE["d-pc-two"][1], f"and it is in the folder with its cards, for the other device to fetch: {sorted(ours)}")

    def copies(self, name):
        """*Duplicate* in the menu of the deck's own row: the *More* beside its name."""
        phone = self.phone
        _, _, (_, top, _, foot), _ = phone.sees(row(name), 5) or [None, None, (0, 0, 0, 0), None]
        more = [at for words, _, at, _ in phone.words() if words.startswith("More") and top <= (at[1] + at[3]) // 2 <= foot + (foot - top)]
        if not more:
            raise Gone(f"no menu beside the deck \"{name}\"")
        l, t, r, b = more[0]
        phone.tap((l + r) // 2, (t + b) // 2)
        phone.wait(1.5)
        phone.press("Duplicate", then=3)


def main():
    what, out = sys.argv[1], os.path.abspath(sys.argv[2])
    os.makedirs(out, exist_ok=True)
    if what == "here":
        phone = day_six.StandIn(out, os.path.abspath(sys.argv[3]), tempfile.mkdtemp(prefix="neue-folder-app-"), "1.90.0", False)
        os.makedirs(f"{phone.folder}/files")
        os.makedirs(f"{phone.folder}/databases")
        phone.synced = tempfile.mkdtemp(prefix="neue-folder-synced-")
        phone.front()
        phone.wait(3)
        phone.does(f"lends {phone.synced}")
        phone.wait(4)
    else:
        phone = day_six.Emulator(out)
    walk = Walk(phone)
    if what == "lay":
        walk.lay(BEFORE, int(time.time() * 1000) - 3_600_000)
    else:
        try:
            walk.after()
        except Gone as why:
            phone.picture("18-could-not-go-on")
            walk.held(False, f"the folder in use could not be walked to its end: {why}\n{phone.stands()}")
    sys.exit(1 if walk.failed else 0)


if __name__ == "__main__":
    main()
