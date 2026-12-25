"""A night of Claude at your desk, in minutes: the Rust app as it really runs, its clocks and its waits hurried (`walk_clock.c`), with
crews and a Heavy Swarm campaign at work on a pretend model, and Claude's client asking after them until morning.

    operator-night.py --rust <the program> [--keep <folder>] [--hours 12] [--faster 60] [--unhurried]

Every five minutes of the night a client that never says goodbye asks desk_status, desk_runs, desk_digest and desk_inbox, now from this
computer and now through the pretend tunnel. Every half hour it starts a crew, and it waits for word as Claude does. Clients that
stop answering, a tunnel that ends, a restart and an end by force come in between. What the app holds is written down every half hour:
its memory, threads and open files, how long its answers take, and every file that grew.

**Unhurried**, as on Windows and a Mac, the app's own clock is this computer's and the client alone hastens: the same calls, one after
another. What goes by the hour is not met then: a campaign's cycle, an hour's limits, the tunnel tested when nobody knocks.

Hurried it needs Linux with xvfb, a C compiler and openssl. It opens no way out of this machine (`operator-walk.py`).
"""

import argparse
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

import walk_pretends as pretends
from walk_app import DECK, FIRST, SCENE, App, fail, said
from walk_systems import HERE, THIS

CAMPAIGN = "c1798232400000"
# 25 December 2026, 21:00.
BEGINS = 1_798_232_400
CLAUDE = "160.79.104.7"
ROUND, HALF = 300, 1800
# What an answer may take at the most, of real time, in a build made for tests.
SLOW = 5.0
# What it may come to hold beyond its first half hour, in MB. On Linux that is about thirty all night, and up to a hundred and twenty
# more once Chessy has come, at Ai's fifth answer.
MORE = 170
# How long a client that is gone waits for word, in seconds, where the app's clock is not hurried.
GONE = 5
MB = 1024 * 1024


class Model(pretends.Model):
    """A model with work to do, two minutes of the night to each answer: a crew's root starts an agent and waits for it, a unit of the
    campaign writes a line of play and has it checked, and the advisor judges it."""

    def __init__(self, takes):
        self.lines, self.counts, self.lock, self.takes = 0, {}, threading.Lock(), takes
        self.cards = [card["name"] for card in json.loads((SCENE / "pool.json").read_text(encoding="utf-8"))["data"]]
        super().__init__()

    def says(self, ask):
        time.sleep(self.takes)
        offered = {tool["function"]["name"] for tool in ask.get("tools", [])}
        turns = ask["messages"]
        done = sum(turn["role"] == "tool" for turn in turns)
        brief = json.dumps([turn["content"] for turn in turns if turn["role"] == "user"])
        with self.lock:
            kind = "verdict" if "swarm_verdict" in offered else "unit" if "playbook" in brief else "root" if "agent_spawn" in offered else "words"
            self.counts[kind] = self.counts.get(kind, 0) + 1
            if kind == "verdict" and not done:
                draft = re.search(r"# Draft ([\w-]+)", brief)
                return "swarm_verdict", {"draft": draft and draft[1], "verdict": "keep", "sure": 4, "reasons": ["It holds."]}
            if kind == "unit" and not done and "playbook_write" in offered:
                self.lines += 1
                one, two = self.cards[self.lines % len(self.cards)], self.cards[(self.lines * 7 + 1) % len(self.cards)]
                if self.lines % 2:
                    # What needs no run before it is judged, so that the advisor is asked.
                    line = {"kind": "principle", "title": f"Lantern {self.lines} before {one}", "body": f"Hold {one} back until {two} has been answered, or the turn ends with "
                            f"both of them lost and nothing left to follow them.", "cards": [one, two], "sources": [{"ref": "get_deck"}], "confidence": "inferred"}
                    return "playbook_write", {"op": "add", "entries": [line]}
                line = {"kind": "line", "title": f"Lantern line {self.lines}", "body": f"Made-up line {self.lines}: {one} first, and {two} after it, so that both stand.",
                        "cards": [one, two], "needs": [one], "steps": [{"card": one, "action": "Normal Summon", "result": f"{one} on the field"},
                                                                         {"card": two, "action": "Activate", "result": "It stands"}],
                        "end_board": f"{one} on the field", "sources": [{"ref": "get_deck"}], "confidence": "inferred"}
                return "playbook_write", {"op": "add", "entries": [line]}
        if kind == "unit" and done == 1 and (kept := re.search(r"Kept (line-\d+)", json.dumps(turns))):
            return "playbook_check", {"ids": [kept[1]]}
        if kind == "root" and done < 2:
            return [("agent_spawn", {"role": "scout", "brief": "Count the lanterns"}), ("agent_wait", {"seconds": 600})][done]
        return None


class Night:
    def __init__(self, app, faster, hurried):
        self.app, self.faster, self.hurried = app, faster, hurried
        self.wall, self.steady = time.time_ns(), time.monotonic_ns()
        # One heap: glibc keeps one for each few threads, and what those let go of looks as if the app still held it.
        app.more = {} if not hurried else {"WALK_CLOCK_FASTER": str(faster), "WALK_CLOCK_WALL": str(self.wall), "WALK_CLOCK_STEADY": str(self.steady),
                    "WALK_CLOCK_BEGINS": str(BEGINS * 10**9), "TZ": "UTC", "MALLOC_ARENA_MAX": "1", "LD_PRELOAD": str(app.home / "clock.so")}
        self.slowest, self.asked, self.failed, self.silent, self.rows = {}, 0, [], [], []

    def now(self):
        """Seconds into the night."""
        return (time.monotonic_ns() - self.steady) * self.faster / 1e9

    def until(self, second):
        time.sleep(max(0.0, (second - self.now()) / self.faster))

    def hour(self):
        return f"{self.now() / 3600:5.2f} h"

    def asks(self, tool, given=None, through=None, refused=False):
        began = time.monotonic()
        body = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": given or {}}}
        status, _, text = self.app.knocks(body, through=through)
        took = time.monotonic() - began
        if status != 200:
            fail(f"{self.hour()}: {tool} came back {status}: {text[:300]}")
        if text.startswith(("event:", "data:")):
            text = [line[5:] for line in text.splitlines() if line.startswith("data:")][-1]
        came = json.loads(text)["result"]
        self.asked += 1
        self.slowest[tool] = max(self.slowest.get(tool, 0), took)
        if took > SLOW:
            self.failed.append(f"{self.hour()}: {tool} took {took:.1f} s")
        if bool(came.get("isError")) != refused:
            self.failed.append(f"{self.hour()}: {tool} {given} was {'answered' if refused else 'refused'}: {said(came)[:300]}")
        return said(came)

    def client(self):
        """A new one, as each start of Claude's is. None says goodbye."""
        self.app.session = None
        self.app.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "night", "version": "1"}})

    def stops_answering(self):
        """Clients that come and say nothing more: one with no word at all, one in the middle of what it asks, one that never reads what it
        asked for, and one that waits for word and is gone."""
        at, token = self.app.port, self.app.token
        head = f"POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\n"

        def ask(tool, given):
            body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": given}})
            return f"{head}Content-Length: {len(body)}\r\n\r\n{body}"

        for words in ("", head + "Content-Length: 500\r\n\r\n{\"json", ask("desk_screenshot", {})):
            one = socket.socket()
            one.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 4096)
            one.connect(("127.0.0.1", at))
            one.sendall(words.encode())
            self.silent.append(one)
        gone = socket.create_connection(("127.0.0.1", at))
        gone.sendall(ask("desk_wait", {"seconds": 240 if self.hurried else GONE}).encode())
        time.sleep(0.05)
        gone.close()

    def holds(self):
        """What the app holds now."""
        return THIS.holds(self.app.pid)

    def files(self):
        """Every file's size by its place, a crew's own and a campaign's told as one."""
        sizes = {}
        for path in self.app.data.rglob("*"):
            try:
                if path.is_file():
                    name = path.relative_to(self.app.data).as_posix()
                    name = re.sub(r"^(ai/(?:crews|sessions|swarm)/)(?!gates)[^/]*(\d|/)[^/]*/?", r"\1*/", name)
                    name = re.sub(r"\d{4}-\d\d-\d\d|(?<=[-/])[\w-]*\d{6,}[\w-]*|(?<=/)[tu]\d+(?=/)", "*", name)
                    count, size = sizes.get(name, (0, 0))
                    sizes[name] = count + 1, size + path.stat().st_size
            except OSError:
                continue
        return sizes

    def writes_down(self, tell=True):
        anon, threads, fds = self.holds()
        log = {name: size for name, (_, size) in self.files().items()}
        row = (self.now() / 3600, anon, threads, fds, sum(log.values()) / MB, log.get("operator/log.jsonl", 0) / 1024, log.get("operator/inbox.jsonl", 0) / 1024)
        self.rows.append(row)
        if tell:
            took = " ".join(f"{tool[5:]} {t * 1000:.0f}" for tool, t in self.slowest.items())
            print("{:5.1f} h  {:6.1f} MB  {:3} threads  {:3} files  folder {:5.2f} MB  calls' log {:5.0f} KB  inbox {:4.0f} KB".format(*row) + f"  slowest, ms: {took}")
        self.slowest = {}

    def settled(self, base, what):
        """No more threads and open files than before, some minutes of the night later."""
        until = time.monotonic() + (1200 / self.faster + 5 if self.hurried else 300)
        while True:
            _, threads, fds = self.holds()
            if threads <= base[1] + THIS.slack[0] and fds <= base[2] + THIS.slack[1]:
                return
            if time.monotonic() > until:
                self.failed.append(f"{self.hour()}: {what} left {threads - base[1]} threads and {fds - base[2]} files more, long after")
                return
            time.sleep(0.2)


def lays_campaign(app, hurried):
    """A campaign of this desk's as the start card would have made it, taken up as the app opens."""
    order = [{"connection": "c"}]
    profile = {"name": "heavy-swarm", "tiers": {"write": "allow", "outward": "allow", "destructive": "off"}, "scope": [f"deck:{DECK}"], "writeEffects": "off",
               "budget": {"kind": "clock", "minutes": 60}, "parallel": 4, "depth": 2, "asks": "assume", "resume": False, "rootSteps": 200}
    own = app.data / "ai/swarm" / CAMPAIGN
    own.mkdir(parents=True)
    (own / "campaign.json").write_text(json.dumps({"id": CAMPAIGN, "name": "Lanterns", "deck": DECK, "made": BEGINS * 1000 if hurried else int(time.time() * 1000), "profile": profile,
                                                   "failover": {"worker": order, "keeper": order}, "ordersSet": True}))


def morning(of):
    """What the campaign came to, one decision of the advisor's taken back by Claude's hand once nothing holds it, and the digest."""
    app = of.app
    journal = [json.loads(line) for line in app.reads(f"ai/swarm/{CAMPAIGN}/journal.jsonl").splitlines()]
    came = {}
    for row in journal:
        how = f"{row['kind']} {row['outcome']} by {row['by'].get('gate') or row['by'].get('model') or next(iter(row['by']), '?')}"
        came[how] = came.get(how, 0) + 1
    print("The campaign's drafts: " + "; ".join(f"{n} {how}" for how, n in sorted(came.items())))
    if not any(row["outcome"] == "KEPT" for row in journal):
        of.failed.append("the campaign kept nothing all night")
        return
    kept = [row for row in journal if row["outcome"] == "KEPT"][-1]
    of_it = {"campaign": CAMPAIGN, "n": kept["n"], "why": "A made-up reason."}
    print("  undone: " + of.asks("desk_crew", {"op": "undo"} | of_it).splitlines()[0][:200])
    # A crew ends, and its answer waits unread: nothing is kept by Claude's hand until it is read. After, the app's own rules say.
    of.asks("desk_inbox")
    morning_crew = {"name": "desk_crew", "arguments": {"op": "start", "brief": "Count the lanterns, in the morning.", "preset": "look-only"}}
    until = time.monotonic() + 60
    while True:
        before = app.reads("operator/channel.json").count('"ai_reply"')
        begun = app.rpc("tools/call", morning_crew)
        if not begun.get("isError"):
            break
        # The night's last one is still at it, or has just answered.
        if time.monotonic() > until:
            fail(f"no crew could be started in the morning: {said(begun)}")
        of.asks("desk_inbox")
        time.sleep(0.5)
    app.opened("sent the crew's answer", lambda: app.reads("operator/channel.json").count('"ai_reply"') > before)
    held = of.asks("desk_crew", {"op": "keep"} | of_it, refused=True)
    print("  kept again, before Ai's answer is read: " + held.splitlines()[0][:300])
    if pretends.SAID not in held:
        of.failed.append("the refused Keep does not hand Ai's answer over")
    print("  and before the campaign is: " + of.asks("desk_crew", {"op": "keep"} | of_it, refused=True).splitlines()[0][:300])
    of.asks("desk_runs", {"id": CAMPAIGN})
    after = app.rpc("tools/call", {"name": "desk_crew", "arguments": {"op": "keep"} | of_it})
    print("  and after both: " + said(after).splitlines()[0][:300])
    if "refused_lock" in said(after):
        of.failed.append("a Keep is held though all of it was read")
    print("  the decisions: " + of.asks("desk_decisions").splitlines()[1][:200])
    print("The digest:\n    " + of.asks("desk_digest", {"hours": 12}).replace("\n", "\n    "))


def night(app, hours, faster, hurried):
    app.process = app.start()
    app.pid = app.process.pid
    app.opened("drew its window", lambda: "first frame drawn" in app.log() and app.library.is_file())
    time.sleep(3)
    app.closes()
    app.extra = {"factCheck": False, "heavySwarm": True, "active": "c", "connections": [
        {"id": "c", "provider": "custom", "label": "Paper Lamp", "model": "lamp", "baseUrl": app.model.at}]}
    app.lays()
    lays_campaign(app, hurried)
    if hurried:
        subprocess.run(["cc", "-O2", "-shared", "-fPIC", "-o", str(app.home / "clock.so"), str(HERE / "tools/rewrite/walk_clock.c"), "-ldl"], check=True)
    of = Night(app, faster, hurried)
    app.comes_up()
    end = hours * 3600
    of.client()
    base, tunnels, cursor, crews = None, 0, 0, 0
    did = set()

    def once(name, at):
        if of.now() >= at * end and name not in did:
            did.add(name)
            print(f"{of.now() / 3600:5.1f} h  {name}")
            return True
        return False

    for n in range(1, int(end // ROUND) + 1):
        of.until(n * ROUND)
        through = CLAUDE if n % 2 else None
        of.client()
        of.asks("desk_status", through=through)
        of.asks("desk_runs", through=through)
        of.asks("desk_digest", through=through)
        told = of.asks("desk_inbox", {"after": cursor} if cursor else {}, through=through)
        if found := re.search(r"\[cursor: (\d+)", told):
            cursor = int(found[1])
        if n % (HALF // ROUND) == 0:
            of.writes_down()
            crews += 1
            of.asks("desk_crew", {"op": "start", "brief": f"Count the lanterns, round {crews}.", "preset": "look-only"})
        of.asks("desk_wait", {"seconds": 40 if hurried else 1})
        base = base or (of.holds() if n == 3 else None)
        if once("clients that stop answering", 0.2) or once("and again", 0.7):
            before = of.holds()
            for _ in range(6):
                of.stops_answering()
                of.asks("desk_status")
            most = of.holds()
            print(f"         24 of them: {most[1] - before[1]} threads, {most[2] - before[2]} files and {most[0] - before[0]:.1f} MB more")
            of.settled(before, "clients that stopped answering")
            # A wait whose client is gone keeps its place, of three, until its time is over, by the app's own clock.
            if not hurried:
                time.sleep(GONE)
            for one in of.silent:
                one.close()
            of.silent.clear()
        if once("the tunnel ends, five times", 0.35):
            for _ in range(5):
                tunnels = len(app.ran())
                THIS.kills(app.ran()[-1])
                app.opened("began its tunnel again", lambda: len(app.ran()) > tunnels)
        if once("the app is closed and opened", 0.5):
            app.closes()
            app.comes_up()
        if once("the app is ended by force and opened", 0.8):
            left = app.ran()
            THIS.kills(app.pid)
            app.process.wait(30)
            for pid in left:
                if THIS.alive(pid):
                    THIS.kills(pid)
            app.comes_up()
    first, most = of.rows[0][1], max(row[1] for row in of.rows)
    if most > first + MORE:
        of.failed.append(f"it held {first:.0f} MB, and came to {most:.0f}")
    print(f"{of.asked} calls in {hours} hours; the model was asked {app.model.counts}")
    morning(of)
    print("What the folder holds, largest first:")
    for name, (count, size) in sorted(of.files().items(), key=lambda one: -one[1][1])[:24]:
        print(f"  {size / 1024:8.1f} KB  {count:4}  {name}")
    app.closes()
    return of


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--rust", type=Path, required=True)
    ask.add_argument("--keep", type=Path)
    ask.add_argument("--hours", type=float, default=12)
    ask.add_argument("--faster", type=int, default=60)
    ask.add_argument("--unhurried", action="store_true")
    given = ask.parse_args()
    hurried = not (given.unhurried or THIS.installed)
    folder = (given.keep or Path(tempfile.mkdtemp())).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    app = App("Rust", "0.0.0", "neue-rs-store.db", folder / "rust", lambda app: THIS.stands(app, given.rust))
    app.out, app.model = pretends.GitHub(folder / "github", {}, False), Model(120 / given.faster if hurried else 0.5)
    try:
        of = night(app, given.hours, given.faster, hurried)
    finally:
        for pid in [*THIS.own(app), *app.ran()]:
            if THIS.alive(pid):
                THIS.kills(pid)
        THIS.clears(app)
    if not given.keep:
        shutil.rmtree(folder, ignore_errors=True)
    if of.failed:
        fail("\n  ".join([f"{len(of.failed)} faults", *of.failed[:40]]))


if __name__ == "__main__":
    sys.stdout.reconfigure(line_buffering=True, encoding="utf-8")
    main()
