"""What three devices held, thing by thing, and what the apps' own rule makes of each after they meet: for day_five.py --weeks.

A thing is a deck, a web, a line of a note, an entry of a list by its id, a pin, a game, a drill, one setting, or a file of which the newer
stays whole. From the evening before the week to its end each is held by its key and by its content. Whatever a person does is taken down as
the device held it before and after, so that it is known who wrote over what. When all have met:

- what nobody touched is as it was;
- what one device alone wrote is as it wrote it last, and so is what another wrote over having seen it;
- what two wrote not knowing of each other is one of the two. Of a deck the other is there too, as a copy; of all else it is counted, and
  whether it was kept aside, for that is the apps' rule and no fault.

Anything else is a difference. One that is known already is named by its row in docs/rust/BUGS.md and counted by itself."""
import collections
import json

import fortnight as f

COPY = " (from "


def lean(value):
    """Without what stands for nothing, which a merge writes out or leaves out."""
    if isinstance(value, dict):
        return {k: v for k, v in ((k, lean(v)) for k, v in value.items()) if v not in (None, [], "", {}) and not (v is False or v == 0 and not isinstance(v, bool))}
    return [lean(v) for v in value] if isinstance(value, list) else value


def said(value):
    return json.dumps(value, sort_keys=True)


def parts(path, held):
    """The things in a file by their keys, and the keys that stand in it twice."""
    out, twice = {}, []

    def put(key, value):
        if key in out:
            twice.append(key)
        out[key] = value

    if path.startswith("decks/"):
        put("deck", said(lean(json.loads(held))))
    elif path.startswith("webs/"):
        put("web", said(lean({k: v for k, v in json.loads(held).items() if k != "updatedAtEpochMs"})))
    elif path.startswith("prefs/"):
        for key, value in json.loads(held).items():
            if isinstance(value, dict):
                for inner, one in value.items():
                    put(f"{key}.{inner}", said(one))
            elif isinstance(value, list) and value and all(isinstance(one, dict) and "id" in one for one in value):
                for one in value:
                    put(f"{key}#{one['id']}", said(lean(one)))
            elif value not in (None, [], "", {}):
                put(key, said(value))
    elif path == f.MARKS:
        for key, value in json.loads(held).items():
            for one in value if isinstance(value, list) else []:
                put(f"{key}:{one}", "there")
    elif isinstance(f.BY_PATH.get(path), f.Entries):
        kind = f.BY_PATH[path]
        doc = kind.load(held)
        for one in kind.of(doc):
            put(f"#{kind.ident(one)}", said(lean(one)))
        if isinstance(doc, dict):
            put("the rest", said(lean({k: v for k, v in doc.items() if k not in kind.at and k not in ("updatedAt", "version") and (k, v) != ("next", 1)})))
    elif f.is_note(path):
        rest = []
        for line in held.decode().split("\n"):
            if line.startswith("- "):
                put(line, "there")
            elif line.strip():
                rest.append(line)
        put("the rest", "\n".join(rest))
    elif path.endswith(".json"):
        doc = json.loads(held)
        put("file", said(lean({k: v for k, v in doc.items() if k != "version"} if path.startswith("shootout/") else doc)))
    else:
        put("file", held)
    return out, twice


KNOWN = {
    "B1006": "put back just as it was, and gone again",
    "B1007": "one setting changed on two, and the earlier stands",
    "B1710": "a sync that broke off had taken a file, and that older version stands over the newer",
}


class Ledger:
    def __init__(self, holds):
        self.cache = {}
        self.base = self.flat(holds)
        self.paths = set(holds)
        self.writes = collections.defaultdict(list)  # (path, key): (device, what it held before, what it holds now, its number).
        self.n, self.sent, self.seen = 0, set(), collections.defaultdict(set)  # Writes by number: in the place, and on each device.
        self.whole = set()  # (device, path) deleted whole.
        self.past = collections.defaultdict(list)  # Everything a thing ever was.
        for item, value in self.base.items():
            self.past[item].append(value)
        self.ended = False  # Whether a sync broke off, by force or for a file that had not come yet.
        self.rule = collections.Counter()
        self.known = collections.Counter()
        self.held, self.bare = 0, []  # Files changed on two of which one version is nowhere.

    def flat(self, holds):
        out = {}
        for path, held in holds.items():
            at = self.cache.get(path)
            if at is None or at[0] != held:
                at = self.cache[path] = (held, parts(path, held))
            out.update({(path, key): value for key, value in at[1][0].items()})
        return out

    def synced(self, devices):
        """`devices` synced at one moment. What one that was ended, or whose cloud is late, may not have sent or taken counts as if it had:
        a write over the very words of another's is then a write over that."""
        for d in devices:
            self.sent |= self.seen[d]
        for d in devices:
            self.seen[d] |= self.sent

    def wrote(self, device, before, after):
        """Everything `device` holds otherwise than it did."""
        was, now = self.flat(before), self.flat(after)
        self.whole |= {(device, path) for path in set(before) - set(after)}
        self.whole -= {(device, path) for path in set(after) - set(before)}
        out = [item for item in set(was) | set(now) if was.get(item) != now.get(item)]
        for item in out:
            self.n += 1
            self.writes[item].append((device, was.get(item), now.get(item), self.n, frozenset(self.seen[device])))
            self.past[item].append(now.get(item))
        self.seen[device] |= {self.writes[item][-1][3] for item in out}
        return sorted(out)

    @staticmethod
    def heads(writes):
        """What was written and nobody who had seen it wrote over, each once."""
        out = []
        for at, (device, _, now, n, _) in enumerate(writes):
            over = any(other == device or was == now and n in seen for other, was, _, _, seen in writes[at + 1:])
            if not over and now not in out:
                out.append(now)
        return out

    def judge(self, holds, aside=()):
        """The differences once all hold `holds`: (what, the row that knows of it or None). `aside` is every file kept aside, as `parts` reads one."""
        now = self.flat(holds)
        out, rule, held = [], collections.Counter(), 0
        for path in holds:
            out += [(f"{path} has {key[:60]} twice", None) for key in self.cache[path][1][1]]
        copies = [value for (path, _), value in now.items() if path.startswith("decks/") and (path, "deck") not in self.base]
        copies += [was for (path, _), all_ in self.writes.items() if path.startswith("decks/") for _, was, *_ in all_ if was]
        copies = [json.loads(value) for value in copies if COPY in json.loads(value)["name"]]

        def kept(deck):
            deck = json.loads(deck)
            return any(dict(one, name=deck["name"]) == deck and one["name"].startswith(deck["name"] + COPY) for one in copies)

        for item in sorted(set(self.base) | set(self.writes) | set(now), key=str):
            path, key = item
            held += 1
            was, writes, got = self.base.get(item), self.writes.get(item, []), now.get(item)
            heads = self.heads(writes) if writes else [was]
            called = f"{path} {key[:60]}" if key not in ("deck", "web", "file") else path
            if item not in self.base and not writes:
                if f.is_note(path) and any(key.removeprefix("- ") in (v or "") for _, _, v, *_ in self.writes.get((path, "the rest"), [])):
                    continue
                new = path not in self.paths
                if path.startswith("decks/") and COPY in json.loads(got)["name"]:
                    rule["a copy of a deck changed on two"] += 1
                elif new and path.startswith(("ai/guide-recovery/", "ai/mail/")):
                    rule["a guide's original kept"] += 1
                else:
                    out.append((f"{called} came from nowhere", None))
                continue
            if got not in heads:
                others = [value for _, _, value, *_ in writes]
                if got is not None and heads == [None] and any(p == path for _, p in self.whole) and any(
                        p == path and (d, path) not in self.whole for (p, _), all_ in self.writes.items() for d, *_ in all_):
                    rule["deleted on one and changed on another: the change stands"] += 1
                    continue
                if path.startswith("ai/guides/") and got is not None and len(heads) > 1 and self.mixed(got, heads):
                    rule["a guide's part changed on two, and both are in it"] += 1
                    continue
                if key == "the rest" and f.is_note(path) and len(heads) > 1 and all((path, f"- {line.removeprefix('- ')}") in now or line in (got or "") for h in heads if h for line in h.split("\n")):
                    rule["a note's words under no dash, written on two: both are in it"] += 1
                    continue
                how = "gone" if got is None else "back" if heads == [None] else "as it was before" if got in self.past[item] else "another"
                why = None
                if got is None and any(v is None for v in self.past[item][:-1]) and self.past[item][-1] in self.past[item][:-1]:
                    why = "B1006"
                elif path.startswith("prefs/") and got in self.past[item] and len({d for d, *_ in writes}) > 1:
                    why = "B1007"
                elif self.ended and (key == "file" or path.startswith("ai/guides/")) and got in [was, *others]:
                    why = "B1710"
                wanted = " or ".join("gone" if h is None else str(h)[:160] for h in heads)
                out.append((f"{called} is {how}: {str(got)[:160]} and not {wanted}; written by {[d for d, *_ in writes] or 'nobody'}", why))
                continue
            for other in heads:
                # Changed and made again just as it was before they parted: nothing of it is lost with that.
                if other == got or other == was:
                    continue
                if path.startswith("decks/"):
                    if other is not None and not kept(other):
                        out.append((f"{called}: a version is nowhere: {other[:200]}", None))
                    rule["a deck changed on two: both are there" if other is not None else "a deck deleted on one and changed on another: it stays"] += 1
                elif other is None or got is None:
                    rule[f"{self.kind(item)}: taken out on one, changed on another"] += 1
                else:
                    last = heads[-1] == got
                    there = key == "file" and other in aside
                    rule[f"{self.kind(item)}: changed on two, the {'later' if last else 'earlier'} stands" + (", the other kept aside" if there else "")] += 1
                    if key == "file" and not there:
                        self.bare.append(f"{path}: {[(d, str(v)[-60:]) for d, _, v, *_ in writes]}, {str(got)[-60:]} stands")
        return out, rule, held

    @staticmethod
    def mixed(got, heads):
        try:
            got, heads = json.loads(got), [json.loads(h) for h in heads if h is not None]
        except ValueError:
            return False
        return isinstance(got, dict) and all(any(h.get(k) == v for h in heads) for k, v in got.items())

    @staticmethod
    def kind(item):
        path, key = item
        if path.startswith("prefs/"):
            return "a setting" if "#" not in key and not path.endswith("prep.json") else "a thing in Prep or a list of the settings"
        if path.startswith("shootout/") and path.endswith(".json"):
            return "judged hands, which are merged"
        return "a web" if path.startswith("webs/") else "a file" if key == "file" else "an entry"

    @staticmethod
    def called(item):
        """What a person would call it."""
        path, key = item
        name = {"decks": "a deck", "webs": "a web", "effects": "an effect or what is beside it", "duel": "a replay, a combo or a ruling", "present": "a presentation", "world": "a World's file",
                "shootout": "judged hands", "art": "a picture", "custom-art": "a picture", "deckversions": "a deck's version"}.get(path.split("/")[0])
        if name:
            return name
        if path.startswith("prefs/"):
            return {"games": "a game", "drills": "a drill", "events": "an event"}.get(key.replace("#", ".").split(".")[0], "a setting" if not path.endswith("prep.json") else "Prep's rest")
        if path == f.MARKS:
            return "a pin or a cold mark"
        part = path.split("/")[1]
        names = {"playbooks": "a playbook's entry", "reports": "a report", "seminars": "a seminar", "sessions": "a talk", "guides": "a guide's part", "evidence": "a number's proof",
                 "brain": "the brain's archive", "replays": "a replay, a combo or a ruling"}
        return "a line of a note" if f.is_note(path) else names.get(part, "a file of Ai's" if key == "file" else f"an entry of {part}")

    def met(self, holds, aside=()):
        """As `judge`, and from here on."""
        out, rule, held = self.judge(holds, aside)
        self.rule += rule
        self.known.update(why for _, why in out if why)
        self.held += held
        self.base, self.paths = self.flat(holds), set(holds)
        for item, value in self.base.items():
            if self.past[item][-1:] != [value]:
                self.past[item].append(value)
        self.writes.clear()
        self.sent.clear()
        self.seen.clear()
        self.whole.clear()
        self.ended = False
        return [(what, why) for what, why in out]
