#!/usr/bin/env python3
"""The two apps at one table for two: one hosts, the other joins by its pair code, each in a program of its own.

    tools/rewrite/pair-duel.py [--kotlin DIR | --before DIR] --rust DIR [--host other|rust|both] [--duels N] [--seed N] [--out DIR]

`--kotlin` is a tree whose `app/` is Kotlin's side, today's or an older release's (`git worktree add <dir> neue-v1.3.6`);
`PairActorTest.kt` is put into it, so not the tree you work in. `--before` is a checkout of an older commit of the Rust app, played by
its own `duel_pair.rs`. `--rust` is the checkout whose `rust/` is the other side. Each side
is a test that does as it is told over a socket (`PairActorTest`, `duel_pair.rs`). Between the two stands this script, as a wire:
it hands the guest the host's own code with the wire's port in it, reads every message on its way, cuts the line, and puts in
messages neither app knows. With neither of the two both ends are the Rust app of `--rust`.

After every game comes the next where both apps know of a match: a match of three first, then after most of the random duels. An app
of before is dealt the next game by a host that knows of it, and offers none as the host.

After every step it holds that both show one table and one log, that each side reads the other's messages and would write them
back the same, and that nothing sent to the guest names a card the guest may not see, or the duel's seed.
"""

import argparse
import json
import os
import random
import re
import shutil
import socket
import struct
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ACTOR = "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/duel/PairActorTest.kt"
PATIENCE = float(os.environ.get("PAIR_PATIENCE", "15"))
KNOWN = {
    "guest": {"hello", "intent", "takeback", "windows", "bye", "look", "next", "played"},
    "host": {"welcome", "update", "refused", "rejected", "bye", "played"},
}
# All that a guest may be told of a match: numbers and yes or no, never a card.
SCORE = {"bestOf", "games", "wins", "siding", "chooser", "sided", "first"}


class Fault(Exception):
    pass


def alphabet(tree):
    text = open(os.path.join(tree, "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/duel/net/PairCode.kt")).read()
    return re.search(r'ALPHABET\s*=\s*"([^"]+)"', text).group(1)


class Code:
    """A pair code: four bytes of address, two of port, two of secret, thirteen digits of five bits."""

    def __init__(self, digits):
        self.digits = digits

    def read(self, code):
        plain = code.replace("-", "")
        n = 0
        for ch in plain:
            n = n * 32 + self.digits.index(ch)
        spare = len(plain) * 5 - 64
        return ".".join(str(b) for b in struct.pack(">Q", n >> 0)[0:4]), (n >> 16) & 0xFFFF, n & 0xFFFF, spare

    def write(self, host, port, secret):
        n = struct.unpack(">I", socket.inet_aton(host))[0] << 32 | port << 16 | secret
        out = ""
        for _ in range(13):
            out, n = self.digits[n & 31] + out, n >> 5
        return f"{out[:4]}-{out[4:8]}-{out[8:]}"


class Wire:
    """What stands between the guest and the host: every message on its way, in order."""

    def __init__(self, host, port):
        self.to = (host, port)
        self.listener = socket.create_server(("127.0.0.1", 0))
        self.port = self.listener.getsockname()[1]
        self.sent = []  # (from, text)
        self.pairs = []
        self.lock = threading.Lock()
        threading.Thread(target=self.serve, daemon=True).start()

    def serve(self):
        while True:
            try:
                guest, _ = self.listener.accept()
            except OSError:
                return
            try:
                host = socket.create_connection(self.to, timeout=5)
                host.settimeout(None)
            except OSError:
                guest.close()
                continue
            self.pairs.append((guest, host))
            threading.Thread(target=self.carry, args=("guest", guest, host), daemon=True).start()
            threading.Thread(target=self.carry, args=("host", host, guest), daemon=True).start()

    def carry(self, who, source, sink):
        def exactly(n):
            got = b""
            while len(got) < n:
                more = source.recv(n - len(got))
                if not more:
                    raise OSError("ended")
                got += more
            return got

        try:
            while True:
                head = exactly(4)
                body = exactly(struct.unpack(">I", head)[0])
                text = body.decode("utf-8")
                if WRONG and who == "host":
                    text = spoil(WRONG[0], text)
                    if text is None:
                        continue
                    body = text.encode("utf-8")
                    head = struct.pack(">I", len(body))
                with self.lock:
                    self.sent.append((who, text))
                    sink.sendall(head + body)
        except OSError:
            pass
        for s in (source, sink):
            try:
                s.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass

    def put(self, who, text):
        """A message as if [who] had sent it."""
        guest, host = self.pairs[-1]
        body = text.encode("utf-8")
        with self.lock:
            (host if who == "guest" else guest).sendall(struct.pack(">I", len(body)) + body)

    def cut(self):
        for s in self.pairs[-1]:
            try:
                s.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass

    def close(self):
        self.listener.close()
        if self.pairs:
            self.cut()


class Actor:
    """One of the two apps, told what to do; `old` where it is from before there were matches between two devices."""

    def __init__(self, conn, app, old):
        self.conn, self.app, self.old = conn, app, old
        self.lines = conn.makefile("r", encoding="utf-8")
        self.lines.readline()

    def tell(self, do, **more):
        self.conn.sendall((json.dumps({"do": do, **more}) + "\n").encode())
        line = self.lines.readline()
        if not line:
            raise Fault(f"{self.app} ended at {do} {more}")
        said = json.loads(line)
        if "threw" in said:
            raise Fault(f"{self.app} threw at {do} {more}: {said['threw']}")
        return said


def start(args, out):
    """Both programs, each at a door of its own, by which this script knows which is which."""
    env = dict(os.environ)
    env.pop("ANDROID_HOME", None), env.pop("ANDROID_SDK_ROOT", None)
    doors, running = {}, {}

    def program(app, command, tree):
        doors[app] = socket.create_server(("127.0.0.1", 0))
        doors[app].settimeout(5)
        running[app] = subprocess.Popen(command, cwd=tree, env=dict(env, NEUE_PAIR=str(doors[app].getsockname()[1])),
                                        stdout=open(f"{out}/{app.replace(' ', '-')}.log", "w"), stderr=subprocess.STDOUT)

    cargo = ["cargo", "test", "-q", "-p", "neue-pages", "--test", "duel_pair", "--", "--nocapture"]
    program("rust", cargo, os.path.join(args.rust, "rust"))
    if args.kotlin:
        shutil.copyfile(os.path.join(HERE, "PairActorTest.kt"), os.path.join(args.kotlin, ACTOR))
        program("kotlin", [os.path.join(args.kotlin, "tools/rewrite/neue-tests.sh"), "*PairActorTest"], args.kotlin)
    elif args.before:
        program(BEFORE, cargo, os.path.join(args.before, "rust"))
    else:
        program(AGAIN, cargo, os.path.join(args.rust, "rust"))
    actors, until = {}, time.time() + args.wait
    while len(actors) < 2:
        for app in [app for app in doors if app not in actors]:
            try:
                conn, _ = doors[app].accept()
            except TimeoutError:
                if running[app].poll() is not None or time.time() > until:
                    for p in running.values():
                        p.terminate()
                    sys.exit(f"{app} did not come to the table; see {out}")
                continue
            conn.settimeout(120)
            actors[app] = Actor(conn, app, app in ("kotlin", BEFORE))
    return actors, list(running.values())


def codes(x):
    """Every card's number in a message, wherever it stands."""
    if isinstance(x, dict):
        for k, v in x.items():
            if k == "code" and isinstance(v, int) and v:
                yield v
            else:
                yield from codes(v)
    elif isinstance(x, list):
        for v in x:
            yield from codes(v)


def cards(x):
    """Every card in a message, seen or not."""
    if isinstance(x, dict):
        if "ref" in x and "code" in x:
            yield x
        x = list(x.values())
    for v in x if isinstance(x, list) else []:
        yield from cards(v)


def spoil(wrong, text):
    """An update with one thing wrong in it, or none at all: what this script has to notice."""
    message = json.loads(text)
    if wrong == "siding":
        if message.get("match"):
            message["match"]["main"] = [900000001]
        return json.dumps(message, separators=(",", ":"), ensure_ascii=False)
    if message["t"] != "update" or message["cursor"] < 8:
        return text
    if wrong == "drop":
        return None
    hidden = next((c for c in cards(message["view"]["seats"][0]["hand"]) if c.get("code") is None), None)
    if wrong == "leak" and hidden:
        hidden["code"] = 900000001
    if wrong == "number" and hidden:
        hidden["ref"] = 7
    if wrong == "life":
        message["view"]["seats"][0]["lp"] += 100
    if wrong == "words" and message.get("lines"):
        message["lines"][-1]["text"] += "."
    return json.dumps(message, separators=(",", ":"), ensure_ascii=False)


def same(a, b):
    """The same message, a field left out being the field at what it starts as (null, false, empty), and one an older app has
    no word for (`--newer`) left out of it."""
    if isinstance(a, dict) and isinstance(b, dict):
        return all(k in NEWER or same(a.get(k), b.get(k)) for k in a.keys() | b.keys())
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(map(same, a, b))
    return a == b or (not a and not b)


class Pair:
    """One table: a host and a guest, and what was seen of it."""

    def __init__(self, host, guest, code, names, rng):
        self.host, self.guest, self.code, self.names, self.rng = host, guest, code, names, rng
        self.did, self.missed, self.read, self.wire = [], [], 0, None
        self.visible, self.ever, self.refused, self.steps = set(), set(), [], 0
        self.seed, self.old = None, host.old or guest.old

    def open(self, roll=False, decks=(0, 1), windows=("activations", "activations")):
        for who, deck, w, name in ((self.host, decks[0], windows[0], "Aster"), (self.guest, decks[1], windows[1], "Birch")):
            who.tell("reset", deck=deck, name=name, roll=roll, windows=w, side=SIDE)
        self.host.tell("host")
        h = self.until(lambda: (lambda s: s if s.get("code") else None)(self.host.tell("state")), "the host's code")
        at, port, secret, _ = self.code.read(h["code"])
        if self.code.write(at, port, secret) != h["code"]:
            raise Fault(f"the code {h['code']} is not the one its address, port and secret make")
        self.wire = Wire(at, port)
        self.join = self.code.write("127.0.0.1", self.wire.port, secret)
        self.guest.tell("join", code=self.join)
        self.until(lambda: self.guest.tell("state").get("table"), "the guest's first table")
        self.settle("the table opens")

    def until(self, what, name):
        end = time.time() + PATIENCE
        while time.time() < end:
            got = what()
            if got:
                return got
            time.sleep(0.01)
        raise Fault(f"{name} never came; host {self.brief(self.host)}, guest {self.brief(self.guest)}")

    @staticmethod
    def brief(who):
        s = who.tell("state")
        return {k: s.get(k) for k in ("problem", "status", "waiting", "asked", "cursor", "left", "role")}

    def settle(self, step):
        """Both show one table, and what was sent was read and hid what it should."""
        end, h, g, since = time.time() + PATIENCE, None, None, None
        while time.time() < end:
            h, g = self.host.tell("state"), self.guest.tell("state")
            if all(h.get(k) == g.get(k) for k in ("waiting", "lines")) and shown(h, g) == shown(g, h):
                if since is None:
                    since = len(self.wire.sent)
                elif since == len(self.wire.sent):
                    break
                else:
                    since = len(self.wire.sent)
            else:
                since = None
            time.sleep(0.004)
        else:
            raise Fault(f"after {step}: " + differ(h, g))
        self.steps += 1
        now = set(h["visible"])
        self.ever |= now | self.visible
        self.sent(step, now, h["seed"])
        self.visible = now
        return h, g

    def sent(self, step, now, seed):
        new, self.read = self.wire.sent[self.read:], len(self.wire.sent)
        another, self.seed = self.seed not in (None, seed), seed
        for who, text in new:
            message = json.loads(text)
            if another and message["t"] == "update" and (message.get("lines") or [{}])[0].get("i") == 0:
                # Another game: what was seen of the one before is nothing to it.
                another, self.visible, self.ever = False, set(), set(now)
            for kind in [message["t"]] + [a["t"] for a in message.get("actions", [])]:
                KINDS[kind] = KINDS.get(kind, 0) + 1
            if message["t"] not in KNOWN[who]:
                raise Fault(f"after {step}: {who} sent {message['t']}")
            stands = (message.get("match") or {}) if who == "host" else {}
            said = [x for v in stands.values() for x in (v if isinstance(v, list) else [v])]
            if set(stands) - SCORE or len(said) > 9 or any(x is not None and (not isinstance(x, int) or x > 99) for x in said):
                raise Fault(f"HIDDEN after {step}: the guest was sent more of a match than how it stands: {stands}")
            reader = self.host if who == "guest" else self.guest
            again = reader.tell("read", text=text).get("again")
            if again is None and message["t"] in NEWER:
                continue
            if again is None:
                raise Fault(f"after {step}: {reader.app} cannot read {text[:600]}")
            if not same(message, json.loads(again)):
                raise Fault(f"after {step}: {reader.app} reads {text[:900]}\nas {again[:900]}")
            if message["t"] == "refused":
                self.refused.append(message["reason"])
            if who == "guest":
                continue
            if message.get("deck"):
                named = [(self.names.get(str(c), ""), c) for c in message["deck"]]
                if named != sorted(named):
                    raise Fault(f"HIDDEN after {step}: the guest was sent its Deck in an order that is not its names'")
                self.ever |= set(message["deck"])
            bare = [c for c in cards(message) if c.get("code") is None and c["ref"] >= 0]
            if bare:
                raise Fault(f"HIDDEN after {step}: the guest was sent a card it may not see by its own number: {bare[0]}")
            told = set(codes(message)) - now - self.visible
            if told:
                raise Fault(f"HIDDEN after {step}: the guest was sent {[self.names.get(str(c), c) for c in told]}")
            if len(str(seed)) > 6 and str(seed) in text:
                raise Fault(f"HIDDEN after {step}: the guest was sent the seed")
            # A card shown to both is named in the line that shows it, and in no other once it is hidden again.
            for line in message.get("lines", []):
                if " reveals " in line["text"]:
                    self.ever |= {int(c) for c, name in self.names.items() if says(line["text"], name)}
            for c, name in self.names.items():
                if says(text, name) and int(c) not in self.ever:
                    raise Fault(f"HIDDEN after {step}: the guest was sent the name {name}")

    def do(self, who, do, **more):
        side = self.host if who == "H" else self.guest
        step = f"{who} {do} {more}"
        self.did.append(step)
        before = len(self.wire.sent)
        said = side.tell(do, **more)
        if who == "G" and said.get("ok") and do not in ("state", "anyway"):
            self.answered(before)
        if not said.get("ok"):
            self.missed.append(f"{step}: {said.get('problem')}")
        h, g = self.settle(step)
        return said, h, g

    def answered(self, before):
        """A guest's message is answered before the tables are compared, or the two agree on the table before it."""
        end = time.time() + 1.5
        while time.time() < end:
            sent = self.wire.sent[before:]
            asks = [i for i, (w, _) in enumerate(sent) if w == "guest"]
            if asks and any(w == "host" for w, _ in sent[asks[-1]:]):
                return
            if not asks and time.time() > end - 1.45:
                return
            time.sleep(0.002)

    def close(self):
        for who in (self.guest, self.host):
            who.tell("leave")
        if self.wire:
            self.wire.close()


def says(text, name):
    return name in text and re.search(rf"{re.escape(name)}(?!\w)", text) is not None


def shown(state, other):
    """The table without what a guest is told in a word of its own: whose answer is awaited (`waiting`), and what is in the
    guest's own Deck while that lies open there, which is counted and not compared."""
    rows, others = ([x for x in (s.get("table") or "").split("\n") if not x.startswith("window ")] for s in (state, other))
    if len(rows) > 2 and len(others) > 2:
        deck, theirs = (re.search(r" d (\S*) x ", r[1]).group(1).split(",") for r in (rows, others))
        if "0" not in deck or "0" not in theirs:
            rows[1] = re.sub(r" d \S* x ", f" d {len(deck)} x ", rows[1])
    return rows


def differ(h, g):
    out = []
    if h.get("waiting") != g.get("waiting"):
        out.append(f"the host waits for seat {h.get('waiting')}, the guest shows {g.get('waiting')}")
    for k in ("table", "lines"):
        a, b = (shown(s, o) if k == "table" else s.get(k) or [] for s, o in ((h, g), (g, h)))
        if a == b:
            continue
        for i in range(max(len(a), len(b))):
            x, y = (s[i] if i < len(s) else "nothing" for s in (a, b))
            if x != y:
                out.append(f"the {k} differ at {i}:\n  host  {x}\n  guest {y}")
                break
    return "\n".join(out) or "messages never stopped"


def field(state, name):
    return next((x[len(name) + 1:] for x in state["table"].split("\n") if x.startswith(name + " ")), "")


def scripted(p):
    """The things a duel for two holds, one after another, each seen to have happened."""
    def must(ok, what):
        if not ok:
            raise Fault(f"{what}; host {p.brief(p.host)}, guest {p.brief(p.guest)}, table\n{p.host.tell('state').get('table')}")

    p.open(roll=True)
    rolls = 0
    while True:
        _, h, g = p.do("H", "throw")
        _, h, g = p.do("G", "throw")
        rolls += 1
        if h.get("winner") is not None:
            break
        must(rolls < 30, "the opening roll never ended")
    winner = "HG"[h["winner"]]
    _, h, g = p.do(winner, "first", yes=winner == "H")
    must(not h["opening"], "nobody goes first after the roll")
    must(h["active"] == 0, "the seat chosen is not the one that goes first")
    must(h["turn"] == 1, "not turn one")
    # Set and summon from the hand; the guest may not know what was Set.
    for line in ("m1", "e h1 s1", "s h1 m2", "say Good luck; and have fun", "lp -500", "coin", "die"):
        said, h, g = p.do("H", "line", text=line)
        must(said["ok"], f"the host's {line} was not taken: {said['problem']}")
        clear(p)
    p.do("G", "say", text="You too — “ready”")
    must(any("ready" in x for x in p.host.tell("state")["lines"]), "the guest's words did not come")
    # The guest asks for a phase that is the host's: a proposal, declined, then taken.
    said, h, g = p.do("G", "line", text="bp")
    if field(h, "proposal") != "null":
        _, h, g = p.do("H", "propose", yes=False)
        must(field(h, "proposal") == "null", "a declined ask still stands")
        p.do("G", "line", text="bp")
        _, h, g = p.do("H", "propose", yes=True)
    _, h, g = p.do("H", "line", text="end")
    if h["active"] == 0:
        clear(p)
        _, h, g = p.do("H", "line", text="end")
    must(h["active"] == 1, "the guest's turn did not come")
    for line in ("d", "m1", "s h1 m2", "e h1", "counter m2 +2", "e h1 s3", "lp opp -300"):
        said, h, g = p.do("G", "line", text=line)
        clear(p)
    # A search and a reveal: seen for the moment.
    p.do("G", "line", text="reveal h1")
    p.do("G", "line", text="look 3")
    p.do("G", "line", text="close")
    p.do("G", "line", text="excavate 2")
    p.do("G", "line", text="close")
    p.do("G", "line", text="mill 2")
    p.do("G", "line", text="gy1 to hand")
    p.do("G", "line", text="gy1 to deck top")
    # The guest's own Deck laid open, a card of it taken by name, and shut.
    p.do("G", "deck", yes=True)
    p.do("G", "deck", yes=False)
    for name in ("Example Scout", "Example Pawn", "Example Snare", "Example Ward"):
        p.do("G", "line", text=f"{name} to hand")
    p.do("G", "line", text="shuffle")
    # A chain: the guest activates, the host is asked, answers with a card of its own, and it resolves.
    h = chains(p, must, "G", ("a s3", "a h1", "a h2", "a h3"))
    must(field(h, "window") == "1 0", "no response was asked for an activation")
    p.do("H", "respond", yes=True)
    chains(p, must, "H", ("a s1", "a h1", "a h2", "a h3"))
    clear(p)
    p.do("G", "line", text="resolve all")
    clear(p)
    p.do("H", "line", text="resolve all")
    clear(p)
    # Again, and passed this time.
    h = chains(p, must, "G", ("a m2", "a h1", "a h2", "a h3"))
    must(field(h, "window") == "1 0", "no response was asked for the second activation")
    _, h, g = p.do("H", "respond", yes=False)
    must(field(h, "window") == "null null", "a pass left the window open")
    p.do("G", "line", text="resolve all")
    clear(p)
    # Taking a move back: refused, then allowed.
    _, h, g = p.do("G", "line", text="lp -700")
    lp = field(h, "turn"), h["table"]
    p.do("G", "undo")
    p.until(lambda: p.host.tell("state").get("asked") is not None, "the ask to take a move back")
    _, h, g = p.do("H", "answer", yes=False)
    must(h["table"] == lp[1], "a take-back refused changed the table")
    p.do("G", "undo")
    p.until(lambda: p.host.tell("state").get("asked") is not None, "the second ask")
    _, h, g = p.do("H", "answer", yes=True)
    must(h["table"] != lp[1], "a take-back allowed changed nothing")
    # And the host's own.
    p.do("H", "line", text="lp -100")
    p.do("H", "undo")
    p.until(lambda: p.guest.tell("state").get("asked") is not None, "the host's ask to take a move back")
    p.do("G", "answer", yes=True)
    # The line drops, and the guest comes back to the seat it held.
    p.wire.cut()
    time.sleep(0.3)
    p.did.append("cut")
    line_back(p)
    said, h, g = p.do("G", "line", text="lp -50")
    must(said["ok"], "the guest that came back may not move")
    clear(p)
    # The host's app ends with no word to anybody. It opens the table again where it was, and the guest comes back to its seat.
    if not p.host.old:
        was = p.host.tell("state")["table"]
        p.host.tell("ends")
        p.wire.cut()
        time.sleep(0.3)
        p.did.append("the host's app ends")
        must(p.host.tell("again")["ok"], "the table is not opened again")
        line_back(p)
        must(p.host.tell("state")["table"] == was, "the duel is not the one it was")
        said, h, g = p.do("G", "line", text="lp -60")
        must(said["ok"], "the guest that came back to a host started again may not move")
        clear(p)
    # Messages neither app knows, both ways, and an old one with a field nobody knows.
    unknown(p)
    p.do("G", "line", text="end")
    clear(p)
    _, h, g = p.do("H", "line", text="lp opp -8000")
    _, h, g = p.do("G", "line", text="lp -8000") if h["table"].split("\n")[1][:2] != "0 " else (None, h, g)
    must(any(x.split(" ")[0] in ("0",) for x in h["table"].split("\n")[:2]), "nobody's life points are gone")
    # One side leaves: the other is told.
    p.guest.tell("leave")
    p.until(lambda: "left the table" in (p.host.tell("state").get("status") or ""), "word that the guest left")
    p.close()


def stands(p, who):
    """What a side's page says of the match: its line, who is ready, and what it offers. An app of before says nothing."""
    side = p.host if who == "H" else p.guest
    return side.tell("match") if not side.old else {}


def another(p, rng, sided=(0, 0)):
    """The next game, both ready with so many cards sided; an app of before has no word in it. Whether it was dealt."""
    if not stands(p, "H").get("offered"):
        if not p.guest.old and stands(p, "G").get("offered"):
            raise Fault("the guest is offered a game that the host is not")
        return False
    was = p.host.tell("state")["seed"]
    sides = [("H", sided[0])] + ([] if p.old else [("G", sided[1])])
    rng.shuffle(sides)
    for who, n in sides:
        s = stands(p, who)
        if s.get("chooses"):
            p.do(who, "goes", yes=rng.random() < 0.5)
        said, _, _ = p.do(who, "side" if n and s.get("sides") else "next", n=n)
        if not said["ok"]:
            raise Fault(f"{who} could not be ready: {said.get('problem')}; {stands(p, who)}")
    p.until(lambda: p.host.tell("state")["seed"] != was, "the next game")
    _, _ = p.settle("the next game")
    return True


def match(p):
    """A match of three and all that may happen between its games."""
    def must(ok, what):
        if not ok:
            raise Fault(f"{what}; host {p.brief(p.host)} {stands(p, 'H')}, guest {p.brief(p.guest)}")

    def loses(who):
        p.do(who, "line", text="lp -99999")
        clear(p)

    p.open()
    clear(p)
    brought = [] if p.host.old else p.host.tell("decks")["main"]
    # How many cards of each deck dealt now were not in it as it was brought.
    came = lambda: [sum(c not in was for c in now) for was, now in zip(brought, p.host.tell("decks")["main"])]
    p.do("H", "line", text="s h1 m2")
    clear(p)
    loses("G")
    if p.host.old:
        must(not stands(p, "G").get("offered"), "a host of before is thought to have a next game")
        return p.close()
    must(stands(p, "H").get("offered"), "no next game is offered to the host")
    if p.old:
        must(not stands(p, "H").get("sides"), "a deck is sided against an app that cannot side its own")
        for who in "GH":
            must(another(p, p.rng), "no next game with an app of before")
            clear(p)
            loses(who)
        p.guest.tell("leave")
        p.until(lambda: "left" in (p.host.tell("state").get("status") or ""), "word that the guest left")
        return p.close()
    says = lambda who, words: must(words in (stands(p, who).get("says") or ""), f"{who} is not told {words!r}")
    says("H", "1–0 to you, game 2 of 3")
    says("G", "game 2 of 3")
    must(stands(p, "G").get("chooses") and not stands(p, "H").get("chooses"), "the loser alone chooses")
    # The guest is ready with a card that it did not bring: refused to it, and nothing else happens.
    p.do("H", "side", n=2)
    must(stands(p, "H")["sided"], "the host's own deck is not sided")
    before = len(p.refused)
    hello = json.loads(next(t for w, t in p.wire.sent if json.loads(t)["t"] == "hello"))
    wrong = {k: hello.get(k) or [] for k in ("main", "extra", "side")}
    p.wire.put("guest", json.dumps({"t": "next", "game": 2, "ready": True, **wrong, "main": wrong["main"][1:] + [1]}))
    p.until(lambda: p.settle("a deck nobody brought") and len(p.refused) > before, "the refusal")
    must(p.host.tell("state")["turn"] == 1 and stands(p, "H").get("offered"), "a deck nobody brought was dealt")
    # The line falls while the guest sides, and the host's ready stands.
    p.do("G", "goes", yes=False)
    p.wire.cut()
    p.did.append("cut")
    line_back(p)
    says("G", "game 2 of 3")
    p.do("G", "goes", yes=False)
    p.do("G", "side", n=1)
    _, h, _ = p.do("H", "state")
    must(h["active"] == 0 and h["turn"] == 1 and not stands(p, "H").get("offered"), "game 2 was not dealt as the guest chose")
    must(came() == [2, 1], f"{came()} cards were sided in, for 2 and 1")
    # What the guest did in the last game was still on its way as this one was dealt.
    before = len(p.refused)
    p.wire.put("guest", json.dumps({"t": "intent", "seq": 900, "actions": [{"t": "concede", "seat": 1}], "seen": h["cursor"], "game": 1}))
    p.until(lambda: p.settle("a move of the last game") and len(p.refused) > before, "the refusal of a move of the last game")
    must(field(p.host.tell("state"), "conceded") == "null", "a move of the last game was made in this one")
    # An end taken back: the game goes on, and nobody is ready any more.
    clear(p)
    loses("H")
    p.do("G", "next")
    p.do("H", "undo")
    p.until(lambda: p.guest.tell("state").get("asked") is not None, "the ask to take the end back")
    _, h, _ = p.do("G", "answer", yes=True)
    must(not any(stands(p, who).get("offered") for who in "HG"), "an end taken back still offers a game")
    clear(p)
    loses("H")
    says("H", "1–1, game 3 of 3")
    must(stands(p, "H").get("chooses"), "the loser alone chooses")
    p.do("G", "next")
    p.do("G", "unready")
    must(another(p, p.rng, (1, 0)), "no third game")
    clear(p)
    loses("G")
    says("H", "You won the match 2–1")
    says("G", "won the match 2–1")
    p.do("G", "played")
    p.do("H", "played")
    must(another(p, p.rng), "no other match")
    clear(p)
    must(came() == [0, 0], "another match is not begun with the decks as they were brought")
    loses("H")
    # One side leaves between the games.
    p.guest.tell("leave")
    p.until(lambda: "left the table" in (p.host.tell("state").get("status") or ""), "word that the guest left")
    p.close()


def chains(p, must, who, lines):
    """The first of these that puts a card on the chain: which one can depends on the hand dealt."""
    links = lambda s: [x.split(" ")[0] for x in field(s, "chain").split(",") if x]
    before = links(p.host.tell("state"))
    for line in lines:
        _, h, _ = p.do(who, "line", text=line)
        if len(links(h)) > len(before):
            must(links(h)[-1] == ("0" if who == "H" else "1"), "the new link is not the one who activated's")
            return h
    must(False, f"{who} could activate nothing")


def line_back(p):
    until = time.time() + PATIENCE
    n = len(p.wire.pairs)
    while time.time() < until and len(p.wire.pairs) == n:
        s = p.guest.tell("state")
        if s.get("left") or "again" in (s.get("status") or ""):
            p.guest.tell("join", code=p.join)
            time.sleep(0.3)
        time.sleep(0.02)
    if len(p.wire.pairs) == n:
        raise Fault(f"the guest never dialled again: {p.brief(p.guest)}")
    p.settle("the line came back")


def unknown(p):
    for text in ('{"t":"look","seat":1,"cards":[1,2,3]}', '{"t":"look"}', '{"t":"nobody-knows-this","a":{"b":[null,1.5]}}',
                 '{"t":"intent","seq":999,"actions":[{"t":"nobody-knows-this","seat":1}]}'):
        for who in ("guest", "host"):
            p.wire.put(who, text)
    p.do("G", "line", text="lp -10")
    # The last update again with fields and a line's field nobody knows.
    last = json.loads([t for w, t in p.wire.sent if w == "host" and json.loads(t)["t"] == "update"][-1])
    last["looks"], last["view"]["unheard"] = {"a": 1}, [1]
    p.wire.put("host", json.dumps(last))
    p.wire.put("guest", json.dumps({"t": "windows", "windows": "activations", "deck": [1, 2]}))
    p.settle("fields nobody knows")
    p.do("H", "line", text="lp -10")
    clear(p)


def clear(p, to=None):
    """Whatever is asked of somebody is answered, so the next step may come: `to`'s, who moves on and does not pass. Where both are asked
    after every move, a Pass is a move too and asks the other one again, without end."""
    for _ in range(12):
        h = p.host.tell("state")
        window, proposal = field(h, "window"), field(h, "proposal")
        if window != "null null" and int(window.split()[1]) == to:
            return
        if window != "null null":
            p.do("HG"[int(window.split()[1])], "respond", yes=False)
        elif proposal != "null":
            p.do("GH"[int(proposal.split()[0])], "propose", yes=True)
        else:
            return


def moves(rng, h, seat, names):
    """A line that may well be taken: it names zones that hold a card, and now and then one that does not."""
    table = h["table"].split("\n")
    held = [re.match(r"(-?\d+) h (.*?) d .*? x .*? g (.*) b (.*) m (.*) s (.*) f ", table[i]).groups() for i in (seat, 1 - seat)]
    (_, hand, gy, _, mine, spells), (_, _, _, _, theirs, _) = held
    n = rng.randint
    h1 = lambda: n(1, max(1, len(hand.split(",")) if hand else 1))
    full = lambda zones, want: ([i + 1 for i, z in enumerate(zones.split("|")) if (z != "-") == want] or [n(1, 5)])
    m, om, sp, free, room = (rng.choice(x) for x in (full(mine, True), full(theirs, True), full(spells, True), full(mine, False), full(spells, False)))
    in_gy = n(1, gy.count("[") or 1)
    lines = {
        5: [f"s h{h1()} m{free}", f"e h{h1()} s{room}", f"o h{h1()} m{free}", f"a h{h1()}", f"u h{h1()}", "resolve all", f"a m{m} om{om}",
            "end", "next", "d"],
        3: [f"a s{sp}", f"a m{m}", f"g m{m}", f"g h{h1()}", f"b h{h1()} down", f"a m{m} direct", f"t om{om}", "resolve", "bp", "m2",
            "lp -700", "lp opp -900", f"gy{in_gy} to hand", f"b gy{in_gy}", f"{rng.choice(names)} to hand", "look 3", "excavate 2", "mill 1"],
        1: ["close", "shuffle", "coin", "dice", "token", f"reveal h{h1()}", f"counter m{m} +1", f"h{h1()} to deck bottom", f"m{m} to hand",
            f"m{m} to m{free}", "lp opp /2", "random oh to gy", f"k h{h1()} h{h1()}", "ep", "think", "swap", "lock synchro only", "unlock 1",
            f"s h{h1()} m{free}; e h{h1()} s{room}", f"use h{h1()}", "resolve by shortcut", "negate 1", f"g m{m} om{om}", "discard random",
            f"h{h1()} to m{om}", f"attach h{h1()} to m{m}", "note a thing to remember", "ruling e4: no free zone", f"place h{h1()} in s{room}",
            f"m{m} to om{n(1, 5)}", "activate Example", f"s h{h1()} m{m}", f"b gy1 gy{in_gy}", "banish random ex down", "s h9 m9"],
    }
    return rng.choice(rng.choices(list(lines.values()), weights=list(lines))[0])


def plays(p, rng, steps, kinds):
    """So many steps at random, both sides moving, asking, answering and falling off the line now and then."""
    taken = 0
    for _ in range(steps):
        h = p.host.tell("state")
        window, proposal = field(h, "window"), field(h, "proposal")
        odds = rng.random()
        asked = next((w for w, s in (("H", h), ("G", p.guest.tell("state"))) if s.get("asked") is not None), None)
        if asked:
            p.do(asked, "answer", yes=odds < 0.6)
        elif window != "null null" and odds < 0.85:
            p.do("HG"[int(window.split()[1])], "respond", yes=odds < 0.35)
        elif proposal != "null" and odds < 0.85:
            p.do("GH"[int(proposal.split()[0])], "propose", yes=odds < 0.6)
        elif odds < 0.03:
            p.wire.cut()
            p.did.append("cut")
            line_back(p)
        elif odds < 0.07:
            p.do(rng.choice("HG"), "undo")
        elif odds < 0.09:
            p.do(rng.choice("HG"), "say", text=rng.choice(["hm", "ok?", "that’s it", "…", "é 日本"]))
        elif odds < 0.095:
            p.do("G", "deck", yes=rng.random() < 0.6)
        elif odds < 0.10:
            p.do(rng.choice("HG"), "windows", windows=rng.choice(kinds))
        elif odds < 0.11:
            who = rng.choice("HG")
            p.do(who, "anyway")
            said, _, _ = p.do(who, "line", text="bp")
        else:
            seat = h["active"] if odds < 0.85 else 1 - h["active"]
            said, _, _ = p.do("HG"[seat], "line", text=moves(rng, h, seat, list(p.names.values())))
            taken += bool(said["ok"])
    return taken


def wander(p, rng, steps):
    """A whole duel at random, both sides moving, asking, answering and falling off the line now and then."""
    roll = rng.random() < 0.5
    kinds = ["off", "activations", "summons", "always"]
    p.open(roll=roll, decks=(rng.randrange(DECKS), rng.randrange(DECKS)), windows=(rng.choice(kinds), rng.choice(kinds)))
    h, throws = p.host.tell("state"), 0
    while roll and h.get("opening"):
        clear(p, h.get("winner") or 0)
        throws += 1
        if throws > 40:
            raise Fault(f"the opening roll never ended; host {p.brief(p.host)}, guest {p.brief(p.guest)}, table\n{h['table']}")
        if h.get("winner") is None:
            p.do("H", "throw")
            clear(p, 1)
            _, h, _ = p.do("G", "throw")
        else:
            _, h, _ = p.do("HG"[h["winner"]], "first", yes=rng.random() < 0.5)
    taken = plays(p, rng, steps, kinds)
    # Most duels are played to an end, which both then show.
    while rng.random() < 0.8:
        who = rng.choice("HG")
        clear(p, "HG".index(who))
        p.do(who, "line", text=rng.choice(["lp -99999", "concede"]))
        h = p.host.tell("state")
        if field(h, "conceded") == "null" and not any(x.startswith("0 ") for x in h["table"].split("\n")[:2]):
            raise Fault("the duel was given up or the last life points went, and nobody lost")
        p.do(rng.choice("HG"), "say", text="well played")
        # And then the next one, where there is one: shorter, for it is the going from one to the other that is new.
        if rng.random() < 0.3 or not another(p, rng, (rng.randrange(4), rng.randrange(4))):
            break
        taken += plays(p, rng, steps // 4, kinds)
    leaver, stays = (p.host, p.guest) if rng.random() < 0.5 else (p.guest, p.host)
    leaver.tell("leave")
    p.until(lambda: (lambda s: s.get("left") or s.get("role") is None or s.get("status"))(stays.tell("state")), "word that the other left")
    p.close()
    return taken


DECKS = 2
SIDE = 3
AGAIN = "rust again"
BEFORE = "rust before"
KINDS = {}
WRONG = []
NEWER = set()


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    root = os.path.normpath(os.path.join(HERE, "../.."))
    ask.add_argument("--kotlin", help="a tree of the Kotlin app, for the other end")
    ask.add_argument("--before", help="an older checkout of the Rust app, for the other end")
    ask.add_argument("--rust", default=root)
    ask.add_argument("--host", choices=("other", "rust", "both"), default="both")
    ask.add_argument("--duels", type=int, default=20)
    ask.add_argument("--only", type=int, nargs="*", help="these duels alone; 0 is the scripted one, and -1 the match of three")
    ask.add_argument("--steps", type=int, default=120)
    ask.add_argument("--seed", type=int, default=1)
    ask.add_argument("--wait", type=int, default=2400)
    ask.add_argument("--out", default="/tmp/pair-duel")
    ask.add_argument("--newer", nargs="*", default=[], help="messages and their fields that one side is too old to know")
    ask.add_argument("--wrong", choices=("leak", "number", "life", "words", "drop", "siding"),
                     help="spoil the host's messages on their way: every duel must then be at fault")
    ask.add_argument("--keep-going", action="store_true")
    args = ask.parse_args()
    if args.kotlin and args.before:
        ask.error("one other end at a time")
    args.kotlin, args.before, args.rust = (x and os.path.abspath(x) for x in (args.kotlin, args.before, args.rust))
    NEWER.update(args.newer)
    WRONG.extend([args.wrong] if args.wrong else [])
    os.makedirs(args.out, exist_ok=True)
    actors, running = start(args, args.out)
    names = actors["rust"].tell("names")["names"]
    code = Code(alphabet(args.kotlin or args.rust))
    faults, played, steps, taken, refused = 0, 0, 0, 0, {}
    progress = open(f"{args.out}/progress.txt", "w")
    another_app = next(app for app in actors if app != "rust")
    hosts = ("rust",) if another_app == AGAIN else {"both": (another_app, "rust"), "other": (another_app,), "rust": ("rust",)}[args.host]
    for who in hosts:
        other = next(app for app in actors if app != who)
        for n in args.only or range(-1, args.duels + 1):
            rng = random.Random(args.seed * 100_000 + n)
            p = Pair(actors[who], actors[other], code, names, rng)
            title = f"{who} hosts, " + {0: "the scripted duel", -1: "the match of three"}.get(n, f"duel {args.seed}/{n}")
            began = time.time()
            try:
                taken += (scripted(p) or 0) if n == 0 else (match(p) or 0) if n < 0 else wander(p, rng, args.steps)
                played += 1
            except Fault as f:
                faults += 1
                path = f"{args.out}/{who.replace(' ', '-')}-{args.seed}-{n}.txt"
                sent = "\n".join(f"{w}: {t}" for w, t in (p.wire.sent if p.wire else []))
                open(path, "w").write(f"{title}\n{f}\n\n" + "\n".join(p.did) + "\n\n" + sent)
                print(f"FAULT {title}, step {p.steps}: {f}\n  {path}", flush=True)
                if "ended at" in str(f) or not args.keep_going and faults >= 5:
                    n = None
                try:
                    p.close()
                except (Fault, OSError):
                    n = None
            steps += p.steps
            print(f"{title}: {p.steps} steps, {len(p.wire.sent) if p.wire else 0} messages, {time.time() - began:.0f} s", file=progress, flush=True)
            if n in (0, -1):
                print("".join(f"  not taken: {x}\n" for x in p.missed), end="", file=progress, flush=True)
            for r in p.refused:
                refused[r] = refused.get(r, 0) + 1
            if n is None:
                break
        else:
            continue
        break
    for a in actors.values():
        a.conn.shutdown(socket.SHUT_RDWR)
    for r in running:
        try:
            r.wait(120)
        except subprocess.TimeoutExpired:
            r.terminate()
    print(f"{played} duels held, {faults} at fault; {steps} steps compared, {taken} lines taken")
    print("  sent: " + ", ".join(f"{k} {n}" for k, n in sorted(KINDS.items(), key=lambda x: -x[1])))
    for r, n in sorted(refused.items(), key=lambda x: -x[1])[:20]:
        print(f"  refused {n}: {r}")
    return 1 if faults or played == 0 else 0


if __name__ == "__main__":
    sys.exit(main())
