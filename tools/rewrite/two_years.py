#!/usr/bin/env python3
"""A year of use on several devices, over a synced folder as people's folders are (docs/rust/R8.md). What fortnight.py leaves out:

    two_years.py <folder> --home <a folder Kotlin wrote> --classpath <file> --rust <test program> --cut <librename-cut.so>
                 [--devices rk,kk,rkr] [--minutes 60] [--seed 1] [--late] [--before] [--older <file>] [--one-name <n>]
                 [--full <n> [--full-place]] [--restore] [--stays] [--clock <n:minutes>] [--stops <n>] [--trace]

The devices are fortnight.py's own (FortnightDevice, and its twin in Rust), a letter each: k for Kotlin's app, r for one switched to
Rust's after its first sync, and o for a Kotlin app of the release before (--older, its class path), which is brought up to the others'
in the middle of the time. The first holds a made-up year (year.py, and here 40 decks' playbooks, proofs, marks, suggestions,
brains and seminars, 12 webs and 400 games), and each of the others begins with nothing. Then, round after round until the time is out:

  - each writes, changes, takes back and deletes things of every kind, at the same things more often than chance would have it
  - now and then a deck goes with everything kept for it, while another device writes in what is kept
  - some or all of them sync at the same moment, and something is written while a sync runs
  - with --late each has a copy of the synced folder of its own, as a cloud's program keeps one: what changed reaches the others in
    any order, some of it later, some of it cut short at first

With --one-name the device of that number (from 1; not the first) keeps its data on a disk that has one file for `Notes` and `notes`
(one_name.py), and files are given names that differ from their own, or from another's, in capitals alone.

With --full the device of that number (from 1) keeps its data on a small disk of its own, which is full for a day or so in every other
round: it syncs, is written in, has things deleted on it and is opened anew meanwhile, and what of that is refused is no fault. Then
there is room again, and the round is asked what every round is. With --full-place its copy of the synced folder (--late) lies on
that disk too. It wants root, for the disk.

With --restore one of the devices makes a backup before every other round, and puts it back after it: to its end, or it is closed or
killed on the way or a moment after, and opened again. The others may write meanwhile. What it holds then is of the backup or as it was,
nothing of it is half there or gone, and all of the backup where the restore ended; and that is what it wrote, by the rules of any round.

With --stays an o is never brought up to the others', and what goes wrong beside it is as wrong as anything: for a release that has B900's
mend. With --clock the device of that number has a clock that is so many minutes ahead, or behind (3:-1500); more than one, by commas. With
--stops the device of that number is killed in the middle of some of its syncs, and opened again. With --trace what every device agreed and
listed around each sync is kept beside the log, for each round that went wrong.

After each round everything arrives, all sync until there is no more to say, and it is asked that all hold the same, and of every
thing touched: what the last to know of it wrote is there, nothing that was written over or deleted is back, no version of a deck
that two changed is gone; and that whatever nobody touched is as it was. With --before the Kotlin app
is one of before B900 was mended, and what it loses is counted apart, as it is while a device is an o. How long the syncs took is said at the end.
tools/rewrite/two-years.sh builds what this needs and runs it."""
import argparse
import errno
import hashlib
import json
import os
import random
import re
import shutil
import sqlite3
import statistics
import subprocess
import sys
import time

import fortnight
from fortnight import CARD, DAY, MINUTE, T0, Device, Entries, Fault, Notes, leaf, rewritten

HERE = os.path.dirname(os.path.abspath(__file__))
LIKE = "example-lanterns"  # The deck of which Kotlin wrote one of everything.
LEARNED = 40
TOKEN = re.compile(r"tok-(\d+)")
FIRST = "as it was"
# What a deck takes with it that this touches (DeckLearning, and its versions).
OF_A_DECK = ["ai/playbooks/{}.json", "ai/evidence/{}.json", "ai/guides/{}.book.json", "ai/guides/{}.notes.json", "ai/guides/{}.suggestions.json",
             "ai/guides/{}.md", "ai/decks/{}.md", "ai/brain/{}/archive.json", "ai/brain/{}/items.json", "ai/seminars/{}/0.json",
             "ai/seminars/{}/1.json", "ai/seminars/{}/2.json", "deckversions/{}/one.json"]
# Whether one of the devices is on an app of before B900 and B143 were mended (docs/rust/BUGS.md).
BEFORE = False
# Written by the engine for itself.
OWN = ("ai/guide-recovery/", "ai/mail/")


def deck_id(n):
    return f"deck-{n:03}"


def kinds_of(deck):
    """The documents of entries that are one deck's."""
    kinds = []
    for kind in fortnight.ENTRIES:
        if LIKE in kind.path:
            kinds.append(Entries(kind.path.replace(LIKE, deck), kind.at, kind.key, kind.words, kind.stamp, kind.whole, kind.removes))
    return kinds + [Notes(f"ai/decks/{deck}.md"), Notes(f"ai/guides/{deck}.md")]


SHARED = [kind for kind in fortnight.ENTRIES + fortnight.NOTES if LIKE not in kind.path]
KINDS = {kind.path: kind for n in range(LEARNED) for kind in kinds_of(deck_id(n))} | {kind.path: kind for kind in SHARED}


def filled(home, year, out):
    """The year put over one of everything, and as much of what year.py leaves out."""
    shutil.copytree(home, out)
    shutil.copytree(year, out, dirs_exist_ok=True)
    # year.py keeps nothing of the documents in the library but its own settings: what else Kotlin wrote there comes back.
    with sqlite3.connect(f"{home}/kai_master_tool.db") as one:
        documents = one.execute("SELECT * FROM preferenceEntity").fetchall()
    library = sqlite3.connect(f"{out}/kai_master_tool.db")
    with library:
        library.executemany(f"INSERT OR IGNORE INTO preferenceEntity VALUES ({','.join('?' * len(documents[0]))})", documents)
    library.close()
    like = {}
    for path in OF_A_DECK[:1] + OF_A_DECK[1:2] + OF_A_DECK[3:5] + OF_A_DECK[7:9] + ["ai/seminars/{}/one.json", "deckversions/{}/one.json"]:
        with open(f"{out}/{path.format(LIKE)}", encoding="utf-8") as file:
            like[path] = file.read()

    def put(path, text):
        os.makedirs(os.path.dirname(f"{out}/{path}"), exist_ok=True)
        with open(f"{out}/{path}", "w", encoding="utf-8") as file:
            file.write(text)

    for n in range(LEARNED):
        deck = deck_id(n)
        for path, text in like.items():
            text = text.replace(LIKE, deck)
            if path.startswith("ai/seminars"):
                for k in range(3):
                    doc = json.loads(text)
                    doc.update(id=str(k), speech=[dict(doc["speech"][0], text=f"Made up line {i}") for i in range(300)])
                    put(f"ai/seminars/{deck}/{k}.json", json.dumps(doc))
                continue
            kind = KINDS.get(path.format(deck))
            if isinstance(kind, Entries):
                doc = kind.load(text.encode())
                all_ = kind.of(doc)
                one = all_[0]
                all_[:] = [kind.worded(kind.named(one, f"made-up-{i}", T0 - 90 * DAY + i), f"Made up {i}", T0 - 90 * DAY + i) for i in range(60)]
                text = kind.save(doc).decode()
            put(path.format(deck), text)


class Copy(Device):
    """A device, which may have a copy of the synced folder of its own, and can be told to sync without being waited for."""

    def __init__(self, args, base, n):
        super().__init__(args, base, ["Desk", "Tablet", "Phone", "Laptop"][n], "d" + "abcd"[n] * 12)
        if args.late:
            self.place = f"{base}/{self.name}/place"
        self.had, self.book, self.began = {}, {}, 0.0
        self.one_name = args.one_name == n + 1
        if self.one_name:
            os.makedirs(f"{base}/{self.name}/disk")
            os.makedirs(self.data)
            subprocess.Popen([sys.executable, f"{HERE}/one_name.py", f"{base}/{self.name}/disk", self.data], start_new_session=True)
            while not os.path.ismount(self.data):
                time.sleep(0.1)
        self.offset = dict((int(a), int(b)) for a, b in (one.split(":") for one in args.clock.split(",") if one)).get(n + 1, 0) * MINUTE
        self.stops = args.stops == n + 1
        self.full = args.full == n + 1
        if self.full:
            self.disk = f"{base}/{self.name}/xdg"
            os.makedirs(self.disk)
            # As large as a year and what is made in it, twice where the synced folder lies there too.
            with open(f"{self.disk}.img", "wb") as image:
                image.truncate((900 if args.full_place else 400) << 20)
            subprocess.run(["mkfs.ext4", "-q", "-m", "0", "-N", "100000", f"{self.disk}.img"], check=True)
            subprocess.run(["mount", "-o", "loop", f"{self.disk}.img", self.disk], check=True)
            if args.full_place:
                self.place = f"{self.disk}/place"
        self.args = argparse.Namespace(**vars(args))
        # What it wrote last, which it may take back: the way to write it, what was there before, and what stands now.
        self.last = None

    def read(self, path):
        """By exactly its own name, which a disk with one for both does not ask for."""
        at = self.file(path)
        while self.one_name and len(at) > len(self.data):
            at, name = os.path.split(at)
            if not os.path.isdir(at) or name not in os.listdir(at):
                return None
        return super().read(path)

    def tells(self, now, what):
        self.began = time.monotonic()
        self.proc.stdin.write(json.dumps({"do": what, "now": now + self.offset}) + "\n")
        self.proc.stdin.flush()

    def write(self, path, held, now):
        """At once, as the apps write: a sync that reads it meanwhile reads the old or the new."""
        if held is None:
            os.remove(self.file(path))
            return
        beside = f"{self.data}/harness.tmp" if self.one_name or self.full else f"{self.base}/tmp/{self.name}"
        try:
            with open(beside, "wb") as file:
                file.write(held)
        except OSError:
            if os.path.exists(beside):
                os.remove(beside)
            raise
        self.stamp(beside, now)
        os.makedirs(os.path.dirname(self.file(path)), exist_ok=True)
        os.replace(beside, self.file(path))


    def fills(self, left):
        """The disk is full but for `left` bytes."""
        with open(f"{self.disk}/ballast", "ab", buffering=0) as ballast:
            for size in (1 << 20, 4096):
                while True:
                    free = os.statvfs(self.disk)
                    if free.f_bavail * free.f_frsize < left + size:
                        break
                    try:
                        ballast.write(b"\0" * size)
                    except OSError as why:
                        if why.errno != errno.ENOSPC:
                            raise
                        break
                os.fsync(ballast.fileno())

    def empties(self):
        os.remove(f"{self.disk}/ballast")


class Cloud:
    """What stands between the devices' own copies of the synced folder: every file, and what each device has of it."""

    def __init__(self, r):
        self.files, self.r, self.short = {}, r, 0

    def passes(self, d, whole):
        """What `d` changed goes up and what others changed comes down: all of it, or some."""
        there = {}
        for here, _, names in os.walk(d.place):
            for name in names:
                at = os.path.relpath(f"{here}/{name}", d.place)
                with open(f"{here}/{name}", "rb") as file:
                    there[at] = file.read()
        paths = list(set(there) | set(self.files) | set(d.had))
        self.r.shuffle(paths)
        for path in paths:
            mine, was, theirs = there.get(path), d.had.get(path), self.files.get(path)
            here = None if mine is None else hashlib.sha256(mine).hexdigest()
            up = None if theirs is None else hashlib.sha256(theirs).hexdigest()
            if here == up and here == was or not whole and self.r.random() < 0.4:
                continue
            if here != was:
                # A device's list is its own to write, and a file of the store has its content's name.
                if mine is None:
                    self.files.pop(path, None)
                else:
                    self.files[path] = mine
                self.has(d, path, here)
            elif up != was:
                at = f"{d.place}/{path}"
                if theirs is None:
                    os.remove(at)
                    self.has(d, path, None)
                    continue
                os.makedirs(os.path.dirname(at), exist_ok=True)
                if not whole and len(theirs) > 2 and self.r.random() < 0.03:
                    # Cut short: the rest comes with a later pass.
                    self.short += 1
                    theirs = theirs[:len(theirs) // 2]
                try:
                    with open(f"{at}.part", "wb") as file:
                        file.write(theirs)
                except OSError as why:
                    # It comes when there is room.
                    if os.path.exists(f"{at}.part"):
                        os.remove(f"{at}.part")
                    if why.errno != errno.ENOSPC or whole:
                        raise
                    continue
                os.replace(f"{at}.part", at)
                self.has(d, path, hashlib.sha256(theirs).hexdigest())

    @staticmethod
    def has(d, path, what):
        if what is None:
            d.had.pop(path, None)
        else:
            d.had[path] = what


def state(path, held):
    """What is in a thing, told so that two apps' writings of it are the same: the last that was written in it."""
    if held is None:
        return None
    if path.startswith("decks/"):
        main = json.loads(held).get("main", [])
        return main[-1] if main else 0
    said = [int(n) for n in TOKEN.findall(held if isinstance(held, str) else held.decode("utf-8", "replace"))]
    return max(said) if said else FIRST


def parts(path, held):
    """The states of what is in a file by the names it is merged by; the whole of it where it is merged whole."""
    if held is None:
        return {}
    kind = KINDS.get(path)
    if isinstance(kind, Notes):
        return {line: FIRST for line in kind.entries(held)}
    if kind:
        way = kind.words[-1]
        out = {}
        for ident, one in kind.entries(held).items():
            for name in kind.words[:-1]:
                one = one[name]
            out[ident] = state("", one.get(way) or "")
        return out
    if path == "prefs/prep.json":
        games = [game["id"] for game in json.loads(held).get("games", [])]
        return {game: FIRST for game in games}
    if path == "prefs/neue.json":
        return {"genesysCap": json.loads(held).get("genesysCap")}
    return {None: state(path, held)}


class Years:
    def __init__(self, args, home, letters, seed):
        self.args, self.letters, self.r = args, letters, random.Random(seed)
        # Kotlin's device opens nothing that is not under this name.
        self.base = f"{args.folder}/fortnight/year-{letters}-{seed}{'-late' if args.late else ''}"
        self.now, self.tokens, self.wrong, self.rounds = T0, 0, [], 0
        self.wrote, self.over, self.files = {}, {}, set()
        self.gone, self.kept, self.by, self.crossed, self.unseen, self.back = set(), set(), {}, False, [], set()
        self.times = {"k": [], "r": []}
        self.told = {"at once": 0, "during a sync": 0, "refused for a while": 0, "decks gone whole": 0, "taken back": 0, "edits": 0, "renamed in capitals": 0, "beside one in capitals": 0,
                     "days with a full disk": 0, "done on it": 0, "refused on it": 0, "opened on it": 0, "not opened on it": 0,
                     "killed in a sync": 0, "put back": 0, "put back to the end": 0, "things put back": 0}
        self.step = 0
        # How long a restore takes, by whose app it is.
        self.takes = {}
        self.refusals = {}
        os.makedirs(f"{self.base}/place")
        os.makedirs(f"{self.base}/tmp")
        self.cloud = Cloud(self.r) if args.late else None
        self.updated = 0
        # Every name given that differs from another in capitals alone.
        self.capitals = set()
        # Every card's script touched in any round.
        self.scripts = set()
        self.devices = [Copy(args, self.base, n) for n in range(len(letters))]
        for n, d in enumerate(self.devices):
            if letters[n] == "o":
                d.args.classpath = args.older
            if n == 0:
                shutil.copytree(home, d.data)
                for own in ("backups/unread", "sync", "ai/remote"):
                    shutil.rmtree(f"{d.data}/{own}", ignore_errors=True)
                if letters[0] == "o" and os.path.exists(f"{d.data}/duel/logged.txt"):
                    # Written by no app of the release before, which would send it.
                    os.remove(f"{d.data}/duel/logged.txt")
                with open(f"{d.data}/ai/feedback.jsonl", "w") as taps:
                    taps.write(json.dumps({"id": "tap-0", "at": T0 - DAY, "target": "crew:made-up/t1/1", "kind": "good", "via": "chat"}) + "\n")
            for folder in (d.place, f"{d.data}/backups", f"{d.data}/sync"):
                os.makedirs(folder, exist_ok=True)
            with open(f"{d.data}/sync/state.json", "w") as kept:
                json.dump({"device": d.ident, "items": {}, "lastSync": 0}, kept)
            for here, _, names in os.walk(d.data):
                for name in names:
                    os.utime(f"{here}/{name}", ns=((T0 - DAY) * 1_000_000,) * 2)

    def say(self, what):
        with open(f"{self.base}/log.txt", "a") as log:
            log.write(what + "\n")

    def fault(self, what):
        self.wrong.append(f"round {self.rounds}: {what}")
        self.say("  WRONG " + what)

    def token(self):
        self.tokens += 1
        return f"tok-{self.tokens}"

    # ---- what is written, and by whom it was known

    def lost(self, path, what):
        """Something that was written is not there. Where two devices wrote in one file and each had sent its own before it saw the
        other's, an app of before B900 was mended takes the later file whole, a guide's book and marks apart: said, and counted by
        itself."""
        guide = path.endswith((".book.json", ".notes.json"))
        # Before B143 was mended the newer device's list of games stood whole where both changed it.
        if BEFORE and path == "prefs/prep.json" or BEFORE and self.crossed and len(self.by.get(path, ())) > 1 and not guide:
            self.unseen.append(f"round {self.rounds}: {what}")
            return self.say("  UNSEEN " + what)
        return self.fault(what)

    def notes(self, d, path, before, after):
        """That `d`, which had `before`, has written `after`: whatever it knew of is written over."""
        self.files.add(path)
        self.by.setdefault(path, set()).add(d.name)
        self.told["edits"] += 1
        was, now = parts(path, before), parts(path, after)
        for ident in set(was) | set(now):
            if was.get(ident) == now.get(ident):
                continue
            item = (path, ident)
            self.wrote.setdefault(item, {was.get(ident)}).add(now.get(ident))
            # A line taken out and written again has no other name: the last word on it is the last one said.
            self.over.setdefault(item, set()).add(was.get(ident))
            self.over[item].discard(now.get(ident))

    def file(self, d, path, held):
        before = d.read(path)
        d.write(path, held, self.now)
        d.book[path] = held
        self.notes(d, path, before, held)
        d.last = (path, None, before, held)

    def tell(self, d, path, what, after, **more):
        before = d.book.get(path)
        d.do(self.now, what, **more)
        d.book[path] = after
        self.notes(d, path, before, after)
        d.last = (path, what, before, after)

    def undoes(self, d):
        """What `d` did last taken back, where nothing has come to it since: exactly what stood before stands again."""
        if d.last is None:
            return
        (path, what, before, after), d.last = d.last, None
        if before is None or after is None:
            return
        if what is None:
            if d.read(path) != after:
                return
            self.file(d, path, before)
        elif d.book.get(path) != after:
            return
        elif what == "deck":
            deck = json.loads(before)
            self.tell(d, path, what, before, id=path[6:-5], name=deck["name"], cards=deck.get("main", []))
        else:
            self.tell(d, path, what, before, text=before)
        d.last = None
        self.told["taken back"] += 1
        self.back.add(path)
        self.say(f"  {d.name} takes back what it did to {path}")

    # ---- what people do

    def any(self):
        kinds = {"learned": 9, "shared": 3, "whole": 4, "new": 3, "gone": 2, "deck": 6, "web": 2, "settings": 1, "prep": 2}
        if self.args.one_name:
            kinds["capitals"] = 5
        kind = self.r.choices(list(kinds), list(kinds.values()))[0]
        return kind, self.r.randrange(10_000)

    def edit(self, d, about, files=False):
        kind, which = about
        # An entry has the time of the clock of the device it is written on.
        r, now, token = self.r, self.now + d.offset, self.token()
        if files and kind in ("deck", "web", "settings", "prep"):
            kind = "learned"
        if kind in ("learned", "shared"):
            among = [KINDS[k] for k in sorted(KINDS) if not any(deck in k for deck in self.gone)] if kind == "learned" else SHARED
            k = among[which % len(among)]
            held = d.read(k.path)
            if held is None:
                return
            if isinstance(k, Notes):
                every = held.decode().split("\n")
                at = [i for i, line in enumerate(every) if line.startswith("- ")]
                if at and r.random() < 0.3:
                    every.pop(r.choice(at))
                    self.file(d, k.path, "\n".join(every).encode())
                else:
                    self.file(d, k.path, held.rstrip(b"\n") + f"\n- [2027-12-29] Made up {token}.\n".encode())
            else:
                doc = k.load(held)
                every = k.of(doc)
                how = r.choice(["add", "change", "change", "remove"]) if k.removes and every else "add"
                pick = which % len(every) if every else 0
                if how == "add":
                    # What there is one of after everything else was taken out is made after the first of all.
                    like = every[0] if every else k.of(k.load(self.like[k.path]))[0]
                    every.append(k.worded(k.named(like, token, now + self.tokens), f"Made up {token}", now))
                elif how == "change":
                    every[pick] = k.worded(every[pick], f"Made up {token}", now)
                else:
                    every.pop(pick)
                self.file(d, k.path, k.save(doc))
            self.say(f"  {d.name} {k.path} {token}")
        elif kind == "whole":
            path = self.whole[which % len(self.whole)]
            if d.read(path) is not None:
                self.file(d, path, rewritten(path, d.read(path), token))
                self.say(f"  {d.name} writes {path} {token}")
        elif kind == "new":
            like, path = fortnight.NEW[which % len(fortnight.NEW)]
            path = path.format(self.tokens + 900_100_000 if "effects" in path else token)
            self.file(d, path, rewritten(path, self.like[like], token))
            self.say(f"  {d.name} makes {path}")
        elif kind == "capitals":
            self.named(d, which, token)
        elif kind == "gone":
            made = [p for p in sorted(d.book) if p in self.whole or "tok-" in p.lower() and not p.startswith(("decks/", "webs/"))]
            path = made[which % len(made)]
            if d.read(path) is not None:
                self.file(d, path, None)
                self.say(f"  {d.name} deletes {path}")
        elif kind == "deck":
            decks = sorted(p for p, held in d.book.items() if p.startswith("decks/") and held is not None)
            how = r.choice(["new", "cards", "cards", "cards", "gone"])
            path = f"decks/{token}.json" if how == "new" else decks[which % len(decks)]
            ident = path[6:-5]
            if ident in self.gone:
                return
            # What is learned goes only with a deck that goes whole (`goes`).
            if how == "gone" and ident not in {deck_id(n) for n in range(LEARNED)}:
                self.tell(d, path, "dropdeck", None, id=ident)
            else:
                deck = {"name": f"Deck {token}", "main": []} if how == "new" else json.loads(d.book[path])
                deck["main"] = deck.get("main", [])[:59] + [CARD + 50_000 + self.tokens]
                self.tell(d, path, "deck", json.dumps(deck), id=ident, name=deck["name"], cards=deck["main"])
            self.say(f"  {d.name} deck {how} {ident} {CARD + 50_000 + self.tokens}")
        elif kind == "web":
            webs = sorted(p for p, held in d.book.items() if p.startswith("webs/") and held is not None)
            how = r.choice(["new", "name", "name", "gone"]) if webs else "new"
            path = f"webs/{token}.json" if how == "new" else webs[which % len(webs)]
            if how == "gone":
                self.tell(d, path, "dropweb", None, id=path[5:-5])
            else:
                web = {"id": token} if how == "new" else json.loads(d.book[path])
                web.update(name=f"Web {token}", updatedAtEpochMs=now)
                self.tell(d, path, "web", json.dumps(web), text=json.dumps(web))
            self.say(f"  {d.name} web {how} {path} {token}")
        elif kind == "settings":
            doc = json.loads(d.book["prefs/neue.json"])
            doc["genesysCap"] = 100 + self.tokens % 900
            self.tell(d, "prefs/neue.json", "settings", json.dumps(doc), text=json.dumps(doc))
            self.say(f"  {d.name} settings {100 + self.tokens % 900}")
        else:
            doc = json.loads(d.book["prefs/prep.json"])
            games = doc["games"]
            if len(games) > 100 and r.random() < 0.3:
                games.pop(which % len(games))
            else:
                games.append(dict(games[0], id=token, note="Made up"))
            self.tell(d, "prefs/prep.json", "prep", json.dumps(doc), text=json.dumps(doc))
            self.say(f"  {d.name} prep {token}")

    def named(self, d, which, token):
        """A World's file given a name that differs from its own in capitals alone, or another written beside it by such a name."""
        like, folder = "world/made-up/files/one.js", "world/made-up/files/"
        there = [p for p in sorted(d.book) if p.startswith(folder + "t") or p.startswith(folder + "T")]
        there = [p for p in there if d.read(p) is not None]
        if len(there) < 3:
            path = f"{folder}{token}.js"
            self.file(d, path, rewritten(path, self.like[like], token))
            return self.say(f"  {d.name} makes {path}")
        path = there[which % len(there)]
        word = path[len(folder):]
        # Never a name that was one before: what another device has by it is another thing.
        free = [f"{folder}{a}{b}{c}{word[3:]}" for a in "tT" for b in "oO" for c in "kK"]
        free = [p for p in free if p not in self.capitals and p not in d.book]
        if not free:
            return
        name = self.r.choice(free)
        self.capitals |= {name, path}
        if d.one_name or self.r.random() < 0.6:
            held = d.read(path)
            os.rename(d.file(path), d.file(name))
            d.stamp(d.file(name), self.now)
            d.book[path], d.book[name] = None, held
            self.notes(d, path, held, None)
            self.notes(d, name, None, held)
            self.told["renamed in capitals"] += 1
            self.say(f"  {d.name} renames {path} to {name}")
        else:
            self.file(d, name, rewritten(name, self.like[like], token))
            self.told["beside one in capitals"] += 1
            self.say(f"  {d.name} makes {name} beside {path} {token}")
        d.last = None

    def goes(self, d, other):
        """A deck deleted with everything kept for it, while `other`, who does not know, may write in some of it."""
        left = [n for n in range(LEARNED) if deck_id(n) not in self.gone]
        if len(left) < 5:
            return
        deck = deck_id(self.r.choice(left))
        path = f"decks/{deck}.json"
        self.tell(d, path, "dropdeck", None, id=deck)
        for each in OF_A_DECK:
            if d.read(each.format(deck)) is not None:
                self.file(d, each.format(deck), None)
        self.gone.add(deck)
        self.told["decks gone whole"] += 1
        self.say(f"  {d.name} deletes {deck} and what is kept for it")
        if self.r.random() < 0.6:
            written = self.r.choice([k for k in kinds_of(deck) if other.read(k.path)])
            held, token = other.read(written.path), self.token()
            if isinstance(written, Notes):
                held = held.rstrip(b"\n") + f"\n- [2027-12-29] Made up {token}.\n".encode()
            else:
                doc = written.load(held)
                every = written.of(doc)
                every.append(written.worded(written.named(every[0], token, self.now + other.offset + self.tokens), f"Made up {token}", self.now + other.offset))
                held = written.save(doc)
            other.write(written.path, held, self.now)
            other.book[written.path] = held
            self.files.add(written.path)
            self.by.setdefault(written.path, set()).add(other.name)
            # It is there as this one left it, whole: nothing of it is asked after but that.
            self.kept.add((written.path, int(token[4:])))
            self.say(f"  {other.name} writes in it: {written.path} {token}")

    # ---- syncs

    def traces(self, d, when):
        if not self.args.trace:
            return
        self.step += 1
        to = f"{self.base}/trace/{self.step:04}-{d.name}-{when}"
        os.makedirs(to)
        for name in ("state.json", "taken.jsonl", "lists.txt", "library.txt"):
            if os.path.exists(f"{d.data}/sync/{name}"):
                shutil.copy(f"{d.data}/sync/{name}", to)
        for name in os.listdir(f"{d.place}/devices") if os.path.isdir(f"{d.place}/devices") else []:
            shutil.copy(f"{d.place}/devices/{name}", f"{to}/list-{name}")

    def syncs(self, some, settling, during=False):
        """`some` of the devices at the same moment. What each came to, by the counts it says."""
        self.now += 1000
        for d in some:
            if self.cloud:
                self.cloud.passes(d, settling)
        for d in some:
            self.traces(d, "before")
        for d in some:
            d.tells(self.now, "sync")
        if len(some) > 1 or self.cloud and not settling:
            self.crossed = True
        if len(some) > 1:
            self.told["at once"] += 1
        if during:
            for d in some:
                time.sleep(self.r.random() * 0.4)
                self.edit(d, self.any(), files=True)
                self.told["during a sync"] += 1
        out = []
        for d in some:
            if d.stops and not settling and self.r.random() < 0.4:
                # What is measured of its syncs says where the middle is.
                took = self.times[d.engine[0]][-20:] or [1.0]
                time.sleep(max(0, self.r.random() * 1.1 * statistics.median(took) - (time.monotonic() - d.began)))
                d.proc.kill()
                d.proc.wait()
                d.start(d.engine, self.now)
                d.last = None
                d.restamped(self.now)
                self.told["killed in a sync"] += 1
                self.say(f"  {d.name} is killed as it syncs")
                self.traces(d, "killed")
                out.append([0] * 5)
                if self.cloud:
                    self.cloud.passes(d, settling)
                continue
            said = d.answer("sync")
            if said is None:
                raise Fault(f"{d.name} ({d.engine}) ended in a sync")
            self.times[d.engine[0]].append(time.monotonic() - d.began)
            d.restamped(self.now)
            self.say(f"  {d.name} syncs {said.get('counts')} {said.get('problem') or ''}")
            self.traces(d, "after")
            if said.get("problem"):
                # What another device said is there has not come yet, or not whole; or another was writing just then.
                if settling:
                    self.fault(f"{d.name} ({d.engine}) could not sync: {said['problem']}")
                self.told["refused for a while"] += 1
            out.append(said.get("counts") or [0] * 5)
            if self.cloud:
                self.cloud.passes(d, settling)
        if not settling:
            for d in some:
                self.looks(d)
        return out

    def looks(self, d):
        """What this device's app holds, for what is changed through the app."""
        d.book = d.holds(self.now)
        for path, held in d.book.items():
            if path.startswith(("decks/", "webs/", "prefs/")):
                d.book[path] = held.decode()

    def settle(self):
        self.now += MINUTE
        # Everything arrives: what each has yet to send, and then what each has yet to get.
        for d in self.devices * 2 if self.cloud else []:
            self.cloud.passes(d, True)
        for _ in range(8):
            told = [self.syncs([d], True)[0] for d in self.devices]
            if not any(sum(counts[:4]) for counts in told):
                break
        else:
            self.fault(f"after eight syncs each there is more to say: {told}")
        for d in self.devices:
            self.looks(d)
        first = self.devices[0]
        for d in self.devices[1:]:
            differ = [p for p in sorted(set(first.book) | set(d.book)) if first.book.get(p) != d.book.get(p)]
            if d.one_name:
                # Of two whose names differ in capitals alone it has one, and the other waits.
                names = [p.lower() for p, held in first.book.items() if held is not None]
                has = {p.lower() for p, held in d.book.items() if held is not None}
                differ = [p for p in differ if d.book.get(p) is not None or names.count(p.lower()) < 2 or p.lower() not in has]
            if differ:
                self.fault(f"not the same on {first.name} and {d.name}: {len(differ)}, {differ[:4]}")

    # ---- what may have become of each thing

    def judged(self, base):
        self.scripts |= {path for path in self.files if path.endswith(".js")}
        now = self.devices[0].book
        kept = {path for path, _ in self.kept}
        for path in sorted((set(base) | set(now)) - self.files):
            if base.get(path) != now.get(path) and not path.startswith(OWN):
                if path.startswith("decks/") and path not in base:
                    continue  # The other version of a deck that two changed.
                if path.startswith("effects/") and path[:-2] in self.scripts:
                    continue  # What the app makes of a card's script, whose words were changed: at once, or as it next looks.
                self.fault(f"{path}, which nobody touched, is {'gone' if path not in now else 'there' if path not in base else 'another'}")
        for path, token in sorted(self.kept):
            if now.get(path) is None or state("", now[path]) != token:
                self.lost(path, f"{path} went with its deck, though another device wrote in it (tok-{token})")
        decks = {state(path, held) for path, held in now.items() if path.startswith("decks/")}
        for path in sorted(self.files - kept):
            there = parts(path, now.get(path))
            for ident in {i for p, i in self.wrote if p == path} | (set(there) if path in KINDS else set()):
                item, holds = (path, ident), there.get(ident)
                name = f"{path}{'' if ident is None else ' ' + str(ident)[:60]}"
                if item not in self.wrote:
                    if parts(path, base.get(path)).get(ident) != holds:
                        self.fault(f"{name}, which nobody touched, is another")
                    continue
                last = self.wrote[item] - self.over.get(item, set())
                if holds not in last:
                    what = "gone" if holds is None else "back" if holds in self.over.get(item, set()) else "from nowhere"
                    # What was gone back to is no change to one who never saw what came after, and went on from it.
                    if path not in self.back:
                        self.lost(path, f"{name} is {what}: {holds}, and what was last said of it {sorted(map(str, last))}")
                elif holds is None and last != {None} and ident is None and path not in self.back:
                    self.lost(path, f"{name} is gone, and {sorted(map(str, last - {None}))} was written by one who did not know")
                if path.startswith("decks/"):
                    lost = [each for each in last if each is not None and each not in decks]
                    if lost and path not in self.back:
                        self.lost(path, f"{name}: the version that ends in {lost} is gone")
            if path in KINDS and now.get(path) is not None:
                lost = [i for i in parts(path, base.get(path)) if i not in there and (path, i) not in self.wrote]
                if lost:
                    self.fault(f"{path} has lost {len(lost)} that nobody touched: {lost[:3]}")

    # ---- a day with a full disk

    def tried(self, d, what):
        """`what` on a full disk: that it is refused is no fault, that the app ends is."""
        try:
            what()
            self.told["done on it"] += 1
            return True
        except (Fault, OSError) as why:
            if isinstance(why, OSError) and why.errno != errno.ENOSPC:
                raise
            if d.proc.poll() is not None:
                raise Fault(f"{d.name} ({d.engine}) ended on a full disk: {why}")
            self.told["refused on it"] += 1
            said = re.sub(r"[0-9a-f]{6,}|\d+", "#", str(why).replace(d.base, ""))[:160]
            self.refusals[said] = self.refusals.get(said, 0) + 1
            self.say(f"  {d.name} could not: {str(why)[:300]}")
            return False

    def looked(self, d, before):
        """What `d` holds after something was refused: what of it was done all the same is known as done."""
        self.looks(d)
        for path in sorted(set(before) | set(d.book)):
            if path.startswith("decks/") and before.get(path) != d.book.get(path):
                self.notes(d, path, before.get(path), d.book.get(path))

    def full_day(self):
        r, others = self.r, [d for d in self.devices if not d.full]
        d = next(d for d in self.devices if d.full)
        left = r.choice([0, 0, 4096, 40_960, 409_600, 2 << 20])
        self.told["days with a full disk"] += 1
        self.say(f"  {d.name}'s disk is full but for {left}")
        d.fills(left)
        d.last, shut = None, False
        for _ in range(r.randint(4, 10)):
            self.now += r.randint(30, 200) * MINUTE
            for _ in range(r.randint(0, 3)):
                self.edit(r.choice(others), self.any())
            if r.random() < 0.6:
                self.syncs(r.sample(others, r.randint(1, len(others))), False)
            if r.random() < 0.3:
                # Something else on it is written, or goes: what is left is never the same for long.
                d.empties()
                d.fills(r.choice([0, 4096, 40_960, 409_600]))
            what = r.random()
            if what < 0.2 or shut:
                if not shut:
                    self.tried(d, lambda: d.do(self.now, "close"))
                    d.proc.kill()
                    d.proc.wait()
                shut = True
                try:
                    d.start("kotlin" if d.engine == "kotlin" else "rust", self.now)
                    self.looks(d)
                    self.told["opened on it"] += 1
                    shut = False
                except (Fault, OSError, TypeError, BrokenPipeError) as why:
                    d.proc.kill()
                    d.proc.wait()
                    self.told["not opened on it"] += 1
                    self.say(f"  {d.name} does not open: {str(why)[:300]}")
            elif what < 0.45:
                about = self.any()
                while about[0] in ("web", "settings", "prep"):
                    about = self.any()
                before = dict(d.book)
                if not self.tried(d, lambda: self.edit(d, about)):
                    self.tried(d, lambda: self.looked(d, before))
            else:
                self.tried(d, lambda: self.syncs([d], False))
                self.tried(d, lambda: self.looks(d))
        d.empties()
        self.say(f"  {d.name} has room again")
        if shut:
            d.start("kotlin" if d.engine == "kotlin" else "rust", self.now)
        d.last = None
        self.looks(d)

    # ---- the whole of it

    def updates(self):
        """The devices on the release before are brought up to the others'. From here on nothing may be lost, whoever wrote it."""
        global BEFORE
        for d, letter in zip(self.devices, self.letters):
            if letter == "o":
                d.close(self.now)
                d.args.classpath = self.args.classpath
                d.start("kotlin", self.now)
        BEFORE, self.updated = False, self.rounds
        self.say("the older app is updated")
        self.settle()

    def play(self, until):
        first = self.devices[0]
        for d in self.devices:
            d.start("kotlin", self.now)
            d.restamped(self.now)
        self.looks(first)
        for n in range(12):
            first.do(self.now, "web", text=json.dumps({"id": f"web-{n}", "name": f"Web {n}", "updatedAtEpochMs": T0 - DAY, "deckIds": [deck_id(n)]}))
        prep = json.loads(first.book["prefs/prep.json"])
        prep["games"] = [dict(prep["games"][0], id=f"game-{n}", note="Made up") for n in range(400)]
        first.do(self.now, "prep", text=json.dumps(prep))
        began = time.monotonic()
        self.settle()
        self.first = time.monotonic() - began
        self.like = {p: v for p, v in first.book.items()}
        self.whole = sorted(p for p, v in self.like.items() if p not in KINDS and not p.startswith(("decks/", "webs/", "prefs/", "ai/brain/", *OWN))
                            and not any(f"/{deck_id(n)}" in p for n in range(LEARNED))
                            and (p.endswith((".md", ".js")) or p.endswith(".json") and leaf(json.loads(v))))
        for d, letter in zip(self.devices, self.letters):
            if letter == "r":
                d.close(self.now)
                d.restamped(self.now)
                d.start("rust", self.now)
                d.restamped(self.now)
        self.settle()
        self.times = {"k": [], "r": []}
        middle = (time.monotonic() + until) / 2
        while time.monotonic() < until:
            if "o" in self.letters and not self.args.stays and not self.updated and time.monotonic() > middle:
                self.updates()
            self.rounds += 1
            wrong = len(self.wrong)
            shutil.rmtree(f"{self.base}/trace", ignore_errors=True)
            self.round()
            if len(self.wrong) > wrong and os.path.isdir(f"{self.base}/trace"):
                os.rename(f"{self.base}/trace", f"{self.base}/trace-{self.rounds}")
        for d in self.devices:
            unread = d.do(self.now, "reads")
            if unread:
                self.fault(f"{d.name} ({d.engine}) does not read {sorted(unread)}")
            d.close(self.now)

    # ---- a backup put back

    def restores(self, d, then):
        """`d` puts back the backup it made when it held `then`. Everybody has agreed on what stands now."""
        r = self.r
        self.fresh()
        base = dict(self.devices[0].book)
        others = [o for o in self.devices if o is not d]
        self.now += 60 * MINUTE
        for _ in range(r.randint(0, 4)):
            self.edit(r.choice(others), self.any())
        if r.random() < 0.3:
            self.syncs([r.choice(others)], False)
        for o in others:
            o.last = None
        d.last = None
        before, letter = dict(d.book), d.engine[0]
        again = r.random() < 0.3
        ways = [r.choice(["end", "close", "close", "kill", "kill"])] + ["end"] * again
        ended = False
        for way in ways:
            self.now += MINUTE
            most = self.takes.get(letter, 4.0)
            # On the way, or within a second of its end.
            after = r.uniform(0, most) if r.random() < 0.6 else most + r.uniform(-0.3, 0.7)
            after = max(after, 0)
            began = time.monotonic()
            if way == "kill":
                d.tells(self.now, "restore")
                time.sleep(after)
                d.proc.kill()
                ended = False
            elif way == "close":
                ended = d.do(self.now, "restore", after=int(after * 1000))["ended"]
            else:
                ended = d.do(self.now, "restore")["ended"]
                self.takes[letter] = time.monotonic() - began
            self.told["put back"] += 1
            self.told["put back to the end"] += ended
            if way != "end":
                d.proc.wait()
                d.start("kotlin" if letter == "k" else "rust", self.now)
            d.restamped(self.now)
            self.say(f"  {d.name} puts its backup back: {way} after {after:.2f} of {most:.2f}, {'ended' if ended else 'not ended'}")
        self.looks(d)
        for path in sorted(set(before) | set(then) | set(d.book)):
            if path.startswith(OWN):
                continue
            is_, was, back = (parts(path, held.get(path)) for held in (d.book, before, then))
            # What the backup does not have stays; a list that is empty in it is had.
            back = was if then.get(path) is None else back
            if ended and is_ != back:
                self.fault(f"{path} is not as in the backup on {d.name} ({d.engine}): {told(is_, back)}")
            elif is_ not in (was, back):
                self.fault(f"{path} is half there on {d.name} ({d.engine}): {told(is_, was)}, {told(is_, back)}")
            if is_ != was or d.book.get(path) != before.get(path):
                self.told["things put back"] += 1
                # What others made of it meanwhile meets an older one, whose own times are older.
                if path in self.files:
                    self.back.add(path)
                self.notes(d, path, before.get(path), d.book.get(path))
        for _ in range(r.randint(0, 3)):
            self.now += MINUTE
            self.edit(r.choice(self.devices), self.any())
        self.settle()
        self.judged(base)

    def fresh(self):
        self.wrote, self.over, self.files, self.kept, self.by, self.crossed, self.back = {}, {}, set(), set(), {}, False, set()

    def round(self):
        r = self.r
        self.say(f"round {self.rounds}")
        base = dict(self.devices[0].book)
        self.fresh()
        keeps = None
        if self.args.restore and self.rounds % 2:
            keeps = r.choice([d for d in self.devices if d.args.classpath == self.args.classpath])
            keeps.do(self.now, "backup")
            then = dict(keeps.book)
        about = [self.any() for _ in range(3)]
        if r.random() < 0.3:
            self.now += MINUTE
            self.goes(*r.sample(self.devices, 2))
        for _ in range(r.randint(3, 25)):
            self.now += r.randint(1, 90) * MINUTE
            what = r.random()
            if what < 0.08:
                self.undoes(r.choice(self.devices))
            elif what < 0.85:
                self.edit(r.choice(self.devices), r.choice(about) if r.random() < 0.6 else self.any())
            else:
                some = self.devices if what < 0.95 else [r.choice(self.devices)]
                self.syncs(some, False, during=r.random() < 0.4)
        if self.args.full and self.rounds % 2:
            self.full_day()
        self.settle()
        self.judged(base)
        if keeps:
            self.restores(keeps, then)


def told(one, other):
    """How two differ, in a few words."""
    return [(str(k)[:40], one.get(k), other.get(k)) for k in sorted(set(one) | set(other), key=str) if one.get(k) != other.get(k)][:3]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("folder")
    for name in ("--home", "--classpath", "--rust", "--cut"):
        p.add_argument(name, required=True)
    p.add_argument("--devices", default="rk,kk,rkr")
    p.add_argument("--minutes", type=float, default=60)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--late", action="store_true")
    p.add_argument("--before", action="store_true", help="the Kotlin app of --classpath is one of before B900 was mended")
    p.add_argument("--older", help="the class path of a Kotlin app of before B900 was mended, for a device that is an o")
    p.add_argument("--one-name", type=int, default=0, help="the device, from 2, whose disk has one file for two names that differ in capitals")
    p.add_argument("--full", type=int, default=0, help="the device, from 1, whose disk is full for a day in every other round")
    p.add_argument("--full-place", action="store_true", help="its copy of the synced folder lies on that disk too")
    p.add_argument("--restore", action="store_true", help="a device puts a backup back after every other round, and is closed or killed on the way")
    p.add_argument("--stays", action="store_true", help="an o is never brought up to the others', and nothing is counted apart for it")
    p.add_argument("--clock", default="", help="a device's number and how many minutes its clock is ahead: 1:300,3:-1500")
    p.add_argument("--stops", type=int, default=0, help="the device, from 1, that is killed in the middle of some of its syncs")
    p.add_argument("--trace", action="store_true", help="what was agreed and listed around each sync is kept, for each round that went wrong")
    args = p.parse_args()
    if args.full_place and not (args.full and args.late):
        p.error("--full-place wants --full and --late")
    if "o" in args.devices and not args.older:
        p.error("an o wants --older")
    args.folder = os.path.realpath(args.folder)
    home = f"{args.folder}/a-year"
    if not os.path.exists(home):
        subprocess.run([sys.executable, f"{HERE}/year.py", args.home, f"{home}-alone"], check=True)
        filled(args.home, f"{home}-alone", home)
    size = sum(os.path.getsize(f"{here}/{name}") for here, _, names in os.walk(home) for name in names)
    print(f"a year is {sum(len(names) for _, _, names in os.walk(home))} files and {size >> 20} MB", flush=True)
    every = args.devices.split(",")
    wrong = 0
    for letters in every:
        global BEFORE
        BEFORE = args.before and "k" in letters or "o" in letters and not args.stays
        play = Years(args, home, letters, args.seed)
        try:
            play.play(time.monotonic() + args.minutes * 60 / len(every))
        except Fault as why:
            play.fault(str(why))
        finally:
            for d in play.devices:
                if d.proc and d.proc.poll() is None:
                    d.proc.kill()
                    d.proc.wait()
                if d.one_name:
                    subprocess.run(["fusermount", "-u", d.data], check=False)
                if d.full:
                    subprocess.run(["umount", d.disk], check=False)
        # Two of Kotlin's are the measure: what goes wrong there too is Kotlin's.
        wrong += len(play.wrong) if "r" in letters or "o" in letters else 0
        told = ", ".join(f"{n} {what}" for what, n in play.told.items())
        print(f"{letters}: {play.rounds} rounds{f' (updated after {play.updated})' if play.updated else ''}, {len(play.wrong)} wrong, {len(play.unseen)} lost unseen; {told}" + (f", {play.cloud.short} cut short" if play.cloud else ""))
        for said, n in sorted(play.refusals.items(), key=lambda one: -one[1])[:12]:
            print(f"    refused {n} times: {said}")
        for engine, took in play.times.items():
            if took:
                print(f"    {'Kotlin' if engine == 'k' else 'Rust'}: {len(took)} syncs, {statistics.median(took):.2f} s each and {max(took):.2f} at the most")
        for what in play.wrong[:20] + play.unseen[:5]:
            print("   ", what[:400], flush=True)
    sys.exit(1 if wrong else 0)


if __name__ == "__main__":
    main()
