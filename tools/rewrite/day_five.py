#!/usr/bin/env python3
"""Day 5 of the week (docs/release/kais-week.md): the PC on the Rust app meets a tablet and a phone on the old one, over one synced folder.

    day_five.py <folder> --home <a folder Kotlin wrote> --classpath <file> --rust <test program> --cut <librename-cut.so>
                [--days 1-10] [--rounds 8] [--cuts] [--carried] [--weeks 1-20]

What each of these is, and how it is made, is fortnight.sh's; to have the old app as a release is, its classpath and its folder are made in
a checkout of that release. Everything in it is made up.

First the days before and day 5 are lived as the page has them, line by line, and then an afternoon with the phone off. After every sync
it is said which of the day's things came to whom, so that what comes late is seen. Then come days from a seed, in which all three edit, sync at the
very same moment, go away and come back. After each, what the three hold is held against each other as in the fortnight (fortnight.py).

With --weeks the whole week is played from a seed instead, in every order the page lets the devices move: the PC on the new app, back on the old
one and on the new one again; day 5; the tablet; the phone; and at each point between, or after the last, the PC back on the old app and
forward again, as its "way back today" has it. The tablet and the phone never go back. All three are used between two steps, sync in turn or at the
same moment, and one may be off; with --cuts a sync is ended by force in the middle. After every step in which the PC syncs all of them have
to hold the same, each has to read every document that the others wrote, and each thing has to be what was last made of it (week_ledger.py).
What an app changes by itself as it opens over the other's folder is held too. At the end of each week one thing of every kind is changed on one
device, they meet, and then each of them is lost by hand, one at a time: every loss has to be found.

What it does not show: the new app's start makes its own copy of the data here as it does in the app, but not with the window's words; no Android,
no Google Drive, and no *Put back*."""
import argparse
import collections
import concurrent.futures
import hashlib
import json
import os
import random
import re
import shutil
import sqlite3
import sys

import fortnight as f
import week_ledger

MINUTE = f.MINUTE
GUIDE = f"ai/guides/{f.DECK}"
NOT_YET = "A file another device sent is missing from the store."  # The list came before what it speaks of: the next sync has it.
to_the_byte = f.holds
FILES = {"a seminar": f"ai/seminars/{f.DECK}/one.json", "a talk": "ai/sessions/made-up.json", "a replay": "duel/replays/duel-one.json", "a rubric": f"shootout/{f.DECK}/alone.rubric.md",
         "a World's file": "world/made-up/files/one.js", "an effect": f"effects/{f.CARD}.js", "a presentation": "present/made-up.json", "a combo": "duel/combos/example-lanterns.json"}
# What each week has one of changed at its end, and some of in between.
MORE = ["groups", "siding", "extra", "side", "drill", "event", "practice", "web", "foil", "format", "pin", *FILES, *(kind.path for kind in f.ENTRIES)]


# What an app writes as it opens or runs, and no more: its locks, its log, its own notes of a sync (a folder's `.agreed` too), the copy it makes before its first
# start, and what a folder's own workings are.
ITS_OWN = re.compile(r"^(neue\.(lock|open)|logs/|backups/|sync/|updates/|cli-run/|fxcache/|crashes/|ai/run/|ai/cache/|operator/(alive\.json|quit|log\.jsonl)$|(.*/)?\.agreed$|.*\.db-(wal|shm|journal)$)")


def whole(data):
    """A device's folder: each file, and of the library each row."""
    out = {}
    for here, _, files in os.walk(data):
        for name in files:
            at = f"{here}/{name}"
            path = os.path.relpath(at, data)
            if not path.startswith("kai_master_tool.db"):
                with open(at, "rb") as file:
                    held = file.read()
                # A log goes on, so what it was has to begin what it is.
                out[path] = held if path.endswith(".jsonl") else hashlib.sha256(held).hexdigest()
    library = sqlite3.connect(f"file:{data}/kai_master_tool.db?mode=ro", uri=True, timeout=30)
    try:
        for row in library.execute("SELECT * FROM deckEntity"):
            out[f"library: the deck {row[0]}"] = repr(row)
        for key, value in library.execute("SELECT prefKey, prefValue FROM preferenceEntity"):
            doc = json.loads(value) if value.startswith("{") else value
            for name, one in doc.items() if isinstance(doc, dict) else [("", doc)]:
                for inner, this in one.items() if isinstance(one, dict) and name in ("ai", "sync", "operator", "world", "lounge", "start") else [("", one)]:
                    out[f"library: {key} {name}{'.' + inner if inner else ''}"] = json.dumps(this, sort_keys=True)
        out["library: cards"] = str(library.execute("SELECT count(*), total(id) FROM cardEntity").fetchone())
    finally:
        library.close()
    return out


def changed(was, now, seen):
    """What is otherwise and is not an app's own; `seen` counts what is, by its folder."""
    for what in sorted({*was, *now}):
        if was.get(what) == now.get(what):
            continue
        # What it may write it may not take away, where that is a backup or what a sync kept aside.
        if ITS_OWN.match(what) and not (what not in now and what.startswith(("backups/", "sync/kept/"))):
            seen["/".join(what.split("/")[:2]) if what.startswith("ai/") else what.split("/")[0]] += 1
        else:
            yield f"{what} {'is gone' if what not in now else 'is new' if what not in was else 'is another'}: {str(was.get(what, ''))[:90]} became {str(now.get(what, ''))[:90]}"


def without(holds, item, was, how):
    """`holds` with `item` lost: gone, with other words, or its file as `was`."""
    path, key = item
    out = dict(holds)
    if how == "as it was" and was is not None and not path.startswith("prefs/"):
        out[path] = was
        return out
    held = out[path]
    if path.startswith(("decks/", "webs/")) or key in ("file", "the rest") or not (path.startswith("prefs/") or path == f.MARKS or path in f.BY_PATH):
        if how == "gone":
            del out[path]
        elif path.startswith(("decks/", "webs/")):
            out[path] = json.dumps(dict(json.loads(held), name="Other words")).encode()
        elif path.endswith(".json"):
            doc = json.loads(held)
            out[path] = json.dumps([*doc, "other words"] if isinstance(doc, list) else dict(doc, other="words")).encode()
        else:
            out[path] = held + b"\nother words"
        return out
    if f.is_note(path):
        out[path] = held.replace(key.encode(), b"- other words" if how != "gone" else b"")
        return out
    if path == f.MARKS:
        side, _, one = key.partition(":")
        doc = json.loads(held)
        doc[side].remove(one)
        out[path] = json.dumps(doc).encode()
        return out
    if path in f.BY_PATH:
        kind = f.BY_PATH[path]
        doc = kind.load(held)
        all_ = kind.of(doc)
        at = next(n for n, one in enumerate(all_) if f"#{kind.ident(one)}" == key)
        if how == "gone":
            del all_[at]
        else:
            all_[at] = kind.worded(all_[at], "other words", 1)
        out[path] = kind.save(doc)
        return out
    doc = json.loads(held)
    was = json.loads(was) if was is not None else {}
    if "#" in key:
        name, _, ident = key.partition("#")
        before = next((one for one in was.get(name, []) if one["id"] == ident), None)
        doc[name] = [one for one in doc[name] if one["id"] != ident] + ([] if how == "gone" else [before or dict(next(one for one in doc[name] if one["id"] == ident), other="words")])
    else:
        name, _, inner = key.partition(".")
        at, name, was = (doc[name], inner, was.get(name, {})) if inner else (doc, name, was)
        if how == "gone":
            del at[name]
        else:
            at[name] = was.get(name, "other words")
    out[path] = json.dumps(doc).encode()
    return out


def full(doc):
    """A document without what stands for nothing, at any depth: a merge writes it out or leaves it out."""
    if isinstance(doc, dict):
        return {k: v for k, v in ((k, full(v)) for k, v in doc.items()) if v not in (None, [], "", {}, 0, False)}
    return [full(v) for v in doc] if isinstance(doc, list) else doc


def holds(path, now, wrote):
    """As the fortnight's, but that a document merged and written anew is the document it was."""
    if to_the_byte(path, now, wrote):
        return True
    return path.startswith("shootout/") and path.endswith(".json") and isinstance(wrote, bytes) and full(dict(json.loads(now), version=0)) == full(dict(json.loads(wrote), version=0))


f.holds = holds


class Three(f.Play):
    """Three devices in one place: the PC, switched when told to, the tablet and the phone."""

    def __init__(self, args, seed, pair):
        super().__init__(args, seed, pair)
        phone = f.Device(args, self.base, "Phone", "dcccccccccccc")
        os.makedirs(f"{phone.data}/backups")
        os.makedirs(f"{phone.data}/sync")
        with open(f"{phone.data}/sync/state.json", "w") as state:
            json.dump({"device": phone.ident, "items": {}, "lastSync": 0}, state)
        self.devices.append(phone)
        self.waits = 0
        self.meeting = False
        self.ledger, self.planted, self.page = None, collections.Counter(), None
        self.step, self.away, self.returned, self.told_to, self.more_of = 0, {}, collections.Counter(), {}, {}
        self.opened, self.told_of = collections.Counter(), []
        if args.carried:
            for d in self.devices:
                d.place = f"{self.base}/place-{d.name}"
                os.makedirs(d.place)
        self.pool = concurrent.futures.ThreadPoolExecutor(3)
        self.syncs = 0

    def begin(self):
        for d in self.devices:
            d.start("kotlin", self.now)
            d.restamped(self.now)
        desk = self.devices[0]
        self.like = dict(desk.holds(self.now))
        self.whole = sorted(p for p, v in self.like.items() if p not in f.BY_PATH and p != f.MARKS and not p.startswith(("decks/", "webs/", "prefs/"))
                            and (p.endswith((".md", ".js")) or p.endswith(".json") and f.leaf(json.loads(v))))

    def carry(self, share):
        """The folder's own program brings each device's copy what the others' have, or a `share` of it for now, in no order: a list of
        what a device holds may be there before what it speaks of."""
        if not self.args.carried:
            return
        news = []
        for one in self.devices:
            for kind in ("devices", "blobs"):
                at = f"{one.place}/NeueMasterTool/{kind}"
                for name in sorted(os.listdir(at)) if os.path.isdir(at) else []:
                    if name.startswith(".") or kind == "devices" and name != f"{one.ident}.json":
                        continue
                    with open(f"{at}/{name}", "rb") as file:
                        held = file.read()
                    for other in self.devices:
                        to = f"{other.place}/NeueMasterTool/{kind}/{name}"
                        if other is not one and not (os.path.exists(to) and (kind == "blobs" or open(to, "rb").read() == held)):
                            news.append((to, held))
        for to, held in news:
            if self.chance.random() < share:
                os.makedirs(os.path.dirname(to), exist_ok=True)
                with open(f"{to}.tmp", "wb") as file:
                    file.write(held)
                os.replace(f"{to}.tmp", to)

    def noted(self, d):
        """On the page, what was done on a device since it was last looked at."""
        if self.page is not None:
            now = d.holds(self.now)
            since = d.wrote[self.told_to.get(d.name, 0):] if len(d.wrote) >= self.told_to.get(d.name, 0) else d.wrote
            self.persons(d, self.page[d.name], now, self.means(since, []))
            self.looked(d, now)

    def looked(self, d, now=None):
        if self.page is not None:
            self.page[d.name] = now or d.holds(self.now)
            self.told_to[d.name] = len(d.wrote)

    def persons(self, d, before, after, meant):
        """What a person did on a device is theirs, and nothing else may have changed with it."""
        for path, key in self.ledger.wrote(d.name, before, after, meant)[1]:
            was, now = self.ledger.flat(before).get((path, key)), self.ledger.flat(after).get((path, key))
            self.fault(f"{d.name} ({d.engine}): {path} {key[:60]} changed while a person did something else: {str(was)[:120]} became {str(now)[:120]}")

    def means(self, wrote, said):
        """What an edit may change, by what it wrote and what it said of itself: a path's things, and how many of them."""
        some, parts_of, keys = collections.Counter(path for path, _ in wrote if path != f.GAMES), {}, {}
        for path, held in wrote:
            if path == f.GAMES:
                keys.setdefault("prefs/prep.json", set()).add(f"games#{held}")
            elif path.startswith("decks/") and held is not None:
                parts_of.setdefault(path, set()).update(held if path in self.more_of else {"name", "main"})
            elif path.startswith("webs/") and held is not None:
                parts_of.setdefault(path, set()).update({"id", "name", *self.more_of.get(path, ())})
        for path, names in self.more_of.items():
            parts_of.setdefault(path, set()).update(names) if path.startswith(("decks/", "webs/")) else keys.setdefault(path, set()).update(names)
        for line in said:
            if " settings " in line:
                keys.setdefault("prefs/neue.json", set()).add(line.rsplit(" ", 1)[1])
            elif " plays the " in line:
                keys.setdefault("prefs/format.json", set()).add("format")

        def meant(path, changes):
            if path in keys:
                return {key for key in changes if any(key == one or key.startswith((f"{one}.", f"{one}#")) for one in keys[path])}
            if path not in some:
                return set()
            if path in parts_of:
                # A deck that was not there, or is gone, is that altogether.
                return {key for key, (was, now) in changes.items() if None in (was, now) or week_ledger.fields(was, now) <= parts_of[path]}
            gone = all(now is None for _, now in changes.values()) or all(was is None for was, _ in changes.values())
            return set(changes) if gone or len(changes) <= some[path] or not (path in f.BY_PATH or path == f.MARKS) else set()
        return meant

    def on_the_way(self, d, before, after):
        """What a sync took from a device that nobody had taken out: told once they meet, and counted where it comes back before."""
        was, now = self.ledger.flat(before), self.ledger.flat(after)
        for item in was:
            if item not in now and (d.name, item) not in self.away and not any(one.now is None for one in self.ledger.writes.get(item, [])):
                self.away[(d.name, item)] = self.step
                self.say(f"  {d.name} has {item[0]} {item[1][:60]} no more")
        for who, item in [key for key in self.away if key[0] == d.name]:
            if item in now:
                self.returned[self.step - self.away.pop((who, item))] += 1
                self.say(f"  {d.name} has {item[0]} {item[1][:60]} again")

    def sync(self, d, cut=None):
        self.noted(d)
        wrong = len(self.wrong)
        before = d.holds(self.now) if self.ledger else None
        self.step += 1
        said = super().sync(d, cut)
        if self.args.carried and not self.meeting and len(self.wrong) > wrong and NOT_YET in self.wrong[-1]:
            self.wrong.pop()
            self.waits += 1
            if self.ledger:
                self.ledger.ended = True
        self.carry(1)
        if self.ledger:
            self.ledger.synced([d.name])
            after = d.holds(self.now)
            self.on_the_way(d, before, after)
            self.looked(d, after)
        return said

    def together(self, devices=None):
        """All of them at one moment, each in its own program: what each counted."""
        self.now += 1000
        devices = devices or self.devices
        now = self.now
        for d in devices:
            self.noted(d)
        before = [d.holds(self.now) for d in devices] if self.ledger else []
        self.step += 1
        said = list(self.pool.map(lambda d: d.do(now, "sync"), devices))
        for d, one in zip(devices, said):
            d.restamped(now)
            self.syncs += 1
            self.say(f"  {d.name} syncs with the others at once {one.get('counts')} {one.get('problem') or ''}")
            if one.get("problem") and self.args.carried and not self.meeting and one["problem"].startswith(NOT_YET):
                self.waits += 1
                if self.ledger:
                    self.ledger.ended = True
            elif one.get("problem"):
                self.fault(f"{d.name} ({d.engine}) could not sync: {one['problem']}")
        self.carry(self.chance.choice([0.3, 0.7, 1]))
        if self.ledger:
            self.ledger.synced([d.name for d in devices])
            for d, was in zip(devices, before):
                after = d.holds(self.now)
                self.on_the_way(d, was, after)
                self.looked(d, after)
        return [one.get("counts") or [0] * 5 for one in said]

    def meet(self, at_once):
        """Syncs until nobody has more to say; how many turns that took."""
        self.meeting = True
        for turn in range(1, 9):
            self.now += MINUTE
            self.carry(1)
            if at_once and turn == 1:
                counts = self.together()
            else:
                order = list(self.devices)
                self.r.shuffle(order)
                counts = []
                for d in order:
                    self.now += MINUTE
                    counts.append(self.sync(d) or [0] * 5)
            all_ = [d.holds(self.now) for d in self.devices]
            # Two of the old app send the same settings to each other in another order without an end (B807).
            if not any(sum(c[:4]) for c in counts) or turn > 2 and not self.apart(all_):
                break
        else:
            self.fault("they do not come to an end")
        differ = self.apart(all_)
        if differ:
            self.fault(f"not the same on all three: {differ[:5]}")
        self.kept(all_[0])
        self.meeting = False
        return turn, all_

    @staticmethod
    def apart(all_):
        out = []
        for path in sorted(set().union(*all_)):
            held = [one.get(path) for one in all_]
            same = all(h == held[0] for h in held)
            if not same and path.startswith("prefs/") and None not in held:
                same = all(json.loads(h) == json.loads(held[0]) for h in held)
            if not same:
                out.append(path)
        return out

    def end(self):
        for d in self.devices:
            unread = d.do(self.now, "reads")
            if unread:
                self.fault(f"{d.name} ({d.engine}) does not read {sorted(unread)}")
            d.close(self.now)

    # ---- the days as the page has them

    def deck(self, d, ident, name, cards):
        d.do(self.now, "deck", id=ident, name=name, cards=[f.CARD + c for c in cards])

    def there(self, d):
        """Which of the day's things a device has."""
        held = d.holds(self.now)
        return {what for what, asks in self.things.items() if asks(held)}

    def told(self, line):
        """Who has what, after a line of the page."""
        self.say(line)
        has = [self.there(d) for d in self.devices]
        for what in self.things:
            who = [d.name for d, mine in zip(self.devices, has) if what in mine]
            if self.who.get(what) != who:
                self.who[what] = who
                self.story.append((line, what, who))
        return has

    def live(self):
        pc, tablet, phone = self.devices
        self.who, self.story, self.things = {}, [], {}
        self.begin()

        def deck(ident, cards):
            want = [f.CARD + c for c in cards]
            return lambda held: f"decks/{ident}.json" in held and json.loads(held[f"decks/{ident}.json"]).get("main", []) == want

        def words(path, token):
            return lambda held: token.encode() in (held.get(path) or b"")

        def names(held):
            return [json.loads(v)["name"] for p, v in held.items() if p.startswith("decks/")]

        # The evening before: the tablet, the phone, and the PC last; then what the PC has comes to them.
        for ident, name in (("d-moss", "Moss"), ("d-reed", "Reed"), ("d-clay", "Clay")):
            self.deck(pc, ident, name, [1, 1, 2])
        for d in (tablet, phone, pc, tablet, phone, pc):
            self.now += MINUTE
            self.sync(d)
        self.told("the evening before")
        self.ledger = week_ledger.Ledger(pc.holds(self.now))
        self.page = {d.name: d.holds(self.now) for d in self.devices}

        # Day 1 and day 2: switched, back, and switched again; nothing is synced on the PC.
        self.again(pc, "rust")
        self.now += f.DAY
        self.deck(pc, "d-week-one", "Week one", [3])
        self.deck(pc, "d-week-two", "Week two", [4])
        self.deck(pc, "d-week-one", "Week one", [3, 5])
        pc.do(self.now, "dropdeck", id="d-week-two")
        self.things["Week one"] = deck("d-week-one", [3, 5])
        self.things["Week two"] = lambda held: "Week two" in names(held)
        self.again(pc, "rust")
        self.now += f.DAY
        self.again(pc, "kotlin")
        self.again(pc, "rust")
        self.told("day 2")

        # Days 3 and 4: the PC is used, and so are the other two, which sync with each other.
        self.now += f.DAY
        self.note(pc, "ai/MEMORY.md", "pc-memory")
        self.deck(pc, "d-moss", "Moss", [1, 1, 2, 6])
        self.things["Moss as the PC has it"] = deck("d-moss", [1, 1, 2, 6])
        self.things["the PC's memory"] = words("ai/MEMORY.md", "pc-memory")
        self.game(phone, "phone-game")
        self.things["the phone's game"] = words("prefs/prep.json", "phone-game")
        self.note(tablet, f"{GUIDE}.md", "tablet-guide")
        self.things["the tablet's guide note"] = words(f"{GUIDE}.md", "tablet-guide")
        for d in (tablet, phone, tablet):
            self.now += MINUTE
            self.sync(d)
        self.told("day 4, the tablet and the phone by themselves")

        # Day 5, line by line.
        self.now += f.DAY
        for n, d in ((1, pc), (2, tablet), (2, phone)):
            self.now += MINUTE
            self.sync(d)
            has = self.told(f"day 5, line {n}: {d.name} syncs")
        for d, mine in zip(self.devices, has):
            if not {"Week one", "Moss as the PC has it"} <= mine or "Week two" in mine:
                self.fault(f"line 3: {d.name} has not the PC's decks, but {sorted(mine)}")
        twice = [n for d in self.devices for n in names(d.holds(self.now)) if "(from " in n]
        if twice:
            self.fault(f"line 4: {twice} though only the PC changed decks")
        if len({tuple(sorted(names(d.holds(self.now)))) for d in self.devices}) > 1:
            self.fault("line 3: not the same decks everywhere")
        self.deck(tablet, "d-week-one", "Week one", [3, 5, 7])
        self.things["Week one as the tablet changed it"] = deck("d-week-one", [3, 5, 7])
        del self.things["Week one"]
        for d in (tablet, pc):
            self.now += MINUTE
            self.sync(d)
            has = self.told(f"day 5, line 5: {d.name} syncs")
        if "Week one as the tablet changed it" not in has[0]:
            self.fault("line 5: the change is not on the PC")

        # The rest of the day. One deck on two of them, a note, a game; and all three at one moment.
        self.now += 60 * MINUTE
        self.deck(pc, "d-reed", "Reed", [1, 1, 2, 8])
        self.now += MINUTE
        self.deck(tablet, "d-reed", "Reed", [1, 1, 2, 9])
        self.mark(tablet, "tablet-mark")
        self.game(phone, "noon-game")
        self.things["Reed as the PC has it"] = lambda held: any(json.loads(v).get("main") == [f.CARD + c for c in (1, 1, 2, 8)] for p, v in held.items() if p.startswith("decks/"))
        self.things["Reed as the tablet has it"] = lambda held: any(json.loads(v).get("main") == [f.CARD + c for c in (1, 1, 2, 9)] for p, v in held.items() if p.startswith("decks/"))
        self.things["the tablet's mark in the guide"] = words(f"{GUIDE}.notes.json", "tablet-mark")
        self.things["the noon game"] = words("prefs/prep.json", "noon-game")
        self.together()
        self.told("noon: all three at once")
        for _ in range(2):
            self.now += 3 * MINUTE
            self.together()
            self.told("three minutes later: all three at once")

        # The phone is off for the afternoon, with a game and a deck that it has not sent.
        self.game(phone, "bus-game")
        self.deck(phone, "d-clay", "Clay", [1, 1, 2, 10])
        self.noted(phone)
        phone.close(self.now)
        phone.restamped(self.now)
        self.things["the game logged on the way"] = words("prefs/prep.json", "bus-game")
        self.things["Clay as the phone has it"] = deck("d-clay", [1, 1, 2, 10])
        self.now += 60 * MINUTE
        pc.do(self.now, "dropdeck", id="d-moss")
        pc.do(self.now, "dropdeck", id="d-clay")
        # Line 4: of the two kept, the one that is not wanted goes.
        for path, held in pc.holds(self.now).items():
            if path.startswith("decks/") and json.loads(held)["name"].startswith("Reed (from"):
                pc.do(self.now, "dropdeck", id=path[6:-5])
        del self.things["Reed as the PC has it"], self.who["Reed as the PC has it"]
        self.things["the copy of Reed, deleted on the PC"] = lambda held: any(name.startswith("Reed (from") for name in names(held))
        self.things["Moss, deleted on the PC"] = lambda held: "Moss" in names(held)
        self.crew(pc, "crew-end")
        self.things["the crew's end"] = lambda held: "ai/crewhistory/made-up/crew-end.json" in held
        self.game(tablet, "tablet-game")
        self.things["the tablet's game"] = words("prefs/prep.json", "tablet-game")
        for _ in range(2):
            self.now += 3 * MINUTE
            two = [pc, tablet]
            now = self.now = self.now + 1000
            for d in two:
                self.noted(d)
            for d, one in zip(two, list(self.pool.map(lambda d: d.do(now, "sync"), two))):
                d.restamped(now)
                self.looked(d)
                self.say(f"  {d.name} syncs, the phone off {one.get('counts')} {one.get('problem') or ''}")
            self.ledger.synced([d.name for d in two])
            self.say("the afternoon")
        self.now += 180 * MINUTE
        phone.start("kotlin", self.now)
        phone.restamped(self.now)
        self.told("the phone is on again")
        for _ in range(3):
            self.now += 3 * MINUTE
            self.together()
            self.told("the evening: all three at once")
        turn, all_ = self.meet(False)
        self.judged_now("the page", all_)
        self.page = None
        self.told(f"by turns until nobody has more to say ({turn})")
        want = {"Moss, deleted on the PC": 0, "Week two": 0, "Moss as the PC has it": 0, "the copy of Reed, deleted on the PC": 0}
        for what, who in self.who.items():
            if len(who) != want.get(what, 3):
                self.fault(f"{what} is on {who or 'none'} in the end")
        print("the decks in the end:", ", ".join(sorted(names(all_[0]))))
        games = [g["id"] for g in json.loads(all_[0]["prefs/prep.json"]).get("games", [])]
        for what, count in collections.Counter(games).items():
            if count > 1:
                self.fault(f"the game {what} stands {count} times")
        listed = sorted(names(all_[0]))
        for what, count in collections.Counter(listed).items():
            if count > 1:
                self.fault(f"{what} stands {count} times among the decks")
        self.end()
        return self

    def note(self, d, path, token):
        held = d.read(path) or b""
        d.write(path, held.rstrip(b"\n") + f"\n- [2027-12-29] Made up {token}.\n".encode(), self.now)
        self.say(f"  {d.name} notes {token} in {path}")

    def mark(self, d, token):
        kind = f.BY_PATH[f"{GUIDE}.notes.json"]
        doc = kind.load(d.read(kind.path))
        doc["marks"].append(kind.worded(kind.named(doc["marks"][0], token, self.now), f"Made up {token}", self.now))
        d.write(kind.path, kind.save(doc), self.now)
        self.say(f"  {d.name} marks {token}")

    def crew(self, d, run):
        doc = json.loads(d.read("ai/crewhistory/made-up/one.json"))
        d.write(f"ai/crewhistory/made-up/{run}.json", json.dumps(doc).encode(), self.now)
        self.say(f"  a crew ends on {d.name}")

    # ---- a deck changed on two that settle it in the same moment, and what the person then does with the two

    def copies(self):
        pc, tablet, _ = self.devices
        self.begin()
        self.meet(False)
        self.again(pc, "rust")
        for n, (who, what) in enumerate((w, h) for w in (pc, tablet) for h in ("changes the copy", "deletes the copy", "deletes the deck")):
            ident = f"d-{n}"
            self.deck(pc, ident, f"Deck {n}", [1])
            self.meet(False)
            self.now += MINUTE
            self.deck(pc, ident, f"Deck {n}", [1, 2])
            self.now += MINUTE
            self.deck(tablet, ident, f"Deck {n}", [1, 3])
            # Each sends its own not knowing of the other's, and then both settle it.
            for turn in range(4):
                self.now += MINUTE
                self.together([pc, tablet])
                self.carry(1)
                if turn and any(json.loads(v)["name"].startswith(f"Deck {n} (from") for p, v in who.holds(self.now).items() if p.startswith("decks/")):
                    break
            held = {p: json.loads(v)["name"] for p, v in who.holds(self.now).items() if p.startswith("decks/")}
            copy = [p for p, name in held.items() if name.startswith(f"Deck {n} (from")]
            if len(copy) != 1:
                self.fault(f"{who.name} has {len(copy)} copies of Deck {n}")
                continue
            self.now += MINUTE
            if what == "changes the copy":
                self.deck(who, copy[0][6:-5], held[copy[0]], [1, 9])
            else:
                who.do(self.now, "dropdeck", id=copy[0][6:-5] if what == "deletes the copy" else ident)
            _, all_ = self.meet(True)
            decks = [json.loads(v) for p, v in all_[0].items() if p.startswith("decks/")]
            decks = sorted(f"{d['name']} {[c - f.CARD for c in d['main']]}" for d in decks if d["name"].startswith(f"Deck {n}"))
            print(f"    {who.name} ({who.engine}) {what}: {'; '.join(decks)}")
        self.end()
        return self

    # ---- days from a seed

    def play(self):
        self.begin()
        self.meet(False)
        self.again(self.devices[0], "rust")
        turns = []
        for n in range(self.args.rounds):
            self.say(f"day {n}")
            off = self.r.choice(self.devices) if self.r.random() < 0.4 else None
            if off:
                self.say(f"  {off.name} is off after what it did")
            self.about = self.any()
            for d in self.devices:
                self.now += self.r.randint(1, 30) * MINUTE
                for _ in range(self.r.randint(1, 3)):
                    self.edit(d)
            for _ in range(self.r.randint(1, 3)):
                on = [d for d in self.devices if d is not off]
                for d in on:
                    self.now += self.r.randint(1, 30) * MINUTE
                    if self.r.random() < 0.6:
                        self.edit(d)
                if self.args.cuts and self.r.random() < 0.4:
                    self.sync(self.r.choice(on), self.r.randint(1, 5))
                self.together(on)
            self.now += self.r.randint(1, 600) * MINUTE
            turns.append(self.meet(True)[0])
        self.end()
        self.turns = turns
        return self


    # ---- the whole week, in every order

    def edit(self, d, about=None):
        if self.ledger is None:
            return super().edit(d, about)
        self.by_hand(d, lambda: self.more(d, self.r.choice(MORE)) if self.r.random() < 0.3 else super(Three, self).edit(d, about))

    def by_hand(self, d, does):
        """One edit of a person's on a device, and nothing but that is theirs."""
        before, wrote, said, self.more_of = d.holds(self.now), len(d.wrote), len(self.log), {}
        does()
        self.persons(d, before, d.holds(self.now), self.means(d.wrote[wrote:], self.log[said:]))
        self.more_of = {}

    def more(self, d, what):
        """What the days from a seed do not touch: the parts of a deck beside its cards, Prep beside its games, a web's decks, a talk."""
        token, held = self.token(), d.holds(self.now)
        if what in ("groups", "siding", "both", "extra", "side"):
            decks = sorted(p for p in held if p.startswith("decks/"))
            path = "decks/example-lanterns.json" if what == "both" or not decks else self.r.choice(decks)
            if path not in held:
                return
            deck = json.loads(held[path])
            extended = dict(deck.get("extended") or {})
            cards = deck.get("main") or [f.CARD]
            more = {}
            if what == "groups":
                extended["groups"] = {"defs": [{"id": "g1", "name": f"Made up {token}", "color": self.tokens % 8, "order": 0}], "cards": {str(cards[0]): "g1"}, "lens": "ROLES"}
            elif what == "siding":
                plan = {"out": cards[:1], "in": [f.CARD + 31], "note": f"Made up {token}"}
                extended["siding"] = {"matchups": [{"id": "m1", "name": "Made up", "first": plan, "second": plan}]}
            elif what == "both":
                cards = [*cards, f.CARD + self.tokens % 50]
            else:
                more = {what: [*deck.get(what, [])[:14], f.CARD + 20 + self.tokens % 15]}
            self.more_of[path] = {{"groups": "extended", "siding": "extended", "both": "main"}.get(what, what)}
            d.do(self.now, "deck", id=path[6:-5], name=deck["name"], cards=cards, extended=extended, **more)
            # All the fortnight's own look holds of a deck is its name and its main deck.
        elif what in ("drill", "event", "practice"):
            doc = json.loads(held["prefs/prep.json"])
            name = self.r.choice([token, "made-up"])
            first = doc["games"][0]["id"] if doc.get("games") else ""
            self.more_of["prefs/prep.json"] = {{"drill": f"drills.{name}", "event": "events", "practice": f"games#{first}"}[what]}
            if what == "drill":
                doc.setdefault("drills", {})[name] = {"seen": self.tokens, "correct": 1, "lastAt": self.now, "box": 2}
            elif what == "event":
                doc["events"] = [dict(one, notes=f"Made up {token}") for one in doc.get("events", [])]
            else:
                doc["games"] = [dict(one, note=f"Made up {token}") if n == 0 else one for n, one in enumerate(doc.get("games", []))]
            d.do(self.now, "prep", text=json.dumps(doc))
        elif what == "web":
            webs = sorted(p for p in held if p.startswith("webs/"))
            if not webs:
                return
            path = self.r.choice(webs)
            web = json.loads(held[path])
            self.more_of[path] = {"notes", "entries"}
            web.update(notes=f"Made up {token}", updatedAtEpochMs=self.now, entries=[*web.get("entries", []), {"deckId": token, "share": 5}])
            d.do(self.now, "web", text=json.dumps(web))
        elif what in ("foil", "format"):
            self.more_of["prefs/neue.json" if what == "foil" else "prefs/format.json"] = {what}
            if what == "foil":
                d.do(self.now, "settings", text=json.dumps(dict(json.loads(held["prefs/neue.json"]), foil=f"Made up {token}")))
            else:
                doc = json.loads(held["prefs/format.json"])
                d.do(self.now, "format", text=json.dumps(dict(doc, format="OCG" if doc.get("format") == "TCG" else "TCG")))
        elif what == "pin":
            doc = json.loads(d.read(f.MARKS) or b"{}")
            doc.setdefault("pinned", []).append(token)
            d.write(f.MARKS, json.dumps(doc).encode(), self.now)
        elif what in FILES:
            path = FILES[what]
            d.write(path, f.rewritten(path, d.read(path) or self.like[path], token), self.now)
        else:
            kind = next(kind for kind in f.ENTRIES if kind.path == what)
            doc = kind.load(d.read(kind.path) or self.like[kind.path])
            all_ = kind.of(doc)
            if not kind.removes:
                # None of these is ever worded anew: one comes to those there are.
                all_.append(kind.worded(kind.named((all_ or kind.of(kind.load(self.like[what])))[0], token, self.now + self.tokens), f"Made up {token}", self.now))
            elif all_:
                all_[0] = kind.worded(all_[0], f"Made up {token}", self.now)
            d.write(kind.path, kind.save(doc), self.now)
        self.say(f"  {d.name} changes {what} {token}")

    def again(self, d, engine):
        """The other app on the same folder, which changes nothing but what is named (`ITS_OWN`): not of what travels, nor of the rest."""
        if self.ledger is None:
            return super().again(d, engine)
        self.noted(d)
        before = d.holds(self.now)
        d.close(self.now)
        d.restamped(self.now)
        folder = whole(d.data)
        d.start(engine, self.now)
        d.restamped(self.now)
        self.say(f"  {d.name} opened again, {engine}")
        for what in changed(folder, whole(d.data), self.opened):
            self.fault(f"{engine}, opened on {d.name}: {what}")
        after = d.holds(self.now)
        self.looked(d, after)
        for path, key in self.ledger.wrote(d.name, before, after, lambda *_: set())[1]:
            was, now = self.ledger.flat(before).get((path, key)), self.ledger.flat(after).get((path, key))
            self.fault(f"{engine}, opened on {d.name}, made {str(now)[:120]} of {path} {key[:60]}, which was {str(was)[:120]}")

    def stays(self, d):
        """What a device holds that does not travel, and that is not an app's own."""
        travels = {os.path.relpath(d.file(path), d.data) for path in d.holds(self.now)}
        return {path: held for path, held in whole(d.data).items() if path not in travels and not path.startswith("library:") and not ITS_OWN.match(path)}

    def aside(self):
        """Every file that a device keeps aside, as the ledger reads one."""
        out = set()
        for d in self.devices:
            for here, _, files in os.walk(f"{d.data}/sync/kept"):
                for name in files:
                    path = re.sub(r" \(from [^)]*\) [0-9a-f]{8}(?=\.[^.]*$)", "", os.path.relpath(f"{here}/{name}", f"{d.data}/sync/kept"))
                    with open(f"{here}/{name}", "rb") as file:
                        held = file.read()
                    try:
                        out.add(week_ledger.parts(path, held)[0].get("file", (None,))[0])
                    except (ValueError, KeyError, TypeError, AttributeError):
                        out.add(held)
        return out

    def judged_now(self, step, all_):
        """Each thing is what the last who wrote it made of it (week_ledger.py); and each device reads all it has."""
        self.away.clear()
        for what, why in self.ledger.met(all_[0], self.aside()):
            if why and not (why == "B1710" and "B1710" in self.args.mended):
                self.say(f"  KNOWN {why}: {what}")
                self.told_of.append(f"{why}: {what}")
            else:
                self.fault(f"after {step}: {what}")
        for d in self.devices:
            unread = d.do(self.now, "reads")
            if unread:
                self.fault(f"after {step}: {d.name} ({d.engine}) does not read {sorted(unread)[:4]}")

    def losses(self):
        """One of every kind changed on a device of its own, and then each lost by hand: how many of them are found."""
        before = self.meet(False)[1][0]
        self.judged_now("the last meeting", [before])
        for n, what in enumerate(MORE):
            d = self.devices[(n + self.seed) % 3]
            self.now += MINUTE
            self.by_hand(d, lambda d=d, what=what: self.more(d, what))
        # One deck on two of them.
        for d in self.devices[:2]:
            self.now += MINUTE
            self.by_hand(d, lambda d=d: self.more(d, "both"))
        whole = self.meet(False)[1][0]
        aside = self.aside()
        known = {what for what, _ in self.ledger.judge(whole, aside)[0]}
        old, new = self.ledger.flat(before), self.ledger.flat(whole)
        changed = [item for item in new if new[item] != old.get(item)]
        # What is there from before the week, one of each kind of file it is in.
        stood = {}
        for item in sorted(old, key=str):
            if item in new and old[item] == new[item] and "tok-" not in f"{item}{old[item]}":
                stood.setdefault((item[0], item[1][:1] if item[0] in f.BY_PATH or "#" in item[1] else ""), item)
        missed = []
        for how, items in (("gone", [*changed, *stood.values()]), ("as it was", [i for i in changed if i in old]), ("with other words", stood.values())):
            for item in items:
                lost = without(whole, item, before.get(item[0]) if how == "as it was" else None, how)
                found = {what for what, _ in self.ledger.judge(lost, aside)[0]} - known
                called = self.ledger.called(item)
                self.planted[f"{called}, {how}"] += 1
                if not found:
                    missed.append(f"{item[0]} {item[1][:50]} {how}")
        for what in missed:
            self.fault(f"planted and not found: {what}")
        self.judged_now("one of each kind", [whole])

    def steps(self):
        """One order of the week: (what is done, to which device, the app it is then on, whether the PC syncs)."""
        pc, tablet, phone = self.devices
        r = self.r
        out = [("day 1", pc, "rust", False), ("day 2, back", pc, "kotlin", False), ("day 2, forward", pc, "rust", False), ("day 5", None, None, True)]
        ahead = [("day 6, the tablet", tablet, "rust", True), ("day 6, the phone", phone, "rust", True)]
        for at in sorted((r.randrange(3) for _ in range(r.choice([0, 1, 1, 2]))), reverse=True):
            # While it is on the old app its sync may stay off, as the page has it, or be used.
            ahead[at:at] = [("the PC's way back", pc, "kotlin", r.random() < 0.7), ("the PC forward again", pc, "rust", True)]
        return out + ahead

    def week(self):
        # The made-up mark says of one puzzle that it was right and wrong, which no app lets stand.
        desk = self.devices[0]
        marks = json.loads(desk.read(f"{GUIDE}.notes.json"))
        for one in marks["marks"]:
            one["missed"] = [puzzle + 1 for puzzle in one.get("got", [])]
        desk.write(f"{GUIDE}.notes.json", json.dumps(marks).encode(), self.now - f.DAY)
        desk.wrote.clear()
        self.begin()
        # The one that has something goes first: a device that meets the place for the first time takes what is there.
        self.sync(self.devices[0])
        _, all_ = self.meet(False)
        self.ledger = week_ledger.Ledger(all_[0])
        self.at_home = [self.stays(d) for d in self.devices]
        # What is set down here is what stood before the week, all of it.
        for path, held in self.like.items():
            if all_[0].get(path) != held and not week_ledger.parts(path, all_[0][path] if path in all_[0] else b"{}") == week_ledger.parts(path, held):
                was, now = week_ledger.parts(path, held)[0], week_ledger.parts(path, all_[0].get(path, b"{}"))[0]
                self.fault(f"the evening before: {path} is not as it was: {[(k, was.get(k), now.get(k)) for k in sorted(set(was) | set(now), key=str) if was.get(k) != now.get(k)]}")
        self.story = []
        for what, device, engine, syncs in self.steps():
            self.say(what)
            self.story.append(what)
            if device is not None:
                self.again(device, engine)
            on = list(self.devices) if syncs else self.devices[1:]
            for _ in range(self.r.randint(1, 3)):
                off = self.r.choice(on) if self.r.random() < 0.3 else None
                self.about = self.any()
                for d in self.devices:
                    self.now += self.r.randint(1, 90) * MINUTE
                    for _ in range(self.r.randint(0, 3)):
                        self.edit(d)
                now = [d for d in on if d is not off]
                if self.args.cuts and self.r.random() < 0.5:
                    self.ledger.ended |= self.sync(self.r.choice(now), self.r.randint(1, 12)) is None
                    for d in self.r.sample(list(self.devices), 2):
                        self.edit(d)
                if self.r.random() < 0.5:
                    self.together(now)
                else:
                    for d in self.r.sample(now, len(now)):
                        self.now += self.r.randint(1, 30) * MINUTE
                        self.sync(d)
            self.now += self.r.randint(60, 1400) * MINUTE
            if syncs:
                _, all_ = self.meet(self.r.random() < 0.5)
                self.judged_now(what, all_)
        self.losses()
        for d, was in zip(self.devices, self.at_home):
            for path, held in self.stays(d).items():
                if isinstance(held, bytes) and held.startswith(was.get(path, held)):
                    self.opened[f"a log went on: {path}"] += held != was.get(path, held)
                elif was.get(path) not in (None, held):
                    self.fault(f"{d.name}: {path}, which does not travel, is another after the week")
            for path in set(was) - set(self.stays(d)):
                self.fault(f"{d.name}: {path}, which does not travel, is gone after the week")
        self.end()
        return self


def main():
    p = argparse.ArgumentParser()
    p.add_argument("folder")
    for name in ("--home", "--classpath", "--rust", "--cut"):
        p.add_argument(name, required=True)
    p.add_argument("--days", default="1-5", help="seeds; 0 for the page alone")
    p.add_argument("--rounds", type=int, default=8)
    p.add_argument("--cuts", action="store_true")
    p.add_argument("--carried", action="store_true", help="each device has a copy of the folder of its own, which a program carries late and in no order")
    p.add_argument("--mended", default="", help="B1710: it is a fault like any other then")
    p.add_argument("--weeks", help="seeds: the whole week in every order, instead of the page and the days")
    args = p.parse_args()
    args.folder, args.conflicted = os.path.realpath(args.folder), False
    first, _, last = (args.weeks or args.days).partition("-")
    wrong, known, rule, planted = 0, collections.Counter(), collections.Counter(), collections.Counter()
    args.was = "1.3.9" if args.weeks else "1.3.5"
    seeds = [] if first == "0" else list(range(int(first), int(last or first) + 1))
    for seed in seeds if args.weeks else [0, -1] + seeds:
        play = Three(args, seed, "week" if args.weeks else {0: "page", -1: "copies"}.get(seed, "three"))
        try:
            (play.week if args.weeks else {0: play.live, -1: play.copies}.get(seed, play.play))()
        except f.Fault as why:
            play.fault(str(why))
        finally:
            for d in play.devices:
                if d.proc and d.proc.poll() is None:
                    d.proc.kill()
        if seed == 0 and not args.weeks:
            line = None
            for at, what, who in play.story:
                if at != line:
                    print(at)
                    line = at
                print(f"    {what}: {', '.join(who) or 'nowhere'}")
        called = f"week {seed} ({'; '.join(s for s in play.story[4:])})" if args.weeks else {0: "the page", -1: "two at once"}.get(seed, f"days {seed}")
        print(f"{called}: {play.syncs} syncs at once, {play.checks} things written, {len(play.wrong)} wrong"
              + (f", {play.ledger.held} things held by what is in them, {play.planted.total()} losses planted" if play.ledger else "")
              + (f", games lost {play.dropped} of {play.dropped + len(play.games)}" if play.dropped else "")
              + (f", {play.waits} waited for what was not there yet" if play.waits else "")
              + (f", turns to agree {play.turns}" if hasattr(play, "turns") else ""), flush=True)
        for what in play.wrong[:12] + play.told_of[:12]:
            print("   ", what[:600], flush=True)
        for what in play.ledger.bare if play.ledger else []:
            print("    no copy of one version, by the apps' rule:", what[:400])
        if play.ledger:
            for steps, count in play.returned.items():
                rule[f"gone from one device for {steps} syncs, then back"] += count
            for what, count in play.opened.items():
                if count:
                    rule[what if what.startswith("a log") else f"written by an app as it opened: {what}"] += count
            known.update(play.ledger.known)
            rule.update(play.ledger.rule)
            planted.update(play.planted)
        wrong += len(play.wrong)
    for what, count in sorted(rule.items()):
        print(f"by the apps' rule, {count} times: {what}")
    if planted:
        print("planted:", "; ".join(f"{what} {count}" for what, count in sorted(planted.items())))
    for row, count in sorted(known.items()):
        print(f"known, {count} times: {row}, {week_ledger.KNOWN[row]}")
    sys.exit(1 if wrong else 0)


if __name__ == "__main__":
    main()
