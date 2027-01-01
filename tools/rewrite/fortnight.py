#!/usr/bin/env python3
"""The fortnight in which one device runs the Rust app and another the Kotlin one, over one synced folder (docs/rust/R8.md).

    fortnight.py <folder> --home <a folder Kotlin wrote> --classpath <file> --rust <test program> --cut <librename-cut.so>
                 [--seeds 1-10] [--rounds 20] [--pairs kk,rk,mid] [--cuts] [--conflicted] [--mended kk,rr]

Two made-up devices, each a program of its own app on a folder of its own, sync in one place. In each round either edits, deletes,
renames or restores things of every kind that travels, goes away for days or a month, has its clock wrong, is opened anew or syncs in between, all
from a seed. Then both sync twice, and what they hold is read:

  same       both hold the same, and have nothing more to say
  nothing    nothing is gone that nobody deleted, nothing deleted is back, nothing is there that neither had
  reads      every document is read by the app that is there

Each pair of a seed plays the very same rounds: kk is Kotlin and Kotlin, rk has the first device switched to Rust, mid switches it
half way, puts Kotlin back for a while and switches it again, undo has what the first start kept put back over what was synced since,
and then Kotlin (Settings › Backups › Before this Neue), with one more in every list before the first sync, and rr switches both. Where one ends a round otherwise than kk, it is said; undo is not
held to that, for an older library put back keeps a deck changed since twice. With --cuts a sync
is ended at one of its renames now and then, and the rounds are held to the three questions alone. With --mended the pairs named
may lose no game that was logged, and none is held to kk's ends, which two apps of before lose games in. With --conflicted the folder's own
program leaves copies of the devices' lists and of contents beside them now and then, as they were at some time, under the names such
programs give ("name (conflicted copy).json", "name 2.json"), and never takes them away.
tools/rewrite/fortnight.sh builds what this needs and runs it."""
import argparse
import copy
import hashlib
import json
import os
import random
import shutil
import subprocess
import sys

T0 = 1_830_000_000_000  # A time no real file has, so that what a sync wrote just now is known by its own.
REAL = 1_820_000_000_000
MINUTE, DAY = 60_000, 86_400_000
DECK = "example-lanterns"
CARD = 900_000_001
FOLDERS = {"art": "custom-art"}


class Fault(Exception):
    pass


class Device:
    def __init__(self, args, base, name, ident):
        self.args, self.base, self.name, self.ident = args, base, name, ident
        self.data = f"{base}/{name}/xdg/neue-master-tool"
        self.place = f"{base}/place"
        self.offset, self.engine, self.proc = 0, None, None
        self.arm = f"{base}/{name}/cut"
        self.wrote = []  # What a person did here since both last met: (path, what it holds now, or None).

    def start(self, engine, now):
        self.engine = engine
        env = dict(os.environ, NEUE_CUT_FILE=self.arm, LD_PRELOAD=self.args.cut, NEUE_FORTNIGHT=self.data, TMPDIR=self.base)
        if engine == "kotlin":
            env["XDG_DATA_HOME"] = f"{self.base}/{self.name}/xdg"
            home = f"-Duser.home={self.base}/{self.name}"
            with open(self.args.classpath) as said:
                path = said.read().strip()
            what = ["java", home, f"-Djava.io.tmpdir={self.base}/tmp", "-Djava.awt.headless=true", "-Xshare:auto", "-XX:TieredStopAtLevel=1", "-cp", path,
                    "org.junit.runner.JUnitCore", "com.kaiharimoto.neue.stores.FortnightDevice"]
            version = f"{self.data}/backups/last-version.txt"
            # Not where it stands: on a full disk that would take it away and write nothing.
            was = getattr(self.args, "was", "1.3.5")
            if not os.path.exists(version) or open(version).read() != was:
                with open(version, "w") as said:
                    said.write(was)
        else:
            env["HOME"] = f"{self.base}/{self.name}"
            env.pop("XDG_DATA_HOME", None)
            what = [self.args.rust, "--exact", "sync::tests::fortnight::a_device_does_as_it_is_told", "--nocapture"]
        self.err = open(f"{self.base}/{self.name}/err.txt", "a")
        self.proc = subprocess.Popen(what, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.err, text=True, cwd=self.base)
        self.answer("start")
        self.do(now, "open", place=self.place, name=self.name)

    def answer(self, what):
        while True:
            line = self.proc.stdout.readline()
            if not line:
                self.proc.wait()
                return None
            if "@@" in line:
                said = json.loads(line[line.index("@@") + 2:])
                if "fault" in said:
                    raise Fault(f"{self.name} ({self.engine}), {what}: {said['fault'][:300]}")
                return said

    def do(self, now, what, may_end=False, **more):
        if what in ("deck", "dropdeck"):
            self.wrote.append((f"decks/{more['id']}.json", None if what == "dropdeck" else {"name": more["name"], "main": more["cards"]}))
        elif what in ("web", "dropweb"):
            web = json.loads(more["text"]) if what == "web" else {"id": more["id"]}
            self.wrote.append((f"webs/{web['id']}.json", {"name": web["name"]} if what == "web" else None))
        self.proc.stdin.write(json.dumps({"do": what, "now": now + self.offset, **more}) + "\n")
        self.proc.stdin.flush()
        said = self.answer(what)
        if said is None and not may_end:
            with open(f"{self.base}/{self.name}/err.txt") as err:
                raise Fault(f"{self.name} ({self.engine}) ended at {what}: {err.read()[-600:]}")
        return said

    def close(self, now):
        self.do(now, "close")
        self.proc.wait()

    def file(self, path):
        top, _, rest = path.partition("/")
        return f"{self.data}/{FOLDERS.get(top, top)}/{rest}"

    def read(self, path):
        try:
            with open(self.file(path), "rb") as file:
                return file.read()
        except FileNotFoundError:
            return None

    def write(self, path, held, now):
        self.wrote.append((path, held))
        at = self.file(path)
        if held is None:
            os.remove(at)
            return
        os.makedirs(os.path.dirname(at), exist_ok=True)
        with open(at, "wb") as file:
            file.write(held)
        self.stamp(at, now)

    def stamp(self, at, now):
        os.utime(at, ns=((now + self.offset) * 1_000_000,) * 2)

    def restamped(self, now):
        """What this device's app wrote just now has the time of this device's clock."""
        for here, _, files in os.walk(self.data):
            for name in files:
                at = f"{here}/{name}"
                try:
                    if os.stat(at).st_mtime_ns < REAL * 1_000_000:
                        self.stamp(at, now)
                except FileNotFoundError:
                    pass  # The library's own journal, gone as it ended a step.

    def holds(self, now):
        """Everything that travels, by path, as it is."""
        said = self.do(now, "holds")
        return {path: held.encode() if not held.startswith("#") else self.read(path) for path, held in said.items()}


# ---- what is in a file, by the rule it is merged by

def lines(held):
    return [line for line in held.decode().split("\n") if line.startswith("- ")]


def jsonl(held):
    return [json.loads(line) for line in held.decode().split("\n") if line.strip()]


class Entries:
    """A document of entries with ids: how it is read, and one added, changed and taken out."""

    def __init__(self, path, at, key, words, stamp=None, whole=None, removes=True):
        self.path, self.at, self.key, self.words, self.stamp, self.whole, self.removes = path, at, key, words, stamp, whole, removes

    def load(self, held):
        return jsonl(held) if self.path.endswith(".jsonl") else json.loads(held)

    def save(self, doc):
        text = "".join(json.dumps(one) + "\n" for one in doc) if self.path.endswith(".jsonl") else json.dumps(doc)
        return text.encode()

    def of(self, doc):
        for name in self.at:
            doc = doc.setdefault(name, [])  # An empty list is left out of a document.
        return doc

    def ident(self, one):
        for name in self.key:
            one = one[name]
        return one if isinstance(one, str) else str(one)

    def entries(self, held):
        return {} if held is None else {self.ident(one): one for one in self.of(self.load(held))}

    def named(self, one, ident, now):
        one = copy.deepcopy(one)
        at = one
        for name in self.key[:-1]:
            at = at[name]
        at[self.key[-1]] = now if isinstance(at[self.key[-1]], int) else ident
        return one

    def worded(self, one, words, now):
        one = copy.deepcopy(one)
        at = one
        for name in self.words[:-1]:
            at = at[name]
        at[self.words[-1]] = words
        if self.stamp:
            one[self.stamp] = now
        return one


class Notes:
    """A memory file of Ai's."""
    removes = True

    def __init__(self, path):
        self.path = path

    def entries(self, held):
        return {} if held is None else {line: line for line in lines(held)}


ENTRIES = [
    Entries(f"ai/playbooks/{DECK}.json", ["entries"], ["id"], ["body"], "updatedAt"),
    Entries(f"ai/evidence/{DECK}.json", [], ["entry"], ["note"], "checkedAt"),
    Entries("ai/schedules.json", [], ["id"], ["brief"]),
    Entries("ai/predictions.json", ["predictions"], ["id"], ["words"], removes=False),
    Entries("ai/feedback.jsonl", [], ["id"], ["via"], "at", removes=False),
    Entries(f"ai/reports/{DECK}.json", [], ["at"], ["summary"], removes=False),
    Entries(f"ai/brain/{DECK}/archive.json", [], ["play", "id"], ["into"], "at"),
    Entries(f"ai/guides/{DECK}.suggestions.json", ["items"], ["id"], ["text"], "at"),
    Entries(f"ai/guides/{DECK}.notes.json", ["marks"], ["block"], ["note"], "at"),
    Entries(f"ai/guides/{DECK}.book.json", ["chapters"], ["id"], ["summary"]),
]
NOTES = [Notes(p) for p in ("ai/MEMORY.md", "ai/USER.md", f"ai/decks/{DECK}.md", "ai/webs/made-up.md", f"ai/guides/{DECK}.md")]
BY_PATH = {kind.path: kind for kind in ENTRIES + NOTES}
GAMES = "a game"
MARKS = f"ai/brain/{DECK}/items.json"

# Files of which the newer stays whole: these more often than the rest of what travels, and what a new one is made after.
OFTEN = ["ai/SOUL.md", "ai/skills/made-up/SKILL.md", f"effects/{CARD}.js", "duel/combos/example-lanterns.json", "present/made-up.json",
         f"shootout/{DECK}/alone.rubric.md", "world/made-up/files/one.js", f"ai/proposals/{DECK}.json", "duel/rulings.json",
         "effects/asked.json", f"ai/exams/{DECK}.json", "ai/replays/library.json", f"shootout/{DECK}/alone.json"]
NEW = [("duel/replays/duel-one.json", "duel/replays/{}.json"), (f"deckversions/{DECK}/one.json", "deckversions/" + DECK + "/{}.json"),
       (f"art/{CARD}/1.png", "art/" + str(CARD) + "/{}.png"), ("world/made-up/files/one.js", "world/made-up/files/{}.js"),
       ("present/made-up.json", "present/{}.json"), ("ai/skills/made-up/SKILL.md", "ai/skills/{}/SKILL.md"),
       ("ai/sessions/made-up.json", "ai/sessions/{}.json"), (f"ai/seminars/{DECK}/one.json", "ai/seminars/" + DECK + "/{}.json"),
       (f"effects/{CARD}.js", "effects/{}.js"), (f"ai/images/made-up/one.png", "ai/images/made-up/{}.png")]


def leaf(doc):
    """The way to the first words in a document that say nothing to any reader but themselves."""
    pairs = doc.items() if isinstance(doc, dict) else enumerate(doc) if isinstance(doc, list) else ()
    for name, one in pairs:
        if isinstance(one, str) and ("ade up" in one or "ade-up" in one) and name in ("name", "title", "note", "notes", "text", "words", "summary", "label", "subtitle", "deckName", "question", "model", "connection", "author"):
            return [name]
        way = leaf(one)
        if way:
            return [name] + way
    return None


def rewritten(path, held, token):
    if path.endswith(".json"):
        doc = json.loads(held)
        way = leaf(doc)
        if not way:
            raise Fault(f"{path} has no words to change")
        if way:
            at = doc
            for name in way[:-1]:
                at = at[name]
            at[way[-1]] = f"Made up {token}"
            return json.dumps(doc).encode()
    return held.split(b"\n// ")[0].rstrip(b"\n") + f"\n// {token}\n".encode()


class Play:
    def __init__(self, args, seed, pair):
        self.args, self.pair, self.r, self.seed = args, pair, random.Random(seed), seed
        self.chance = random.Random(-seed - 1)
        self.base = f"{args.folder}/fortnight/{pair}-{seed}{'-cuts' if args.cuts else ''}"
        self.now, self.tokens, self.wrong, self.log = T0, 0, [], []
        self.old, self.after, self.taken = {}, [], set()
        self.ever, self.checks, self.games, self.dropped = set(), 0, {}, 0
        self.echoes, self.lists, self.conflicted = 0, [], 0
        os.makedirs(f"{self.base}/place")
        os.makedirs(f"{self.base}/tmp")
        self.devices = [Device(args, self.base, "Desk", "daaaaaaaaaaaa"), Device(args, self.base, "Tablet", "dbbbbbbbbbbbb")]
        for n, d in enumerate(self.devices):
            if n == 0:
                shutil.copytree(args.home, d.data)
                shutil.rmtree(f"{d.data}/backups/unread", ignore_errors=True)
                shutil.rmtree(f"{d.data}/sync", ignore_errors=True)
                # The desk's letter to a phone paired with it, which has the time in it, would be news at every sync.
                shutil.rmtree(f"{d.data}/ai/remote", ignore_errors=True)
                # One a person gave: a tap of no kind there is reads as none.
                with open(f"{d.data}/ai/feedback.jsonl", "w") as taps:
                    taps.write(json.dumps({"id": "tap-0", "at": T0 - DAY, "target": "crew:made-up/t1/1", "kind": "good", "via": "chat"}) + "\n")
            os.makedirs(f"{d.data}/backups", exist_ok=True)
            os.makedirs(f"{d.data}/sync")
            with open(f"{d.data}/sync/state.json", "w") as state:
                json.dump({"device": d.ident, "items": {}, "lastSync": 0}, state)
            for here, _, files in os.walk(d.data):
                for name in files:
                    os.utime(f"{here}/{name}", ns=((T0 - DAY) * 1_000_000,) * 2)

    def token(self):
        self.tokens += 1
        return f"tok-{self.tokens}"

    def say(self, what):
        self.log.append(what)
        with open(f"{self.base}/log.txt", "a") as log:
            log.write(what + "\n")

    def fault(self, what):
        self.wrong.append(what)
        self.say("  WRONG " + what)

    # ---- what a person does

    def any(self):
        kind = self.r.choices(["entry", "note", "marks", "whole", "new", "gone", "moved", "back", "deck", "web", "settings", "prep"],
                              [10, 5, 1, 4, 3, 2, 1, 2, 6, 2, 3, 2])[0]
        return kind, self.r.randrange(1000)

    def edit(self, d, about=None):
        r, now = self.r, self.now + d.offset
        # What a round is about: both devices are at the same few things more often than chance would have them.
        about = about or (self.about if r.random() < 0.6 else self.any())
        kind, which = about
        token = self.token()
        if kind == "entry":
            e = ENTRIES[which % len(ENTRIES)]
            held = d.read(e.path)
            if held is None:
                return
            doc = e.load(held)
            all_ = e.of(doc)
            how = r.choice(["add", "add", "change", "remove"] if e.removes else ["add"])
            pick = r.randrange(len(all_)) if all_ else None
            if how == "add":
                like = all_[0] if all_ else e.of(e.load(self.like[e.path]))[0]
                all_.append(e.worded(e.named(like, token, now + self.tokens), f"Made up {token}", now))
            elif pick is None:
                return
            elif how == "change":
                all_[pick] = e.worded(all_[pick], f"Made up {token}", now)
            else:
                token = e.ident(all_.pop(pick))
                self.taken.add(token)
            d.write(e.path, e.save(doc), self.now)
            self.say(f"  {d.name} {how} {e.path} {token}")
        elif kind == "note":
            n = NOTES[which % len(NOTES)]
            held = d.read(n.path) or b""
            all_ = held.decode().split("\n")
            entries = [i for i, line in enumerate(all_) if line.startswith("- ")]
            if entries and r.random() < 0.3:
                token = all_.pop(r.choice(entries))
                self.taken.add(token)
                d.write(n.path, "\n".join(all_).encode(), self.now)
            else:
                d.write(n.path, held.rstrip(b"\n") + (b"\n" if held.strip() else b"") + f"- [2027-12-29] Made up {token}.\n".encode(), self.now)
            self.say(f"  {d.name} note {n.path} {token}")
        elif kind == "marks":
            held = d.read(MARKS)
            if held is None:
                return
            doc = json.loads(held)
            which = doc.setdefault(r.choice(["pinned", "cold"]), [])
            if which and r.random() < 0.4:
                which.remove(r.choice(which))
            else:
                which.append(token)
            d.write(MARKS, json.dumps(doc).encode(), self.now)
            self.say(f"  {d.name} marks {token}")
        elif kind in ("whole", "new"):
            among = OFTEN if which % 2 else self.whole
            path = among[which % len(among)]
            like = self.like[path]
            if kind == "new":
                like, path = NEW[which % len(NEW)]
                like, path = self.like[like], path.format(self.tokens + 900_100_000 if "effects" in path else token)
            held = d.read(path)
            d.write(path, rewritten(path, held or like, token), self.now)
            self.say(f"  {d.name} writes {path} {token}")
        elif kind in ("gone", "moved"):
            made = sorted(p for p in d.holds(self.now) if ("tok-" in p or p in self.whole) and not p.startswith(("decks/", "webs/")))
            if not made:
                return
            path = made[which % len(made)]
            held = d.read(path)
            self.old[path] = held
            d.write(path, None, self.now)
            if kind == "moved" and "tok-" in path:
                there = path.replace(path[path.index("tok-"):].split(".")[0].split("/")[0], token)
                d.write(there, held, self.now)
                self.say(f"  {d.name} moves {path} to {there}")
            else:
                self.say(f"  {d.name} deletes {path}")
        elif kind == "back":
            gone = sorted(k for k in self.old if not k.startswith("a deck/"))
            if gone:
                path = gone[which % len(gone)]
                d.write(path, self.old[path], self.now)
                self.say(f"  {d.name} restores {path}")
        elif kind == "deck":
            decks = sorted((json.loads(v)["name"], p) for p, v in d.holds(self.now).items() if p.startswith("decks/"))
            how = r.choice(["new", "cards", "cards", "name", "gone", "restore"])
            if how == "new" or not decks:
                path, deck = f"decks/{token}.json", {"name": f"Deck {token}", "main": [CARD + r.randrange(20)]}
            elif how == "restore":
                gone = sorted(k for k in self.old if k.startswith("a deck/"))
                if not gone:
                    return
                path, deck = self.old[r.choice(gone)]
            else:
                path = decks[which % len(decks)][1]
                deck = json.loads(d.holds(self.now)[path])
                if how == "gone":
                    self.old[f"a deck/{deck['name']}"] = (path, deck)
                    d.do(self.now, "dropdeck", id=path[6:-5])
                    return self.say(f"  {d.name} deletes the deck {deck['name']}")
                if how == "name":
                    deck["name"] = f"Deck {token}"
                else:
                    deck["main"] = deck.get("main", []) + [CARD + self.tokens]
            d.do(self.now, "deck", id=path[6:-5], name=deck["name"], cards=deck.get("main", []))
            self.say(f"  {d.name} deck {how} {deck['name']}")
        elif kind == "web":
            webs = sorted((p, v) for p, v in d.holds(self.now).items() if p.startswith("webs/"))
            how = r.choice(["new", "name", "gone"])
            if how == "new" or not webs:
                web = {"id": token, "name": f"Web {token}", "updatedAtEpochMs": now}
            else:
                web = json.loads(webs[which % len(webs)][1])
                if how == "gone":
                    d.do(self.now, "dropweb", id=web["id"])
                    return self.say(f"  {d.name} deletes the web {web['name']}")
                web.update(name=f"Web {token}", updatedAtEpochMs=now)
            d.do(self.now, "web", text=json.dumps(web))
            self.say(f"  {d.name} web {how} {web['name']}")
        elif kind == "settings":
            doc = json.loads(d.holds(self.now)["prefs/neue.json"])
            key = ["foil", "autoSaveOn", "zenLabels", "covers", "arts", "genesysCap", "format"][which % 7]
            if key == "format":
                doc = json.loads(d.holds(self.now)["prefs/format.json"])
                doc["format"] = "OCG" if doc.get("format") == "TCG" else "TCG"
                d.do(self.now, "format", text=json.dumps(doc))
                return self.say(f"  {d.name} plays the {doc['format']}")
            if key == "covers":
                doc.setdefault(key, {})[token] = [CARD]
            elif key == "arts":
                doc.setdefault(key, {})[str(CARD + self.tokens)] = CARD
            elif key == "genesysCap":
                doc[key] = 100 + self.tokens
            else:
                doc[key] = not doc.get(key, True)
            d.do(self.now, "settings", text=json.dumps(doc))
            self.say(f"  {d.name} settings {key}")
        else:
            self.game(d, token)

    def game(self, d, token):
        doc = json.loads(d.holds(self.now)["prefs/prep.json"])
        games = doc.setdefault("games", [])
        if games:
            games.append(dict(games[0], id=token, note=f"Made up {token}"))
        d.do(self.now, "prep", text=json.dumps(doc))
        if games:
            d.wrote.append((GAMES, token))
        self.say(f"  {d.name} logs a game {token}")

    def after_the_way_back(self, d):
        """One more in every list before the first sync after a way back: what was there since the kept copy is in the store alone,
        and is not to be taken for what the person took out."""
        self.now += MINUTE
        self.game(d, "back-game")
        for n in NOTES:
            held = d.read(n.path)
            if held is not None:
                d.write(n.path, held.rstrip(b"\n") + b"\n- [2027-12-29] Made up back-entry.\n", self.now)
        for e in ENTRIES:
            held = d.read(e.path)
            if held is None:
                continue
            doc = e.load(held)
            all_ = e.of(doc)
            if all_:
                all_.append(e.worded(e.named(all_[0], "back-entry", self.now), "Made up back-entry", self.now))
                d.write(e.path, e.save(doc), self.now)

    # ---- syncs

    def sync(self, d, cut=None):
        self.now += 1000
        if cut is not None:
            with open(d.arm, "w") as arm:
                arm.write(str(cut))
        said = d.do(self.now, "sync", may_end=cut is not None)
        if cut is not None and os.path.exists(d.arm):
            os.remove(d.arm)
        if said is None:
            self.say(f"  {d.name} ended in the middle of a sync, at rename {cut}")
            d.restamped(self.now)
            d.start(d.engine, self.now)
            return None
        d.restamped(self.now)
        self.say(f"  {d.name} syncs {said.get('counts')} {said.get('problem') or ''}")
        if self.args.conflicted:
            self.leaves(d)
        if said.get("problem"):
            self.fault(f"{d.name} ({d.engine}) could not sync: {said['problem']}")
        return said.get("counts")

    def leaves(self, d):
        """The folder's program leaves a copy of a device's list, as it is or as it once was, or of a content."""
        store = f"{d.place}/NeueMasterTool"
        # By a chance of its own, so that the rounds are the ones without it.
        chance = self.chance
        with open(f"{store}/devices/{d.ident}.json", "rb") as file:
            self.lists.append((d.ident, file.read()))
        if chance.random() < 0.25:
            ident, held = chance.choice(self.lists)
            name = chance.choice(["{} (conflicted copy)", "{} 2", "{}-DESK", "{} (Desk's conflicted copy 2027-12-29)"]).format(ident)
            with open(f"{store}/devices/{name}.json", "wb") as file:
                file.write(held)
            self.conflicted += 1
            self.say(f"  the folder's program leaves devices/{name}.json")
        if chance.random() < 0.1:
            blob = chance.choice(sorted(n for n in os.listdir(f"{store}/blobs") if " " not in n))
            shutil.copyfile(f"{store}/blobs/{blob}", f"{store}/blobs/{blob} 2")

    def again(self, d, engine):
        d.close(self.now)
        d.restamped(self.now)
        d.start(engine, self.now)
        d.restamped(self.now)
        self.say(f"  {d.name} opened again, {engine}")

    # ---- a round

    def play(self):
        desk, tablet = self.devices
        for d in self.devices:
            d.start("kotlin", self.now)
            d.restamped(self.now)
        self.like = {p: v for p, v in desk.holds(self.now).items()}
        # Everything else that travels, but for what holds no words to change.
        self.whole = sorted(p for p, v in self.like.items() if p not in BY_PATH and p != MARKS and not p.startswith(("decks/", "webs/", "prefs/"))
                            and (p.endswith(".md") or p.endswith(".js") or p.endswith(".json") and leaf(json.loads(v))))
        self.settle(None, True)
        turns = {}
        if self.pair == "rk":
            turns = {0: "rust"}
        elif self.pair == "rr":
            turns = {0: "rust"}
        elif self.pair in ("mid", "undo"):
            n = self.args.rounds
            turns = {n // 3: "rust", n // 2: "kotlin", 2 * n // 3: "rust"}
        base, strict = None, True
        for n in range(self.args.rounds):
            self.say(f"round {n}")
            self.about = self.any()
            if base is None:
                base, strict = {p: v for p, v in desk.holds(self.now).items()}, True
                # An older copy put back has what was taken out since, which goes out again.
                self.taken = self.taken if self.pair == "undo" else set()
            if self.r.random() < 0.6:
                # Both at the same thing, neither knowing of the other.
                for d in self.devices:
                    self.now += self.r.randint(1, 90) * MINUTE
                    self.edit(d, self.about)
            things = self.r.randint(1, 8)
            # The switch comes when it comes, with what was done since the last sync still to go out.
            switch = self.r.randint(0, things)
            for at in range(things + 1):
                if at == switch and n in turns:
                    if self.pair == "undo" and turns[n] == "kotlin":
                        # What was not sent yet would be set aside with the rest, so it goes first.
                        strict = False
                        self.sync(desk)
                        desk.do(self.now, "askback")
                        self.again(desk, "rust")
                    self.again(desk, turns[n])
                    if self.pair == "undo" and turns[n] == "kotlin":
                        self.after_the_way_back(desk)
                    if self.pair == "rr":
                        self.again(tablet, "rust")
                if at == things:
                    break
                d = self.r.choice(self.devices)
                self.now += self.r.randint(1, 90) * MINUTE
                what = self.r.random()
                if what < 0.72:
                    self.edit(d)
                elif what < 0.82 or self.args.cuts and what < 0.94:
                    strict = False
                    cut = self.r.randint(1, 5) if self.args.cuts and self.r.random() < 0.8 else None
                    self.sync(d, cut)
                elif what < 0.88:
                    d.offset = self.r.choice([0, 0, -7 * MINUTE, 9 * MINUTE, DAY, -DAY])
                    self.say(f"  {d.name}'s clock is out by {d.offset // MINUTE} minutes")
                elif what < 0.94:
                    self.now += self.r.randint(1, 9) * DAY
                    self.say("  days pass")
                else:
                    self.again(d, d.engine)
            if self.r.random() < 0.25 and n < self.args.rounds - 1:
                # One of them is away for a month, and the other goes on: they meet again in a later round.
                here = self.r.choice(self.devices)
                self.sync(here)
                self.now += self.r.randint(20, 40) * DAY
                self.say(f"  a month, with {here.name} alone")
                strict = False
                continue
            self.settle(base, strict)
            base = None
        # What the desk said yes to, its keys and what is of it alone: the first device had one of each, and the second none.
        for own in ("ai/run", "ai/courses", "ai/crews", "ai/swarm", "ai/traces", "ai/cache", "secrets", "cli-run", "browser", "site", "operator", "lounge", "seminar-audio"):
            if not os.path.exists(f"{desk.data}/{own}") and own != "ai/crews":
                self.fault(f"{own} is gone from the desk")
            # A conversation that came is marked there as one that did, and nothing else of a crew is.
            came = [name for _, _, files in os.walk(f"{tablet.data}/{own}") for name in files if own != "ai/crews" or name != "outside.json"]
            if own != "operator" and came:
                self.fault(f"{own} came to the tablet")
        for d in self.devices:
            unread = d.do(self.now, "reads")
            if unread:
                self.fault(f"{d.name} ({d.engine}) does not read {sorted(unread)}")
            d.close(self.now)
        return self

    def settle(self, base, strict):
        self.now += MINUTE
        before = [d.holds(self.now) for d in self.devices] if base is not None else None
        order = list(self.devices)
        if base is not None and self.r.random() < 0.5:
            order.reverse()
        copies = 0
        for _ in range(2):
            for d in order:
                self.now += MINUTE
                counts = self.sync(d)
                copies += counts[4] if counts else 0
        for _ in range(2 if copies else 0):
            for d in order:
                self.now += MINUTE
                self.sync(d)
        one, other = (d.holds(self.now) for d in self.devices)
        apart = [p for p in set(one) | set(other) if one.get(p) != other.get(p)]
        echo = False
        if apart and all(p.startswith("prefs/") and p in one and p in other and json.loads(one[p]) == json.loads(other[p]) for p in apart):
            # The same settings in another order. A Kotlin app keeps its own order and sends it back, so two of them never end (BUGS.md,
            # B807); with one Rust app there, which takes the order that came, it ends.
            self.echoes += 1
            echo = all(d.engine == "kotlin" for d in self.devices)
            self.say("  the same settings in another order")
            for d in order:
                self.sync(d)
            one, other = (d.holds(self.now) for d in self.devices)
        differ = [p for p in sorted(set(one) | set(other)) if one.get(p) != other.get(p) and not (echo and p in apart)]
        if differ:
            self.fault(f"not the same on both: {differ[:4]}")
        for d in order:
            counts = self.sync(d)
            if counts and sum(counts[:4]) > (len(apart) if echo else 0):
                self.fault(f"{d.name} ({d.engine}) has more to say: {counts}")
        if base is not None:
            self.judged(base, before[0], before[1], one, strict)
        self.kept(one)
        self.after.append(normal(one))

    def kept(self, now):
        """Asked after every meeting, whatever came between: all there ever was is there, but for what a person deleted; and what
        one device alone wrote since the last is as it wrote it last. Two may have a file of one's, or a deck of one's and a copy."""
        gone, writers = set(), {}
        for d in self.devices:
            for path, held in list(d.wrote):
                if path == GAMES:
                    self.games[held] = d.name
                    continue
                gone |= {path} if held is None else set()
                writers.setdefault(path, {}).setdefault(d.name, []).append(held)
            d.wrote.clear()
        there = {game["id"] for game in json.loads(now["prefs/prep.json"]).get("games", [])}
        lost = {game: who for game, who in self.games.items() if game not in there}
        for game, who in lost.items():
            del self.games[game]
            self.dropped += 1
            if self.pair in self.args.mended.split(","):
                self.fault(f"the game {game}, logged on {who}, is lost")
        for path in sorted((self.ever | set(writers)) - gone - set(now)):
            self.fault(f"{path} is lost")
        for path, by in writers.items():
            if path in now and path not in gone and path not in BY_PATH and path != MARKS:
                want = [mine[-1] for mine in by.values()] if len(by) == 1 else [held for mine in by.values() for held in mine]
                self.checks += 1
                listed = all(mine[-1].rstrip().split(b"\n")[-1].startswith(b"- ") for mine in by.values()) if is_note(path) else False
                if len(by) > 1 and listed:
                    # Ai's notes are merged a line at a time: the last words of each are in it. What is said before the first line of a
                    # list is one thing, and the newer's.
                    if any(mine[-1].rstrip().split(b"\n")[-1].removeprefix(b"- ") not in now[path] for mine in by.values()):
                        self.fault(f"{path} lacks what one of {' and '.join(by)} wrote last")
                elif is_note(path) and len(by) > 1 and all(mine[-1].rstrip().split(b"\n")[-1].removeprefix(b"- ") in now[path] for mine in by.values()):
                    pass  # Made one of all of them, though one wrote its last words under no dash.
                elif not any(holds(path, now[path], held) for held in want):
                    self.fault(f"{path} is not as {' or '.join(by)} wrote it last")
        self.ever = set(now)

    # ---- what may have become of each thing

    def judged(self, base, a, b, now, strict):
        if not strict:
            # What each added and nobody took out.
            for path, kind in BY_PATH.items():
                there, was = kind.entries(now.get(path)), kind.entries(base.get(path))
                for side, other in ((a, b), (b, a)):
                    mine = kind.entries(side.get(path))
                    lost = [i for i in mine if i not in there and i not in self.taken
                            and (self.pair == "undo" or i not in was or i in kind.entries(other.get(path)))]
                    if lost and now.get(path) is not None:
                        self.fault(f"gone from {path}: {lost[:3]}")
            return
        said = {json.dumps(sorted(bare(v).items()), sort_keys=True) for p, v in now.items() if p.startswith("decks/")}
        for path in sorted(set(base) | set(a) | set(b)):
            w, x, y, z = base.get(path), a.get(path), b.get(path), now.get(path)
            if x == y:
                want = [x]
            elif x == w:
                want = [y]
            elif y == w:
                want = [x]
            elif x is None or y is None:
                want = [x if y is None else y]
            else:
                want = None
            if path.startswith("decks/") and want is None:
                for one in (x, y):
                    deck = bare(one)
                    kept = [dict(deck, name=f"{deck['name']} (from {d.name})") for d in self.devices] + [deck]
                    if not any(json.dumps(sorted(k.items()), sort_keys=True) in said for k in kept):
                        self.fault(f"a version of {deck['name']} is gone")
                continue
            if want is not None:
                if z not in want and not alike(path, z, want[0]):
                    how = "back" if want[0] is None else "gone" if z is None else "another"
                    self.fault(f"{path} is {how}")
                continue
            if path in BY_PATH:
                self.merged(path, *(BY_PATH[path].entries(v) for v in (w, x, y, z)))
            elif path.startswith("prefs/"):
                self.keys(path, *(json.loads(v or b"{}") for v in (w, x, y, z)))
            elif is_note(path) and z is not None:
                self.merged(path, *(Notes(path).entries(v) for v in (w, x, y, z)))
            elif path != MARKS and z not in (x, y):
                self.fault(f"{path} is neither device's")
        for path in sorted(set(now) - set(base) - set(a) - set(b)):
            if not path.startswith(("decks/", "ai/guide-recovery/", "ai/mail/")):
                self.fault(f"{path} came from nowhere")

    def merged(self, path, w, x, y, z):
        for ident in set(w) | set(x) | set(y) | set(z):
            was, one, two, now = (v.get(ident) for v in (w, x, y, z))
            gone = was is not None and (one is None or two is None)
            # A guide keeps what one device wrote on where the other took it out; every other document lets it go.
            if gone and ".book." not in path and ".notes." not in path and ".suggestions." not in path:
                if now is not None:
                    self.fault(f"{ident[:60]} is back in {path}")
            elif now is None and not gone:
                self.fault(f"{ident[:60]} is gone from {path}")
            elif now is not None and one is not None and two is not None:
                want = [two] if one == was else [one] if two == was else [one, two]
                # A guide's own parts are merged a field at a time.
                if path.startswith("ai/guides/") and len(want) == 2 and all(v in (one.get(k), two.get(k)) for k, v in now.items() if isinstance(now, dict)):
                    continue
                if now not in want and not any(within(now, some) for some in want):
                    self.fault(f"{ident[:60]} in {path} is another")

    def keys(self, path, w, x, y, z):
        for key in set(w) | set(x) | set(y) | set(z):
            was, one, two, now = (v.get(key) for v in (w, x, y, z))
            want = [two] if one == was else [one] if two == was else [one, two]
            if now in want:
                continue
            if all(isinstance(v, dict) for v in (one, two, now)):
                for inner in set(one) | set(two):
                    if inner not in now and not (inner in (was or {}) and (inner not in one or inner not in two)):
                        self.fault(f"{key}.{inner} is gone from {path}")
                continue
            if all(isinstance(v, list) and all(isinstance(e, dict) and "id" in e for e in v) for v in (one, two, now)):
                # A list of things with ids made one, as the mended engine does: each is one device's, and none is from nowhere.
                if all(e in one or e in two for e in now):
                    continue
            self.fault(f"{key} in {path} is neither device's")


def is_note(path):
    """Whether it is one of Ai's notes, which are merged a line at a time."""
    return path.startswith("ai/") and path.endswith(".md") and not path.startswith("ai/skills/") and path != "ai/SOUL.md"


def holds(path, now, wrote):
    """Whether what is there now is what was written: a file to the byte, a deck or a web in what was changed."""
    if isinstance(wrote, dict):
        now = json.loads(now)
        return all(now.get(key, []) == what for key, what in wrote.items())
    return now == wrote


def within(now, other):
    """Whether two entries are one, where a merge writes out what stood for nothing."""
    if not isinstance(now, dict) or not isinstance(other, dict):
        return now == other
    return {k: v for k, v in now.items() if v not in (None, [], "", {}, 0, False)} == {k: v for k, v in other.items() if v not in (None, [], "", {}, 0, False)}


def bare(held):
    deck = json.loads(held)
    return {"name": deck["name"], "main": deck.get("main", []), "extra": deck.get("extra", []), "side": deck.get("side", []), "extended": json.dumps(deck.get("extended"), sort_keys=True)}


def alike(path, one, other):
    """The same document written again."""
    if one is None or other is None:
        return False
    if path.startswith("decks/"):
        return bare(one) == bare(other)
    try:
        return within(json.loads(one), json.loads(other))
    except (ValueError, AttributeError):
        return False


def normal(holds):
    """What there is, told so that two runs of the same rounds can be held together: a deck by what it is, its id being chance."""
    out = {}
    decks = []
    for path, held in holds.items():
        if path.startswith("decks/"):
            decks.append(bare(held))
        else:
            out[path] = held
    for n, deck in enumerate(sorted(decks, key=lambda deck: json.dumps(deck, sort_keys=True))):
        out[f"decks/{n}"] = json.dumps(deck, sort_keys=True).encode()
    return out


def main():
    p = argparse.ArgumentParser()
    p.add_argument("folder")
    for name in ("--home", "--classpath", "--rust", "--cut"):
        p.add_argument(name, required=True)
    p.add_argument("--seeds", default="1-5")
    p.add_argument("--rounds", type=int, default=20)
    p.add_argument("--pairs", default="kk,rk,mid")
    p.add_argument("--cuts", action="store_true")
    p.add_argument("--conflicted", action="store_true")
    p.add_argument("--mended", default="", help="the pairs in which every device merges lists of things with ids one by one")
    args = p.parse_args()
    args.folder = os.path.realpath(args.folder)
    first, _, last = args.seeds.partition("-")
    wrong = 0
    totals = {}
    for seed in range(int(first), int(last or first) + 1):
        ends = {}
        for pair in args.pairs.split(","):
            play = Play(args, seed, pair)
            try:
                play.play()
            except Fault as why:
                play.fault(str(why))
            finally:
                for d in play.devices:
                    if d.proc and d.proc.poll() is None:
                        d.proc.kill()
            ends[pair] = play
            count = totals.setdefault(pair, [0, 0])
            count[0] += max(0, len(play.after) - 1)
            count[1] += len(play.wrong)
            print(f"seed {seed} {pair}: {max(0, len(play.after) - 1)} rounds, {play.checks} things written, {len(play.wrong)} wrong" + (f", settings sent again {play.echoes} times" if play.echoes else "") + (f", games lost {play.dropped} of {play.dropped + len(play.games)}" if play.dropped else ""), flush=True)
            for what in play.wrong[:8]:
                print("   ", what[:400], flush=True)
            if pair != "kk":
                wrong += len(play.wrong)
        if "kk" in ends and not args.cuts and not args.mended:
            for pair, play in ends.items():
                if pair == "undo":
                    continue
                for n, (one, other) in enumerate(zip(ends["kk"].after, play.after)):
                    differ = [q for q in sorted(set(one) | set(other)) if one.get(q) != other.get(q)]
                    if differ:
                        wrong += 1
                        print(f"seed {seed}: {pair} is not kk after round {n - 1}: {differ[:6]}", flush=True)
                        for q in differ[:2]:
                            print("      kk ", (one.get(q) or b"nothing")[:300])
                            print(f"      {pair} ", (other.get(q) or b"nothing")[:300])
                        break
    print("rounds and faults:", ", ".join(f"{pair} {n} and {bad}" for pair, (n, bad) in totals.items()))
    sys.exit(1 if wrong else 0)


if __name__ == "__main__":
    main()
