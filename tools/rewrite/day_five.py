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
same moment, and one may be off. After every step all of them have to hold the same, each has to read every document that the others wrote, and
nothing that anybody put into a list, a note, a deck, a file or the settings is gone that nobody took out."""
import argparse
import collections
import concurrent.futures
import json
import os
import random
import shutil
import sys

import fortnight as f

MINUTE = f.MINUTE
GUIDE = f"ai/guides/{f.DECK}"
NOT_YET = "A file another device sent is missing from the store."  # The list came before what it speaks of: the next sync has it.
to_the_byte = f.holds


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
        self.entered = {}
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

    def sync(self, d, cut=None):
        wrong = len(self.wrong)
        said = super().sync(d, cut)
        if self.args.carried and len(self.wrong) > wrong and NOT_YET in self.wrong[-1]:
            self.wrong.pop()
            self.waits += 1
        self.carry(1)
        return said

    def together(self, devices=None):
        """All of them at one moment, each in its own program: what each counted."""
        self.now += 1000
        devices = devices or self.devices
        now = self.now
        said = list(self.pool.map(lambda d: d.do(now, "sync"), devices))
        for d, one in zip(devices, said):
            d.restamped(now)
            self.syncs += 1
            self.say(f"  {d.name} syncs with the others at once {one.get('counts')} {one.get('problem') or ''}")
            if one.get("problem") and self.args.carried and one["problem"].startswith(NOT_YET):
                self.waits += 1
            elif one.get("problem"):
                self.fault(f"{d.name} ({d.engine}) could not sync: {one['problem']}")
        self.carry(self.chance.choice([0.3, 0.7, 1]))
        return [one.get("counts") or [0] * 5 for one in said]

    def meet(self, at_once):
        """Syncs until nobody has more to say; how many turns that took."""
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
            for d, one in zip(two, self.pool.map(lambda d: d.do(now, "sync"), two)):
                d.restamped(now)
                self.say(f"  {d.name} syncs, the phone off {one.get('counts')} {one.get('problem') or ''}")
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
        before, lines = len(d.wrote), len(self.log)
        super().edit(d, about)
        for path, held in d.wrote[before:]:
            if path in f.BY_PATH and held is not None:
                self.entered.setdefault(path, set()).update(e for e in f.BY_PATH[path].entries(held) if "tok-" in str(e))
        # One that found nothing to change says nothing.
        said = self.log[-1] if len(self.log) > lines else ""
        if said.endswith((" settings covers", " settings arts")):
            key = said.rsplit(" ", 1)[1]
            self.entered.setdefault(key, set()).add(f"tok-{self.tokens}" if key == "covers" else str(f.CARD + self.tokens))

    def all_there(self, step, all_):
        """Every entry that anybody put into a list is in it on every device, unless somebody took it out; and each device reads all it has."""
        for d, held in zip(self.devices, all_):
            settings = json.loads(held["prefs/neue.json"])
            for path, entered in self.entered.items():
                there = settings.get(path, {}) if path in ("covers", "arts") else f.BY_PATH[path].entries(held.get(path))
                lost = {e for e in entered if e not in there and e not in self.taken}
                self.checks += len(entered)
                if lost:
                    self.fault(f"after {step}: gone from {path} on {d.name} ({d.engine}): {sorted(lost)[:4]}")
                    entered -= lost
            unread = d.do(self.now, "reads")
            if unread:
                self.fault(f"after {step}: {d.name} ({d.engine}) does not read {sorted(unread)[:4]}")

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
        self.begin()
        self.meet(False)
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
                if self.args.cuts and self.r.random() < 0.3:
                    self.sync(self.r.choice(now), self.r.randint(1, 5))
                if self.r.random() < 0.5:
                    self.together(now)
                else:
                    for d in self.r.sample(now, len(now)):
                        self.now += self.r.randint(1, 30) * MINUTE
                        self.sync(d)
            self.now += self.r.randint(60, 1400) * MINUTE
            if syncs:
                _, all_ = self.meet(self.r.random() < 0.5)
                self.all_there(what, all_)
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
    p.add_argument("--weeks", help="seeds: the whole week in every order, instead of the page and the days")
    args = p.parse_args()
    args.folder, args.conflicted, args.mended = os.path.realpath(args.folder), False, ""
    first, _, last = (args.weeks or args.days).partition("-")
    wrong = 0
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
              + (f", games lost {play.dropped} of {play.dropped + len(play.games)}" if play.dropped else "")
              + (f", {play.waits} waited for what was not there yet" if play.waits else "")
              + (f", turns to agree {play.turns}" if hasattr(play, "turns") else ""), flush=True)
        for what in play.wrong[:8]:
            print("   ", what[:400], flush=True)
        wrong += len(play.wrong)
    sys.exit(1 if wrong else 0)


if __name__ == "__main__":
    main()
