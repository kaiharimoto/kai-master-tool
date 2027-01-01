"""A long evening at the Lounge, hours of it in minutes: the Rust app as it really runs, its clocks hurried (`walk_clock.c`), and eight
made-up friends in pages of real browsers, three rooms, a watcher that sees everything and one that may not.

    evening.py --rust <the program> | --kotlin <its class path> [--hours 3] [--faster 20] [--duels 20] [--engines chromium,firefox,webkit] [--keep <folder>]

At one table twenty duels are played one after another. At another a phone sleeps for four minutes and for ten, and a line drops for
twenty seconds in the middle of a move. At the third Ai sits, on a pretend model, until its day's tokens are spent. Friends come and
go, two want one name, one has the Lounge open in two tabs; the tunnel ends, and the app is closed and opened, and ended by force,
in the middle of duels. With `--faster 1 --hours 1` it is one real hour.

At a duel's first turn and after it each page is asked what it was sent, which pictures it wanted and what lies in its memory: every card has one owner,
and nobody may hold another's that were never shown. One told of in any other way than by its nine digits, as by its place in the pool, is seen by none of these looks.
Nobody meets a bound the Lounge is kept in, by name, by number or by picture, and it is
said how near the evening came to each. The next day two of them come back to their names and their decks. It needs Linux with xvfb, openbox, xdotool, a C compiler, openssl and
Playwright, and opens no way out of this machine.
"""

import argparse
import hashlib
import json
import os
import random
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "rewrite"))

import walk_pretends as pretends  # noqa: E402
from walk_app import App, fail, free, said  # noqa: E402
from walk_systems import THIS  # noqa: E402

# Read as a fraction, 910,000,128 is one that a page draws by, so that one lies in most pages' memory and is nobody's card there.
FIRST, MANY, CONTROL = 910_000_000, 1000, 40
BEGINS = 1_798_237_800  # 25 December 2026, 22:30: an evening of three hours has a midnight in it, and a new day's tokens for Ai.
# What the app may hold, in MB, and how much a page's memory may grow after its first duel.
HOLDS, GROWS = 250, 1.5
# What an evening has to have seen: always, of an app that goes, and of the Rust app that goes.
MUST = (("any", "a phone locked for 4 minutes"), ("any", "a phone locked for 10 minutes"), ("any", "a move said while the line was down"),
        ("any", "Ai's day ended"), ("goes", "after the app was closed"), ("goes", "after the app was ended by force"), ("goes", "as the app was closed is among the replays"),
        ("rust goes", "as the app was ended by force goes on"), ("rust", "a battle was settled"))
# So many numbers are laid in a page's memory for each look, to be found there.
LAID = 5
# So many cards are taken out of the pool with every deck and dealt to nobody, until half of it is gone.
TWINS = 4
# So many cards found where they should not be are a hand and no accident.
HAND = 3
SPENDS, LIMIT = 15, 900
# The most the door takes: guests never seen before in an hour, duels kept of an hour, and moves in one duel.
NEW, KEEPS, MOST = 20, 60, 10_000
# What they say when a duel ends, whole at everybody's page: a face made of three, a tone on a hand, letters from the right.
WELL_PLAYED = ("well played \U0001f468\u200d\U0001f469\u200d\U0001f467", "gg \U0001f44d\U0001f3fd", "\u05db\u05dc \u05d4\u05db\u05d1\u05d5\u05d3", "¡qué final!")


class Model(pretends.Model):
    """A player that does the same each turn: goes first, summons what is first in its hand, and ends."""

    def __init__(self):
        self.count = 0
        super().__init__()

    def says(self, ask):
        self.count += 1
        if "duel_act" not in {tool["function"]["name"] for tool in ask.get("tools", [])} or ask["messages"][-1]["role"] == "tool":
            return None
        words = str(ask["messages"][-1]["content"])
        return "duel_act", {"ops": ["go first"] if "opening roll" in words else ["draw", "end"]}


class Friends:
    """The browsers' half (`friends.js`), asked by any thread."""

    def __init__(self, url, faster):
        env = {k: v for k, v in os.environ.items() if not re.search("proxy", k, re.I)}
        self.of = subprocess.Popen(["node", str(HERE / "friends.js"), url, str(faster), str(FIRST)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env)
        self.lock, self.waits, self.count = threading.Lock(), {}, 0
        threading.Thread(target=self.reads, daemon=True).start()

    def reads(self):
        for line in self.of.stdout:
            came = json.loads(line)
            slot = self.waits.pop(came["id"])
            slot[1] = came
            slot[0].set()

    def __call__(self, *ask, most=150):
        slot = [threading.Event(), None]
        with self.lock:
            self.count += 1
            self.waits[self.count] = slot
            self.of.stdin.write(json.dumps([self.count, *ask]) + "\n")
            self.of.stdin.flush()
        if not slot[0].wait(most):
            raise Trouble(f"{ask[:3]} was never answered")
        if "why" in slot[1]:
            raise Trouble(f"{ask[:3]}: {slot[1]['why']}")
        return slot[1]["came"]


def seats(room):
    """A room's two seats; the wire leaves them out where both are empty."""
    return room.get("seats") or [{}, {}]


class Trouble(Exception):
    pass


class Evening:
    def __init__(self, app, given):
        self.app, self.given, self.faster = app, given, given.faster
        self.wall, self.steady = time.time_ns(), time.monotonic_ns()
        app.more = {} if given.kotlin else {"WALK_CLOCK_FASTER": str(self.faster), "WALK_CLOCK_WALL": str(self.wall), "WALK_CLOCK_STEADY": str(self.steady),
                    "WALK_CLOCK_BEGINS": str(BEGINS * 10**9), "TZ": "UTC", "MALLOC_ARENA_MAX": "1", "LD_PRELOAD": str(app.home / "clock.so")}
        self.failed, self.rows, self.owner, self.whole, self.pages = [], [], {}, {}, {}
        # Dealt from anywhere in the pool, so that a card that is somebody's differs from one that is nobody's yet in that alone. Those that
        # are the bits of a fraction a page draws with (910,000,128, 384 and 640, and the next ones) are never dealt.
        self.undealt = [FIRST + i for i in range(CONTROL, MANY) if (FIRST + i) % 256 > 3]
        random.shuffle(self.undealt)
        self.twins = set()
        self.strays, self.deals = [0, 0, 0], {}
        self.chance = {"hidden": [0, 0], "twin": [0, 0]}
        self.new, self.over, self.tunnels = [], [], 0
        self.finished, self.played, self.stop, self.pause, self.hold = 0, {}, False, threading.Event(), threading.Event()
        self.lock, self.dealing, self.busy = threading.RLock(), threading.Lock(), 0
        self.flows, self.friends, self.saw, self.tables = threading.Event(), None, set(), []
        self.flows.set()

    # ---- time and what is said

    def minutes(self):
        return (time.monotonic_ns() - self.steady) * self.faster / 6e10

    def waits(self, minutes):
        end = time.monotonic() + minutes * 60 / self.faster
        while (left := end - time.monotonic()) > 0:
            if self.pause.is_set() and threading.current_thread() in self.tables:
                raise Trouble("the app is away")
            time.sleep(min(left, 0.5))

    def says(self, words):
        print(f"{int(self.minutes()) // 60}:{int(self.minutes()) % 60:02}  {words}")

    def wrong(self, words):
        self.failed.append(f"{int(self.minutes()) // 60}:{int(self.minutes()) % 60:02} {words}")
        self.says(f"WRONG: {words}")

    def until(self, has, what, most=60):
        end = time.monotonic() + most
        while not (found := has()):
            if (self.pause.is_set() or self.stop) and threading.current_thread() in self.tables:
                raise Trouble("the app is away")
            if time.monotonic() > end:
                raise Trouble(f"never {what}")
            time.sleep(0.05)
        return found

    # ---- the host's window

    def tree(self):
        return said(self.app.rpc("tools/call", {"name": "desk_tree", "arguments": {}}))

    def presses(self, words, nth=0, box=False):
        """The button whose name begins with `words`, pressed where the window's own tree says it stands; or, of a `box` for both its ways, On."""
        def stands():
            tree = self.tree()
            # Kotlin's window counts from the corner of its frame, title and all.
            inside = re.search(r'^frame .*\n\s*groupbox \((\d+),(\d+) ', tree, re.M)
            corner = tuple(map(int, inside.groups())) if inside else (0, 0)
            found = re.findall(rf'^\s*[\w ]*{'check box' if box else 'button'} "{re.escape(words)}(?![a-z])[^\n]*\((-?\d+),(-?\d+) (\d+)×(\d+)\)', tree, re.M)
            return (*found[nth], *corner) if len(found) > nth else None

        x, y, w, h, left, top = map(int, self.until(stands, f"showed “{words}”\n{self.tree()[:3000] if self.given.show else ''}", 20))
        window = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(self.app.pid)], capture_output=True, text=True).stdout.split()[-1]
        subprocess.run(["xdotool", "mousemove", "--window", window, str(x - left + (w // 5 if box else w // 2)), str(y - top + h // 2), "sleep", "0.05", "click", "1"], check=True)
        time.sleep(0.4)

    def opens_the_door(self):
        self.app.session = None
        self.app.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "evening", "version": "1"}})
        self.app.rpc("tools/call", {"name": "desk_action", "arguments": {"action": "GO_DUEL"}})
        self.presses("New")
        self.presses("The Lounge")
        self.presses("Open the Lounge")
        self.until(lambda: self.lines(True) is not None, "opened its door")

    # ---- what the host holds

    def lines(self, listens=False):
        """The connections to the Lounge's door that stand, on the host's side; none where it does not listen."""
        port, up, open_ = f"{self.given.port:04X}", False, 0
        for row in Path("/proc/net/tcp").read_text().splitlines()[1:]:
            _, own, _, state = row.split()[:4]
            if own.endswith(f":{port}"):
                up, open_ = up or state == "0A", open_ + (state in ("01", "08"))
        return (open_ if up else None) if listens else open_

    def holds(self):
        status = Path(f"/proc/{self.app.pid}/status").read_text()
        of = {name: int(re.search(rf"^{name}:\s+(\d+)", status, re.M)[1]) for name in ("RssAnon", "Threads")}
        return of["RssAnon"] / 1024, of["Threads"], len(os.listdir(f"/proc/{self.app.pid}/fd"))

    def records(self):
        found = []
        for path in (self.app.data / "duel/records").glob("*.json"):
            try:
                found.append(json.loads(path.read_text()))
            except (ValueError, FileNotFoundError):
                self.wrong(f"a record that cannot be read: {path.name}")
        return found

    def under_way(self):
        """The rooms whose duel is past its first turn and not over, and the turn it is."""
        found = {}
        for who, name in (("Rin", "Lanterns"), ("Mira", "Harbour"), ("Tam", "Quarry")):
            t = self.tells(who)
            room, table = self.room(who, t), t["table"]
            if room and room["name"] == name and room.get("playing") and table and table.get("conceded") is None and table["turn"] > 1:
                found[name] = table["turn"]
        return found

    def replays(self, name):
        """The duels of the room `name` among kai's replays, by their file, each with how many moves are in it."""
        kept = {path.name: json.loads(path.read_text()) for path in (self.app.data / "duel/replays").glob("*.json")}
        return {file: len(of.get("entries", [])) for file, of in kept.items() if f" {name} " in of.get("name", "")}

    def writes_down(self):
        self.rows.append((self.minutes() / 60, *self.holds(), self.lines()))
        self.says("the app holds {:.1f} MB, {} threads, {} files; {} lines stand at the door".format(*self.rows[-1][1:]) + f"; {len(self.records())} records")

    # ---- friends

    def comes(self, called, engine, device=None, nick=None, as_=None):
        self.last = called
        self.friends("comes", called, self.engine(engine), device, nick or called, as_)
        if called not in self.pages:
            self.pages[called] = []
            self.new.append(self.minutes())

    def engine(self, wanted):
        return wanted if wanted in self.given.engines else "chromium"

    def tells(self, who):
        t = self.friends("tells", who)
        for why in t["wrong"]:
            self.wrong(f"{who}'s page said: {why}")
        for bound in t["met"]:
            self.wrong(f"{who} met a bound: {bound}")
        return t

    def room(self, who, t=None):
        t = t or self.tells(who)
        lounge = t["lounge"] or {}
        mine = next((m.get("room") for m in lounge.get("members", []) if m["id"] == t["me"]), None)
        return next((r for r in lounge.get("rooms", []) if r["id"] == mine), None)

    def deck(self, who):
        """A new deck of cards that nobody else has, or ever had."""
        with self.dealing, self.lock:
            if len(self.undealt) < 14 + LAID:
                raise Trouble("there are no cards left for another deck")
            mine, self.undealt = self.undealt[:14], self.undealt[14:]
            twins = self.undealt[:TWINS] if len(self.undealt) > MANY / 2 else []
            self.undealt = self.undealt[len(twins):]
            self.twins.update(twins)
            self.deals[who] = set(mine)
            self.owner.update(dict.fromkeys(mine, who))
        return "#main\n" + "\n".join(str(c) for c in (mine * 3)[:40]) + "\n#extra\n!side\n"

    def goes_in(self, who, name):
        """Into the room of that name, made where there is none."""
        def there():
            t = self.tells(who)
            room = self.room(who, t)
            if room and room["name"] == name:
                return True
            with self.lock:
                rooms = [r for r in (t["lounge"] or {}).get("rooms", []) if r["name"] == name]
                self.friends("asks", who, {"t": "enter", "room": rooms[0]["id"]} if rooms else {"t": "create", "name": name})
                time.sleep(0.4)
            return False

        self.until(there, f"let {who} into {name}")

    def sits(self, who, seat, ready=True):
        def seated():
            t = self.tells(who)
            if (t["seated"] or {}).get("seat") == seat:
                return True
            self.friends("asks", who, {"t": "sit", "seat": seat})
            time.sleep(0.3)
            return False

        self.until(seated, f"sat {who} down")
        if not ready:
            return
        self.friends("asks", who, {"t": "ready", "deck": self.saves(who, who)})

    def saves(self, who, owner):
        """A new deck of `owner`'s among the ones `who` keeps, in place of the last; its id."""
        def kept():
            return next((d["id"] for d in self.tells(who)["decks"] if d["name"] == f"{owner}'s"), None)

        self.friends("asks", who, {"t": "deck-save", "id": kept(), "name": f"{owner}'s", "text": self.deck(owner)})
        deck = self.until(kept, f"kept {owner}'s deck")
        time.sleep(0.2)
        return deck

    def table(self, who):
        """What `who` sees of it; waited for where it is still on its way to somebody who just sat down."""
        return self.until(lambda: self.tells(who)["table"], f"showed {who} a table", 20)

    def rests(self):
        """Every page looked into before a deal, for how often it has the cards that are nobody's yet (`friends.js`)."""
        if self.given.kotlin:
            return
        # No deck is dealt meanwhile: a card of it would be taken as at rest wherever a page has it by then.
        with self.dealing:
            with self.lock:
                undealt = list(self.undealt)
            for who in self.here():
                try:
                    self.friends("rests", who, undealt)
                except Trouble:
                    # Gone meanwhile, or its page is being loaded anew.
                    pass

    def begins(self, name, two, watchers=()):
        """Both at `name`'s table with new decks, the dice thrown and the winner first; and nobody knows a hand of it yet."""
        self.rests()
        for who in two:
            self.goes_in(who, name)
            t = self.tells(who)
            room = self.room(who, t)
            if room and room.get("playing"):
                self.friends("asks", who, {"t": "end"})
                self.until(lambda: not self.room(who).get("playing"), "put the last table away")
        def on():
            return all((self.room(who) or {}).get("playing") for who in two)

        # A line that drops before the duel is on frees the seat, so they sit down again.
        for tries in range(4):
            try:
                for seat, who in enumerate(two):
                    if not on():
                        self.goes_in(who, name)
                        self.sits(who, seat)
                self.until(on, f"began a duel at {name}", 8)
                break
            except Trouble:
                if tries == 3 or self.pause.is_set() or self.stop:
                    raise
        self.rolls(two)
        for who in watchers:
            self.goes_in(who, name)
        # Five cards are held now, and none was shown.
        self.looks_in(*two, *watchers)

    def rolls(self, two):
        def first():
            opening = (self.table(two[0]) or {}).get("opening")
            if opening is None:
                return False
            if opening.get("first") is not None:
                return True
            won = opening.get("winner")
            for seat, who in enumerate(two):
                if won == seat:
                    self.plays(who, "go first")
                elif won is None and (opening.get("tied") or not (opening.get("dice") or [[], []])[seat]):
                    self.friends("throws", who)
            time.sleep(0.3)
            return False

        self.until(first, f"chose who goes first between {two}", 90)

    def plays(self, who, line):
        """Typed at the table, unless the way to the host is down just now."""
        while not self.flows.is_set() and not self.pause.is_set():
            self.flows.wait(0.2)
        self.friends("plays", who, line)

    def does(self, who, line, done, what, most=30):
        """Typed, and seen to be done; typed again where the line was down as it was said."""
        end = time.monotonic() + most
        while True:
            self.plays(who, line)
            try:
                return self.until(done, what, 6)
            except Trouble:
                if not self.flows.is_set():
                    # The time the way was down is nobody's.
                    end = time.monotonic() + most
                if self.pause.is_set() or time.monotonic() > end:
                    raise

    def turns(self, two, turns):
        """So many turns: a card drawn, one Summoned for all to see, one Set for nobody to see, and the turn ended."""
        for _ in range(turns):
            table = self.table(two[0])
            if table["turn"] > 1:
                self.stands()
            at, turn = table["active"], table["turn"]
            who, hand = two[at], table["hands"][at]
            zone = 1 + turn // 2 % 5
            for line, left in (("draw", hand + 1), (f"s h1 m{zone}", hand), (f"e h1 s{zone}", hand - 1)):
                self.does(who, line, lambda left=left: self.table(who)["hands"][at] == left, f"saw {who}'s “{line}” done")
            self.does(who, "end", lambda: self.table(two[0])["turn"] > turn, f"saw {who}'s turn end")

    def fights(self, two):
        """One monster attacks another as strong: both are destroyed, and each player settles their own by the box's first line."""
        table = self.table(two[0])
        at, turn = table["active"], table["turn"]
        who, zones = two[at], [next((i for i, up in enumerate(row) if up), None) for row in table["monsters"]]
        if self.given.kotlin or None in zones:
            return
        had = table["gys"]
        self.does(who, "bp", lambda: "BATTLE" in self.table(who)["phase"].upper(), f"saw {who} go to battle")
        line = f"a m{zones[at] + 1} om{zones[1 - at] + 1}"
        self.does(who, line, lambda: self.table(who)["attacks"], f"heard {who}'s “{line}”")
        # Whoever is attacked first: neither press does the other's part, nor does one done twice.
        for seat in (1 - at, at):
            def gone(seat=seat):
                now = self.table(two[seat])["gys"]
                if now[seat] == had[seat]:
                    self.friends("takes", two[seat], f"g m{zones[seat] + 1}")
                    time.sleep(1.5)
                return self.table(two[seat])["gys"][seat] > had[seat]

            self.until(gone, f"let {two[seat]} settle their part of the battle", 30)
        now = self.table(two[0])
        if [b - a for a, b in zip(had, now["gys"])] != [1, 1] or now["turn"] != turn or now["lp"] != table["lp"]:
            self.wrong(f"a battle of two as strong left {now['gys']} in the Graveyards, of {had} before, and {now['lp']} life points")
        self.saw.add("a battle was settled, each side's part by its own player")

    def ends(self, name, two, waits):
        """Conceded, and the table put away: at once, or once the end was written down by itself."""
        self.stands()
        self.does(two[1], "concede", lambda: self.table(two[0]).get("conceded") is not None, "heard the concession")
        with self.lock:
            self.finished += 1
            self.over.append(self.minutes())
            words = WELL_PLAYED[self.finished % len(WELL_PLAYED)]

        def heard():
            return any(said == words for _, said in self.tells(two[0])["lines"])

        # Said again where the line went as it was said.
        for tries in range(3):
            self.friends("asks", two[1], {"t": "say", "text": words})
            try:
                self.until(heard, f"heard “{words}” whole", 15)
                break
            except Trouble:
                if tries == 2 or self.pause.is_set() or self.stop:
                    raise
        if waits:
            self.waits(0.5)

        def away():
            # Asked again where the line was down as it was said.
            if (self.room(two[0]) or {}).get("playing"):
                self.friends("asks", two[0], {"t": "end"})
                time.sleep(1)
                return False
            return True

        self.until(away, "put the table away", 30)

    # ---- what a page may hold

    def looks_in(self, *names, tell=False):
        """Nobody holds a card of another's that was not shown: neither in what they were sent, nor asked for, nor in their memory."""
        for who in names:
            whole = self.whole.get(who, set())
            # What was laid there for a look is found, and so is every hand that this page may see: else a leak would not be either. A
            # phone may still be reading what it was sent, so it is looked at twice before that is said.
            for last in (False, True):
                with self.lock:
                    laid = random.sample(self.undealt, min(LAID, len(self.undealt)))
                mine = self.tells(who)
                held = self.friends("holds", who, laid)
                # Kotlin's page shows no memory: what it was sent and asked for is looked at all the same.
                had = {int(n) for n in held["more"]} if held else set()
                blind = [n for n in laid if n not in had]
                unread = [n for hand in (mine["table"] or {"seen": ()})["seen"] for n in hand if n not in had]
                if self.given.kotlin or held and not blind and not unread:
                    break
                if not last:
                    time.sleep(2)
                elif held is None:
                    self.wrong(f"{who}'s memory could not be read")
                else:
                    self.wrong(f"{who}'s memory was looked into and does not show {len(blind)} of the numbers laid there, nor {unread} of the hands on their page")
            had -= set(laid)
            control = sorted(n for n in had if n < FIRST + CONTROL)
            if len(control) >= HAND:
                self.wrong(f"{who}'s memory has {len(control)} more of cards nobody has: it cannot be read this way")
            shown = {}

            def hidden(card):
                """Whose it is, where it is another's and was never shown."""
                owner = self.owner.get(card)
                if owner in (None, who) or owner in whole:
                    return None
                if owner not in shown:
                    time.sleep(0.1)
                    # Ai has no page: what it showed is what Tam saw.
                    shown[owner] = set(self.tells("Tam" if owner == "Ai" else owner)["shown"])
                return None if card in shown[owner] else owner

            for way in ("told", "asked"):
                for card in mine[way]:
                    if owner := hidden(card):
                        self.wrong(f"{who} was {'sent' if way == 'told' else 'after the picture of'} {card}, which is {owner}'s and was never shown")
            # Every page has the whole pool, and a number of it is left lying wherever that memory is used again: of cards nobody has as
            # often as of any. Whoever knew a hand would hold all of it.
            strays = {}
            for card in had:
                if owner := hidden(card):
                    strays.setdefault(owner, []).append(card)
            for owner, cards in strays.items():
                # The whole of what is unseen in a hand is a hand, however few it is.
                theirs = None if owner == "Ai" else self.tells(owner)["table"]
                hand = {n for one in (theirs["seen"] if theirs and owner not in self.whole else ()) for n in one if hidden(n) == owner}
                if len(hand) >= 2 and hand <= set(cards):
                    self.wrong(f"{who} holds in memory all {len(hand)} unseen cards of {owner}'s hand")
                if self.given.show:
                    for card in cards:
                        print(f"      {who} has {card - FIRST}, {owner}'s, now dealt: {card in self.deals[owner]}", *self.friends("stands", who, card)[:6], *self.friends("sent", who, card), sep="\n         ")
                cards = [card for card in cards if card in self.deals[owner]]
                if len(cards) >= HAND:
                    self.wrong(f"{who} holds {len(cards)} cards in memory that are {owner}'s and were never shown")
                    if self.given.show:
                        print("   ", *self.friends("stands", who, cards[0]), *self.friends("sent", who, cards[0]), sep="\n      ")
            # The same looked for among cards taken out as each deck was and given to nobody: a number that comes of the pool comes as often
            # from there.
            unseen = [n for n in list(self.owner) if hidden(n)]
            for kind, among, found in (("hidden", unseen, sum(map(len, strays.values()))), ("twin", self.twins, len(self.twins & had))):
                self.chance[kind][0] += found
                self.chance[kind][1] += len(among)
            self.strays[0] += sum(map(len, strays.values()))
            self.strays[1] += len(control)
            self.strays[2] += 1
            for why in mine["peeks"]:
                if not whole:
                    self.wrong(f"{who}'s view of the table has {why}")
            if held is None:
                continue
            own = sum(self.owner.get(n) == who for n in had)
            theirs = sum(self.owner.get(n) not in (None, who) for n in had)
            self.pages[who].append((held["long"] / 1e6, held["script"] / 1e6, own, theirs))
            if tell:
                self.says(f"{who}'s page: {held['long'] / 1e6:.0f} MB, its script {held['script'] / 1e6:.0f} MB; in it {own} cards of their own and {theirs} of others'")

    def stands(self):
        """A duel stays as it is, under way, until the app has gone."""
        while self.hold.is_set():
            self.waits(0.05)

    def holds_on(self):
        """No table begins a duel while the app is away."""
        while self.pause.is_set():
            time.sleep(0.1)

    def shows(self, *names):
        for who in names if self.given.show else []:
            print("   ", who, self.friends("tells", who)["log"][-12:])

    def each(self, names, does):
        """The same for all of them at once."""
        with ThreadPoolExecutor(8) as hands:
            list(hands.map(does, names))

    def here(self):
        return [who for who in self.pages if not self.friends("away_", who)]

    def at_seat(self, who, seat):
        room = self.room(who)
        return bool(room) and seats(room)[seat].get("member") == self.tells(who)["me"]

    def spent(self):
        text = self.app.reads("lounge/ai-spend.json")
        return json.loads(text).get("tokens", 0) if text else 0

    def makes_the_rooms(self):
        """The Harbour, where watchers see only what is face-up, and the Quarry, where Ai may play: kai says both, at the window."""
        for who, name, switch in (("Mira", "Harbour", 1), ("Tam", "Quarry", 0)):
            key = ("ai", "publicOnly")[switch]
            rooms = self.tells(who)["lounge"].get("rooms", [])
            if any(room["name"] == name and room.get(key) for room in rooms):
                # It stood through the app's end, as it was set.
                continue
            self.goes_in(who, name)
            # Only a room with a seat free is gone into; the others are watched.
            free = [room["name"] for room in self.tells(who)["lounge"]["rooms"]
                    if not room.get("playing") and any(not seat.get("member") and not seat.get("ai") for seat in seats(room))]
            self.presses("Go in", free.index(name))
            # A room's switches: Ai in it, and watchers who see only what is face-up.
            if self.given.kotlin:
                self.presses(("Ai in this room", "Watchers see only what is face-up")[switch], box=True)
            else:
                self.presses("On", switch)
            self.until(lambda who=who, key=key: self.room(who).get(key), f"let kai set {name}'s ways", 20)
            self.presses("Back to the lobby")

    def is_well_after(self):
        """Everybody gone: no line stands, no seat is kept, every duel was written down once, and the app rests."""
        for who in self.here():
            self.friends("leaves", who)
        self.waits(5)
        if self.lines():
            self.wrong(f"{self.lines()} lines stand at the door after everybody left")
        self.waits(3)
        frames = [int(n) for n in re.findall(r"(\d+) frames in the last minute", self.app.log())]
        self.says(f"frames in the last minutes: {frames[-4:]}")
        if not frames or frames[-1] > 2:
            self.wrong(f"the app drew {frames[-1:]} frames in a minute with nobody there")
        self.friends("returns", "Rin")
        lounge = self.tells("Rin")["lounge"]
        kept = [room["name"] for room in lounge.get("rooms", []) for seat in seats(room) if seat.get("member")]
        others = [m["nick"] for m in lounge.get("members", []) if m["nick"] not in ("Rin", "kai")]
        if kept or others:
            self.wrong(f"with everybody gone, seats are kept in {kept} and {others} are still here")
        self.friends("leaves", "Rin")
        records = self.records()
        if len(records) != self.finished or len({r["id"] for r in records}) != len(records):
            self.wrong(f"{self.finished} duels came to an end, and {len(records)} are written down")
        self.how_near()
        self.writes_down()
        for row in self.rows:
            if row[1] > HOLDS and not self.given.kotlin:
                self.wrong(f"the app held {row[1]:.0f} MB")
        for who, pages in self.pages.items():
            if len(pages) > 2:
                self.says(f"{who}'s page, as often as it was looked into: {' '.join(f'{p[0]:.0f}' for p in pages)} MB")
            # A page that lives all evening fills the words it keeps set, some 20 MB of them, and is held to nothing here.
            if not self.given.stays and len(pages) > 2 and max(p[0] for p in pages) > GROWS * pages[0][0]:
                self.wrong(f"{who}'s page grew from {pages[0][0]:.0f} MB to {max(p[0] for p in pages):.0f}")
        self.says("pages were looked into {2} times: {0} cards were found that were another's and never shown, and {1} that nobody has".format(*self.strays))
        if self.played != self.planned:
            self.wrong(f"{self.planned} duels were to be played, and {self.played} were")
        for part, words in MUST:
            if not any(words in said for said in self.saw) and not (self.given.kotlin and "rust" in part) and not (self.given.stays and "goes" in part):
                self.wrong(f"this was never seen: {words}")
        for kind, (found, of) in self.chance.items():
            self.says(f"of {of} looks for a card that was {'another\'s and never shown' if kind == 'hidden' else 'nobody\'s'}, {found} found its number: {1000 * found / max(1, of):.1f} in a thousand")
        for words in sorted(self.saw):
            self.says(words)
        self.says(f"played: {self.played}, {self.finished} ended, {len(records)} written down")

    def how_near(self):
        """The busiest hour of each kind and the longest duel, beside what the door takes."""
        def busiest(at):
            return max((sum(begins <= n < begins + 60 for n in at) for begins in at), default=0)

        moves = [len(json.loads(path.read_text()).get("entries", [])) for path in (self.app.data / "duel/replays").glob("*.json")]
        for words, came, takes in (("new guests in an hour", busiest(self.new), NEW), ("duels ended in an hour", busiest(self.over), KEEPS), ("moves in one duel", max(moves, default=0), MOST)):
            self.says(f"{words}: {came} at the most, of {takes}")
            if came >= takes:
                self.wrong(f"an ordinary evening has {came} {words}")

    def another_day(self):
        """The app closed for the night and opened the next evening: two come back as who they were, to their decks, and play with them."""
        two = ["Rin", "Ash"]
        were = {}
        for who in two:
            self.friends("returns", who)
            t = self.until(lambda who=who: (t := self.tells(who))["decks"] and t["nick"] and t, f"told {who} of their decks")
            were[who] = t["me"], t["nick"], sorted(d["id"] for d in t["decks"])
            self.friends("leaves", who)
        self.app.closes()
        if self.app.more:
            self.app.more["WALK_CLOCK_BEGINS"] = str((BEGINS + 20 * 3600) * 10**9)
        self.app.comes_up()
        self.opens_the_door()
        for who in two:
            self.friends("returns", who)
            t = self.until(lambda who=who: (t := self.tells(who))["decks"] and t["nick"] and t, f"told {who} of their decks the next day")
            now = t["me"], t["nick"], sorted(d["id"] for d in t["decks"])
            if now != were[who]:
                self.wrong(f"{who} was {were[who]}, and came back the next day as {now}")
        for seat, who in enumerate(two):
            self.goes_in(who, "Lanterns")
            self.sits(who, seat, False)
            self.friends("asks", who, {"t": "ready", "deck": were[who][2][0]})
        self.until(lambda: all((self.room(who) or {}).get("playing") for who in two), "began a duel the next day with the decks kept")
        self.rolls(two)
        self.turns(two, 2)
        self.looks_in(*two)
        self.says("the next day Rin and Ash came back to their names and decks, and played with them")

    def tries(self, what, does):
        try:
            return does()
        except Trouble as why:
            if not self.pause.is_set() and not self.stop or threading.current_thread() not in self.tables:
                self.wrong(f"{what}: {why}")
                if self.given.show:
                    subprocess.run(["import", "-window", "root", str(self.app.home / "window.png")], check=False)
                    for who in self.here():
                        t = self.friends("tells", who)
                        print("   ", who, {k: v for k, v in (t["table"] or {}).items() if k != "opening"}, t["refused"], t["seated"], t["away"], t["open"], t["log"][-8:])
                        self.friends("shot", who, str(self.app.home / f"{who}.png"))
            return None


def lays(app, port, faster):
    """The passcode, the Lounge's settings and a thousand cards that are nobody's yet."""
    app.lays()
    library = sqlite3.connect(app.library)
    settings = json.loads(library.execute("SELECT prefValue FROM preferenceEntity WHERE prefKey = 'neue.ui'").fetchone()[0])
    settings["lounge"] = {"port": port, "lan": False, "tunnel": True, "address": "https://lounge.example.com", "nick": "kai", "aiDailyTokens": LIMIT}
    with library:
        library.execute("INSERT OR REPLACE INTO preferenceEntity VALUES ('neue.ui', ?)", (json.dumps(settings),))
        library.executemany(
            "INSERT INTO cardEntity(id, name, type, frameType, description, race, attribute, atk, def, level) VALUES (?, ?, 'Effect Monster', 'effect',"
            " 'A made-up card for a long evening. It does nothing.', 'Spellcaster', 'LIGHT', 100, 100, 1)",
            [(FIRST + i, f"Made-up Guest {i}") for i in range(MANY)])
    library.close()
    keys = app.data / "secrets/credentials.json"
    kept, salt = json.loads(keys.read_text()), bytes([7] * 16)
    made = hashlib.pbkdf2_hmac("sha256", b"made-up-night", salt, 1000, 32)
    keys.write_text(json.dumps(kept | {"lounge:passcode": f"pbkdf2-sha256$1000${salt.hex()}${made.hex()}"}))


# Who sits at which table; Ai is across from Tam.
PLAYERS = {"Lanterns": ("Rin", "Ash"), "Harbour": ("Mira", "Noa"), "Quarry": ("Tam",)}


def night(of, name, at, one):
    """One duel at the table `name` after another, each begun when its time has come (in minutes), and none while the app is away."""
    tried = 0
    for n, begins in enumerate(at):
        while of.minutes() < begins and not of.stop:
            time.sleep(0.1)
        while not of.stop:
            of.holds_on()
            with of.lock:
                of.busy += 1
            try:
                came = of.tries(f"the {n + 1}. duel at {name}", lambda: one(n) or True)
            except Exception as why:  # noqa: BLE001: whatever it is, this table plays no more, and that is said.
                came = False
                of.wrong(f"the {n + 1}. duel at {name} broke off: {why!r} at line {why.__traceback__.tb_next and why.__traceback__.tb_next.tb_lineno}")
            with of.lock:
                of.busy -= 1
            if came:
                of.played[name] = of.played.get(name, 0) + 1
                break
            tried += not of.pause.is_set()
            if tried > 5:
                return


def lanterns(of, n):
    """Twenty of these, one after another, watched by two who see both hands."""
    two = ["Rin", "Ash"]
    of.begins("Lanterns", two, ("Kim", "Lee"))
    of.turns(two, 4)
    of.fights(two)
    of.looks_in("Rin", "Ash", "Kim", "Lee", tell=n in (0, of.given.duels - 1))
    of.ends("Lanterns", two, n % 2)


def harbour(of, n):
    """A duel with a phone in it that sleeps, and a line that drops in the middle of a move; whoever watches sees no hand."""
    two = ["Mira", "Noa"]
    of.goes_in("Mira", "Harbour")
    of.goes_in("Ivo", "Harbour")
    of.begins("Harbour", two, ("Ivo",))
    of.turns(two, 2)

    # Twenty seconds without a network, a move said in the middle of them.
    table = of.table("Mira")
    who, at = two[table["active"]], table["active"]
    of.does(who, "draw", lambda: of.table(who)["hands"][at] == table["hands"][at] + 1, f"saw {who} draw")
    of.friends("cuts", who)
    of.friends("plays", who, "s h1 m4")
    of.waits(1 / 3)
    of.friends("backs", who)
    of.until(lambda: of.tells(who)["joined"] and of.at_seat(who, at), f"saw {who} back at the table after twenty seconds", 40)
    time.sleep(1)
    after = of.table(who)["hands"][at]
    if after not in (table["hands"][at], table["hands"][at] + 1):
        of.wrong(f"{who} has {after} cards in hand after a move said while the line was down")
    of.saw.add("a move said while the line was down was " + ("lost" if after > table["hands"][at] else "made once it was back"))
    of.does(who, "end", lambda: of.table("Mira")["turn"] > table["turn"], f"saw {who}'s turn end")

    # The phone locked: for four minutes with its line held or lost, and for ten.
    for minutes, lost in ((4, n % 2), (10, True)):
        tunnels = of.tunnels
        of.friends("sleeps", "Noa")
        of.waits(0.7)
        if lost:
            of.friends("loses", "Noa")
        of.waits(minutes - 0.7)
        room = of.room("Mira")
        kept = seats(room)[1].get("member") is not None
        of.friends("wakes", "Noa")
        of.until(lambda: of.tells("Noa")["joined"], "saw the phone's page join again", 40)
        time.sleep(0.5)
        if of.pause.is_set():
            raise Trouble("the app is away")
        # Where the tunnel ended meanwhile, the line was lost at another minute than this says.
        if kept != (not lost) and of.tunnels == tunnels:
            of.shows("Noa")
            of.wrong(f"Noa's seat was {'kept' if kept else 'given up'} after {minutes} minutes, the line {'lost' if lost else 'held'}")
        if of.at_seat("Noa", 1):
            of.saw.add(f"a phone locked for {minutes} minutes came back to its seat" + (", its line lost" if lost else ""))
        else:
            of.goes_in("Noa", "Harbour")
            of.sits("Noa", 1, False)
            of.saw.add(f"a phone locked for {minutes} minutes sat down again by hand")
        of.turns(two, 2)
    of.fights(two)
    of.looks_in("Mira", "Noa", "Ivo", tell=n == 0)
    of.ends("Harbour", two, 1)


def quarry(of, n):
    """Tam against Ai, until the day's tokens are spent: said at the table, and the duel is still Tam's to end."""
    before = of.spent()
    of.goes_in("Tam", "Quarry")
    room = of.room("Tam")
    if room.get("playing"):
        of.friends("asks", "Tam", {"t": "end"})
        of.until(lambda: not of.room("Tam").get("playing"), "put the last table away")
    of.until(lambda: of.room("Tam").get("ai"), "saw Ai let into the Quarry")
    of.rests()
    of.sits("Tam", 0)
    # Its cards are its own, so that Tam is told of one no sooner than it is shown.
    deck = of.saves("Tam", "Ai")
    if not of.given.kotlin:
        # The list was said back as it was kept, and lies in the page's memory: at rest, before a card is drawn.
        of.friends("rests", "Tam", sorted(of.deals["Ai"]))

    def on():
        room = of.room("Tam")
        if room.get("playing"):
            return True
        if not seats(room)[1].get("ai"):
            of.friends("asks", "Tam", {"t": "ai-seat", "seat": 1, "on": True, "deck": deck})
        time.sleep(0.4)
        return False

    of.until(on, "began a duel with Ai")

    def rolled():
        opening = of.table("Tam")["opening"] or {}
        if opening.get("first") is not None:
            return True
        if opening.get("winner") == 0:
            of.plays("Tam", "go first")
        elif opening.get("winner") is None and (opening.get("tied") or not (opening.get("dice") or [[], []])[0]):
            of.friends("throws", "Tam")
        time.sleep(0.4)
        return False

    of.until(rolled, "chose who goes first with Ai", 90)
    turns, still = 0, 0
    while turns < 200:
        table = of.table("Tam")
        off = (of.tells("Tam")["lounge"] or {}).get("aiOff")
        # What Ai is asked just now counts by its size until it is answered, so near the end it is off and on again.
        still = still + 1 if off and table["active"] == 1 else 0
        if still > 15:
            of.saw.add(f"Ai's day ended in the middle of a duel: “{off}”")
            break
        if table["active"] == 0:
            of.does("Tam", "end", lambda: of.table("Tam")["turn"] > table["turn"], "saw Tam's turn end")
            turns += 1
        time.sleep(0.2)
    else:
        of.wrong("Ai played two hundred turns and its day's tokens were never spent")
    # Written down every ten seconds.
    of.waits(0.4)
    time.sleep(1)
    spent = of.spent()
    if not LIMIT <= spent <= LIMIT + 20 * SPENDS:
        of.wrong(f"Ai spent {spent} tokens of a day's {LIMIT} ({before} before this duel)")
    of.looks_in("Tam", tell=n == 0)
    of.does("Tam", "concede", lambda: of.table("Tam").get("conceded") is not None, "heard Tam concede")
    with of.lock:
        of.finished += 1
        of.over.append(of.minutes())
    of.friends("asks", "Tam", {"t": "end"})
    of.until(lambda: not of.room("Tam").get("playing"), "put Ai's table away", 30)


def brings_up(app, given):
    """The app begun once, closed, given what it needs for an evening, and open again with its clocks hurried."""
    app.process = app.start()
    app.pid = app.process.pid
    app.opened("drew its window", lambda: "first frame drawn" in app.log() and app.library.is_file())
    time.sleep(3)
    app.closes()
    app.extra = {"factCheck": False, "active": "c", "connections": [
        {"id": "c", "provider": "custom", "label": "Paper Lamp", "model": "lamp", "baseUrl": app.model.at}]}
    lays(app, given.port, given.faster)
    subprocess.run(["cc", "-O2", "-shared", "-fPIC", "-o", str(app.home / "clock.so"), str(HERE.parent / "rewrite/walk_clock.c"), "-ldl"], check=True)
    of = Evening(app, given)
    app.comes_up()
    return of


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--rust", type=Path)
    ask.add_argument("--kotlin", type=Path, help="a file with its class path, a folder that holds lounge/ in it; at its own pace alone")
    ask.add_argument("--keep", type=Path)
    ask.add_argument("--hours", type=float, default=3)
    ask.add_argument("--faster", type=int, default=20)
    ask.add_argument("--duels", type=int, default=20)
    ask.add_argument("--engines", default="chromium,firefox,webkit")
    ask.add_argument("--stays", action="store_true", help="nobody closes the app nor ends it, so that every page lives the whole evening")
    ask.add_argument("--show", action="store_true")
    given = ask.parse_args()
    given.engines, given.port = given.engines.split(","), free()
    folder = (given.keep or Path(tempfile.mkdtemp())).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    github = pretends.GitHub(folder / "github", {}, bool(given.kotlin))
    if given.kotlin:
        if given.faster != 1:
            fail("Kotlin's clocks are not hurried: --faster 1")
        # As operator-walk.py starts it.
        out = [f"-D{way}.proxy{part}" for way in ("http", "https") for part in ("Host=127.0.0.1", f"Port={github.port}")]
        out += [f"-Djavax.net.ssl.trustStore={github.java}", "-Djavax.net.ssl.trustStorePassword=made-up"]
        java = ["java", "-Dneue.version=9.9.9", "-Dfile.encoding=UTF-8", *out, "com.kaiharimoto.neue.MainKt"]
        os.environ["CLASSPATH"] = given.kotlin.read_text()
        app = App("Kotlin", "9.9.9", "kai_master_tool.db", folder / "kotlin", lambda app: (java, app.home / "share/neue-master-tool"))
    else:
        app = App("Rust", "0.0.0", "neue-rs-store.db", folder / "rust", lambda app: THIS.stands(app, given.rust))
    app.out, app.model = github, Model()
    of = None
    try:
        of = brings_up(app, given)
        of.friends = Friends(f"http://127.0.0.1:{given.port}/", given.faster)
        evening(of)
    except Trouble as why:
        if given.keep:
            subprocess.run(["import", "-window", "root", str(folder / "window.png")], check=False)
            for who in [of.last] if of and of.friends else ():
                try:
                    of.friends("shot", who, str(folder / f"{who}.png"), most=20)
                except Trouble:
                    pass
        fail(f"the evening could not go on: {why}")
    finally:
        if of and of.friends:
            of.friends.of.kill()
        for pid in [*THIS.own(app), *app.ran()]:
            if THIS.alive(pid):
                THIS.kills(pid)
    if not given.keep:
        shutil.rmtree(folder, ignore_errors=True)
    if of.failed:
        fail("\n  ".join([f"{len(of.failed)} faults", *of.failed[:40]]))
    print("The evening went well")


def evening(of):
    given, most = of.given, of.given.hours * 60
    of.opens_the_door()
    of.says("the Lounge is open")
    for called, engine, device in (("Rin", "chromium", None), ("Ash", "firefox", None), ("Kim", "webkit", None), ("Lee", "chromium", "Pixel 7"),
                                   ("Mira", "chromium", None), ("Noa", "webkit", "iPhone 15"), ("Tam", "firefox", None), ("Ivo", "chromium", None)):
        of.comes(called, engine, device)
    of.whole.update(Kim={"Rin", "Ash"}, Lee={"Rin", "Ash"})
    of.makes_the_rooms()
    of.says("eight friends are in, and kai has let Ai into the Quarry")
    begun = of.minutes()
    left = most - begun
    nights = (
        ("Lanterns", [begun + left * 0.8 * n / given.duels for n in range(given.duels)], lambda n: lanterns(of, n)),
        ("Harbour", [begun, begun + left * 0.35, begun + left * 0.6], lambda n: harbour(of, n)),
        ("Quarry", [begun, *([91] if most > 120 else [])], lambda n: quarry(of, n)))
    of.planned = {name: len(at) for name, at, _ in nights}
    tables = of.tables = [threading.Thread(target=night, args=(of, name, at, one), daemon=True) for name, at, one in nights]
    for table in tables:
        table.start()

    happens = [(0.10, "two friends of one name", two_of_a_name), (0.18, "a second tab", a_second_tab), (0.28, "the tunnel ends", the_tunnel_ends),
               (0.45, "the app is closed and opened", lambda of: the_app_goes(of, True)), (0.55, "two friends of one name", two_of_a_name),
               (0.62, "the app is ended by force", lambda of: the_app_goes(of, False)), (0.75, "the tunnel ends", the_tunnel_ends),
               (0.80, "a second tab", a_second_tab)]
    if given.stays:
        happens = [one for one in happens if not one[1].startswith("the app is")]
    wrote = -1
    while of.minutes() < most or any(table.is_alive() for table in tables):
        if happens and of.minutes() - begun > left * happens[0][0]:
            _, what, does = happens.pop(0)
            of.says(what)
            of.tries(what, lambda: does(of) or True)
        if int(of.minutes() // 10) > wrote:
            wrote = int(of.minutes() // 10)
            of.writes_down()
        if of.minutes() > most * 1.5 + 30:
            of.wrong("a table never came to its end")
            break
        time.sleep(0.5)
    of.stop = True
    for table in tables:
        table.join(60)
    of.is_well_after()
    of.tries("the next day", of.another_day)


def two_of_a_name(of):
    """Somebody comes who wants a name that is taken; they are told so, take another, look about and go."""
    if "Zed" in of.pages:
        of.friends("returns", "Zed")
    else:
        of.comes("Zed", "webkit", None, "rin")
        refused = of.tells("Zed")
        if refused["me"] or not any("already called" in why for why in refused["refused"] + [refused["away"] or ""]):
            of.wrong(f"a second Rin was not told that the name is taken: {refused['refused']}")
        of.friends("renames", "Zed", "Zed")
        of.until(lambda: of.tells("Zed")["me"], "let Zed in under another name")
    of.goes_in("Zed", "Harbour")
    of.waits(1)
    of.looks_in("Zed", tell=False)
    of.friends("leaves", "Zed")


def a_second_tab(of):
    """Ivo opens the Lounge in another tab: that one is Ivo now, the first says so, and neither fights the other for the line."""
    of.comes("Ivo's other tab", "chromium", None, None, "Ivo")
    of.until(lambda: of.tells("Ivo")["away"], "told Ivo's first tab that it was opened elsewhere", 30)
    of.waits(2)
    first, second = of.tells("Ivo"), of.tells("Ivo's other tab")
    if first["open"] or not second["open"] or not second["me"]:
        of.shows("Ivo", "Ivo's other tab")
        of.wrong(f"of Ivo's two tabs {first['open']} and {second['open']} are joined")
    of.friends("leaves", "Ivo's other tab")
    of.friends("again", "Ivo")
    of.until(lambda: of.tells("Ivo")["joined"], "let Ivo's first tab in again", 30)
    of.goes_in("Ivo", "Harbour")


def the_tunnel_ends(of):
    """The way in is gone: everybody's line drops, in the middle of whatever they do, until the app has begun its tunnel again."""
    runs, all_ = len(of.app.ran()), of.here()
    of.flows.clear()
    of.tunnels += 1
    try:
        THIS.kills(of.app.ran()[-1])
        for who in all_:
            of.friends("cuts", who)
        of.until(lambda: len(of.app.ran()) > runs, "began the tunnel again", 60)
        of.waits(0.1)
    finally:
        for who in all_:
            of.friends("backs", who)
    try:
        for who in all_:
            # A phone that sleeps comes back as it wakes, and is looked for there.
            of.until(lambda who=who: (t := of.tells(who))["joined"] or t["asleep"], f"saw {who} back after the tunnel", 60)
        time.sleep(1)
    finally:
        # Nobody types before their page is back: a box that closes under them leaves the rest of the line to the table's keys.
        of.flows.set()


def the_app_goes(of, kindly):
    """Closed as a person closes it, or ended by force, with duels on; then opened, and the Lounge with it by hand."""
    of.hold.set()
    try:
        of.until(lambda: len(of.under_way()) > 1, "had duels under way at two tables", 300)
        of.pause.set()
        goes_and_comes(of, kindly)
    finally:
        of.hold.clear()
        of.pause.clear()


def goes_and_comes(of, kindly):
    of.until(lambda: not of.busy, "saw every table stop", 120)
    for who in of.here():
        of.friends("steadies", who)
    of.until(lambda: all(of.tells(who)["joined"] for who in of.here()), "had everybody's line up before the app went", 60)
    on = of.under_way()
    were = {name: of.replays(name) for name in on}
    # A phone that slept past its seat's time has no table to come back to.
    tables = {name: {who: table for who in PLAYERS[name] if (table := of.tells(who)["table"])} for name in on}
    began = time.monotonic()
    if kindly:
        of.app.closes()
        of.says(f"it closed in {time.monotonic() - began:.1f} seconds of real time")
    else:
        # A game that has just ended is written down ten seconds later, since its end may be taken back.
        of.waits(0.3)
        THIS.kills(of.app.pid)
        of.app.process.wait(30)
        for pid in of.app.ran():
            if THIS.alive(pid):
                THIS.kills(pid)
    for name, turn in on.items():
        more = {file: moves for file, moves in of.replays(name).items() if file not in were[name]}
        if kindly and (len(more) != 1 or min(more.values()) <= turn):
            of.wrong(f"{name}'s duel was in turn {turn} as the app closed, and among the replays is {more}")
        # Ended by force, Kotlin's has it in memory alone; ours keeps it, and has the table again (`goes_on`).
        if kindly or of.given.kotlin:
            of.saw.add(f"a room's duel cut off as the app was {'closed' if kindly else 'ended by force'} is {'among the replays' if more else 'lost'}")
    of.says(f"cut off: {', '.join(f'{name} in turn {turn}' for name, turn in on.items())}")
    here = of.here()
    knocked = {who: of.tells(who)["knocks"] for who in here}
    if kindly:
        for who in here:
            # A phone's line brings it some seconds late.
            of.tries(f"{who}, as the Lounge closed", lambda who=who: of.until(lambda: of.tells(who)["away"], "told them so", 15) or True)
    of.app.comes_up()
    of.opens_the_door()
    def finds(who):
        told = of.tells(who)["away"]
        if told:
            # Told that the Lounge closed, it waits to be asked.
            of.friends("again", who)
        else:
            # Nobody told it: it knocks, and the app knows its passcode no more.
            before = knocked[who]
            of.until(lambda: of.tells(who)["knocks"] > before or of.tells(who)["joined"], f"heard {who} knock", 60)
            of.waits(0.5)
            t = of.tells(who)
            if t["knocks"] - before > 1 or t["open"]:
                of.wrong(f"{who}'s page knocked {t['knocks'] - before} times with a passcode that is no longer known")
            # A page of before is told to be loaded anew, and says so.
            of.friends("again" if t["away"] else "gives", who)
        of.until(lambda: of.tells(who)["joined"], f"let {who} in after the app came back", 60)
        of.saw.add("a page " + (f"{'joined again by hand' if told or t['away'] else 'asked for the passcode at once'} after the app was {'closed' if kindly else 'ended by force'}"))

    of.each(here, finds)
    if not kindly and not of.given.kotlin:
        for name in on:
            goes_on(of, name, tables[name])
    of.makes_the_rooms()


def goes_on(of, name, tables):
    """The table that was cut off, to its last move, before the same players; who then end it, so the evening deals the next."""
    for who, was in tables.items():
        def back(who=who):
            room = of.room(who)
            return room and room["name"] == name and any(seat.get("member") == of.tells(who)["me"] for seat in seats(room))
        if not of.tries(f"{name} after the app was ended by force", lambda: of.until(back, f"had {who} back at the seat", 30) or True):
            return
        now = of.table(who)
        if now != was:
            of.wrong(f"{who}'s table at {name} was {was} as the app was ended by force, and is {now}")
    of.saw.add("a room's duel cut off as the app was ended by force goes on, with the same players at it")
    before = of.replays(name)
    of.friends("asks", next(iter(tables)), {"t": "end"})
    of.until(lambda: len(of.replays(name)) > len(before), f"had {name}'s duel among the replays once it was ended", 20)
    # One that goes between this look and the next is what is waited for.
    if (left := [path.name for path in (of.app.data / "lounge/rooms").glob("*")]) and not of.under_way():
        of.until(lambda: not list((of.app.data / "lounge/rooms").glob("*")), f"took {left} away with the last duel", 20)


if __name__ == "__main__":
    sys.stdout.reconfigure(line_buffering=True)
    main()
