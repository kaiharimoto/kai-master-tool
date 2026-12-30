#!/usr/bin/env python3
"""A night of the Rust app, as somebody's computer has one (docs/PERFORMANCE.md §4): the program that ships, in a data folder of
its own with a made-up library of 14,000 cards, used for a while in every quarter of an hour and left alone between, a crew of
Ai's at work for a fifth of the night, and at the last behind another window with nobody there. What it held in memory and drew
is read from the app's own log.

    tools/soak/night.py run <neue-preview> <night> <out> [minutes] [library]   the night, then its reading
    tools/soak/night.py read <out>                                             the reading alone, of a night kept

<neue-preview> and <night> are the app and `cargo build --release -p neue-host --example night`. In a night of 300 minutes a
round is 15, the crew has the third hour and the last hour is the one behind; a shorter one is the same made smaller. The app
must be kept from the network by whoever runs this: its made-up library would be replaced by the real one.

With a <library> (library.py makes one the size of a year's use) the app is opened on a copy of that, and not on one deck.

A Mac's app can say only what of it is in memory, with all that it has let go of and nobody has needed yet. So there the memory that
is judged is the system's own count, `vmmap`'s physical footprint, asked for every minute; what the app says stands beside it.

It fails when the app ends before it is asked to, when its log misses a minute or does not end in "closed", when a frame is
drawn at rest, when memory climbs, and when the night was not one: a page that was turned to and not shown, a round that drew
nothing, a crew that hardly asked the model or whose tasks did not end well, or anything the app refused.
"""
import datetime
import json
import os
import pathlib
import re
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

import hands as system

HERE = pathlib.Path(__file__).resolve().parent
SCENE = HERE.parents[1] / "fixtures" / "ui" / "builder"

# The app's pages by their keys. World is never the one left on show: its clock is drawn as each minute begins.
PAGES = [("1", False, "Builder"), ("2", False, "Decks"), ("3", False, "Siding"), ("4", False, "Format"), ("5", False, "Prep"),
         ("6", False, "Present"), ("7", False, "Duel"), ("8", False, "World"), ("9", False, "Shootout"), ("m", True, "Mapper")]
WORLD = 7

# What the reading holds a night to.
# Private memory may rise this many MB over the second half, by a line through the minutes at rest, and this many in the last
# part, when nothing at all is done (docs/PERFORMANCE.md §4 has what they were set from).
RISE, IDLE = 30, 10
# And while it is used: through the last minute of each round's rest alone, before the crew and again after it, this many MB an hour
# where that has come to more than USED_LEAST in all. The still last hour would flatten what only use lets go.
USED, USED_LEAST = 12, 10
# A year's library is held to the same, since its first nights of five hours asked for no more (26 December 2026, Linux and Windows):
# at most 6.2 MB an hour while used, 4.2 over the second half and none behind. Its crews left 28 MB on Linux and 11 on Windows.
# MB from one minute to the next that a Mac's night tells the kinds of. Nothing is held to it.
STEP = 5
# The most MB the crews' part may leave behind, from the last rest before it to the first after.
CREWS = 36
# The fewest frames in the busiest minute of a round, and the most seconds the model may be left unasked, by the average, while a
# crew is at work.
DRAWN, ASKED = 100, 10
# Seconds after the last touch before nothing may be drawn: the app is awake for a minute after it, a word of Claude's stands in
# the bar for two, and the log's line counts the minute before it.
AWAKE, SAID, COUNTED = 60, 120, 60
SPARE = 10
# The app writes its line every 60 seconds: this many without one is a line that was not written.
UNSAID = 90
# While a crew is at work a task of it is done in this many seconds at the least, by the average. Two are, in some 50.
DONE = 60


class Night:
    """When everything happens, in seconds from the start, for a night of `minutes`."""

    def __init__(self, minutes):
        self.end = minutes * 60
        self.last = self.end * 4 // 5
        self.round = max(300, self.end // 20)
        self.busy = self.round // 3
        self.crew = (self.end * 2 // 5, self.end * 3 // 5)


class Desk:
    """Claude's door into the app, on this computer: how the crew is begun and the pages are asked after."""

    def __init__(self, port, token):
        self.at = f"http://127.0.0.1:{port}/mcp"
        self.heads = {"Authorization": f"Bearer {token}", "Content-Type": "application/json",
                      "Accept": "application/json, text/event-stream"}
        self.n = 0

    def ask(self, method, given):
        self.n += 1
        body = json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": given}).encode()
        # Straight there, whatever proxy this computer goes out by.
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with opener.open(urllib.request.Request(self.at, body, self.heads), timeout=90) as said:
            session = said.headers.get("Mcp-Session-Id")
            if session:
                self.heads["Mcp-Session-Id"] = session
            text = said.read().decode()
        if text.startswith(("event:", "data:")):
            text = next(line[5:] for line in reversed(text.splitlines()) if line.startswith("data:"))
        return json.loads(text)["result"]

    def opened(self):
        """Whether the door answers yet."""
        try:
            self.ask("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                    "clientInfo": {"name": "soak", "version": "1"}})
            return True
        except (OSError, KeyError, ValueError):
            return False

    def tool(self, name, **given):
        result = self.ask("tools/call", {"name": name, "arguments": given})
        return "".join(part.get("text", "") for part in result["content"]), bool(result.get("isError"))


def free():
    with socket.socket() as one:
        one.bind(("127.0.0.1", 0))
        return one.getsockname()[1]


class Run:
    """The app open for a night, and what was done to it."""

    def __init__(self, app, night, out, minutes, library=None):
        self.out, self.plan = pathlib.Path(out), Night(minutes)
        self.out.mkdir(parents=True, exist_ok=True)
        # A runner's own folder first: Windows' usual one is told by a short name (RUNNER~1), which is another path to the app.
        self.home = pathlib.Path(tempfile.mkdtemp(prefix="neue-night-", dir=os.environ.get("RUNNER_TEMP")))
        self.data = self.home / "data"
        if library:
            shutil.copytree(library, self.data)
        self.did = {"library": bool(library), "minutes": minutes, "began": time.time(), "rests": [], "rounds": [], "crews": [], "refused": [],
                    "words": []}
        door, model, token = free(), free(), secrets.token_urlsafe(32)
        self.env = {**os.environ, "NEUE_RS_DATA_DIR": str(self.data)}
        self.answers, self.over = self.home / "answers", self.home / "over"
        self.model = subprocess.Popen([sys.executable, str(HERE / "model.py"), str(model), "0.15", str(self.answers), str(self.over)])
        # What fills the folder writes only within the system's temporary one, which for it alone is the night's own.
        within = {**self.env, **dict.fromkeys(("TEMP", "TMP", "TMPDIR"), str(self.home))}
        filled = subprocess.run([night, str(SCENE), f"http://127.0.0.1:{model}/v1", str(door), token], env=within, check=False)
        if filled.returncode:
            self.model.terminate()
            raise SystemExit("the data folder could not be filled")
        self.desk = Desk(door, token)
        self.app = subprocess.Popen([app], env=self.env, stdout=open(self.out / "stdout.txt", "wb"), stderr=subprocess.STDOUT)
        self.hands = system.hands()(self.app.pid)
        if hasattr(self.hands, "footprint"):
            self.did["footprint"], self.did["kinds"] = [], []
            threading.Thread(target=self.weighs, daemon=True).start()
        self.cover = None
        self.touched = self.spoke = 0.0

    def weighs(self):
        """What the system counts as the app's, every minute until it ends, and of which kinds. All its words are kept beside."""
        while self.up():
            began, at, told = time.time(), self.now(), self.hands.regions(self.app.pid)
            held = system.footprint_of(told)
            if held is not None:
                self.did["footprint"].append([at, held])
                self.did["kinds"].append([at, system.kinds_of(told)])
            with open(self.out / "memory.txt", "a", encoding="utf-8") as to:
                to.write(f"==== {at:.0f} s\n{told}\n{self.hands.beside(self.app.pid)}\n")
            time.sleep(max(0, began + 60 - time.time()))

    def now(self):
        return time.time() - self.did["began"]

    def say(self, words):
        self.did["words"].append(f"{int(self.now()) // 60:3} min  {words}")
        print(self.did["words"][-1], flush=True)

    def up(self):
        return self.app.poll() is None

    def until(self, does, seconds, what):
        end = time.time() + seconds
        while time.time() < end:
            if not self.up():
                raise SystemExit(f"the app ended while waiting for {what}")
            if does():
                return
            time.sleep(1)
        raise SystemExit(f"{what} never came")

    def asks(self, name, quietly=False, **given):
        """A tool at Claude's door, written down where it was refused."""
        self.spoke = self.now()
        try:
            text, refused = self.desk.tool(name, **given)
        except (OSError, KeyError, ValueError) as why:
            text, refused = str(why), True
        if refused and not quietly:
            self.did["refused"].append(f"{name}: {text[:120]}")
            self.say(f"{name} was refused: {text[:200]}")
        return None if refused else text

    def sends(self, does, *given, **how):
        """Something for the app's window alone: looked at right before, brought in front where it is not, and the night is over
        where it will not come, for the keys would go to whatever else is there."""
        if not self.hands.in_front():
            self.hands.front()
            end = time.time() + 5
            while not self.hands.in_front():
                if time.time() > end:
                    standing = getattr(self.hands, "standing", lambda: "")()
                    raise SystemExit("the app's window did not come in front, and nothing was typed anywhere else"
                                     + (f": {standing}" if standing else ""))
                time.sleep(0.2)
        does(*given, **how)

    def turns(self, page):
        key, shift, _ = PAGES[page]
        self.sends(self.hands.key, key, ctrl=True, shift=shift)

    def uses(self, seconds, first, leaves):
        """The pages turned for `seconds` from the one at `first`, each moved over, scrolled and searched; `leaves` on show."""
        end = self.now() + seconds
        page = first
        width, height = self.hands.screen()
        while self.now() < end and self.up():
            self.turns(page % len(PAGES))
            time.sleep(0.5)
            for i in range(40):
                self.hands.move(width * (15 + (i * 17) % 70) / 100, height * (15 + (i * 7) % 70) / 100)
                if i % 4 == 3:
                    self.sends(self.hands.wheel, down=i < 24)
                time.sleep(0.05)
            self.sends(self.hands.key, "slash")
            for letter in "lantern":
                self.sends(self.hands.key, letter)
                time.sleep(0.06)
            time.sleep(1)
            for key in ["back"] * len("lantern") + ["escape"] * 2:
                self.sends(self.hands.key, key)
            page += 1
        self.turns(leaves)
        time.sleep(0.5)
        self.touched = self.now()

    def rests(self, until, behind=False, work=False):
        """Nobody there until `until`, a crew kept at `work` or not. From when nothing may be drawn is written down."""
        quiet = max(self.touched + AWAKE, self.spoke + SAID) + COUNTED + SPARE
        # The log's clock is in whole seconds: a line said to be just before the end may be of what came after it.
        self.did["rests"].append({"from": quiet, "to": until - 2, "behind": behind})
        looked = self.now()
        while self.now() < until and self.up():
            time.sleep(1)
            if work and self.now() - looked > 30:
                self.crew()
                looked = self.now()

    def faces(self, turn, work):
        """Ai's panel open with Chessy in it one round, with Ai the next, and shut for the third. Shut while a crew is at `work`:
        the panel has the keys, and an Escape there is a person's own Stop."""
        self.asks("desk_inbox")
        persona = "chessy" if turn % 3 == 0 else "ai"
        self.asks("desk_set_prefs", patch={"ai": {"persona": persona, "panelOpen": turn % 3 != 2 and not work}})

    def crew(self):
        """The crew kept at work: another is begun where the last has ended, and refused where it has not."""
        # Nothing of Claude's is done while a word of Ai's is unread.
        self.asks("desk_inbox")
        began = self.asks("desk_crew", quietly=True, op="start", preset="look-only", inside_only=True, minutes=120,
                          brief="Look up the made-up cards, two at a time, and report.")
        if began:
            self.did["crews"].append({"at": self.now(), "said": began[:200]})
            # The panel comes out with it.
            self.asks("desk_set_prefs", patch={"ai": {"panelOpen": False}})
            self.say(f"crew {len(self.did['crews'])} at work")

    def crew_ends(self):
        self.did["ended"] = self.now()
        # A stop ends the crew's tasks, and the one that leads them would send others: it is told that it is done.
        self.over.touch()
        said = re.search(r"in conversation ([\w-]+)", self.did["crews"][-1]["said"]) if self.did["crews"] else None
        if said:
            self.asks("desk_crew", quietly=True, op="stop", conversation=said.group(1))

    def whole(self):
        self.until(self.desk.opened, 120, "the app's door")
        self.until(self.hands.find, 60, "the app's window")
        # As large as the screen, once: `sends` brings it in front from here on.
        self.hands.front()
        self.say("open")
        self.asks("desk_ai_tool", tool="duel_setup", input={})
        plan, turn, at_work = self.plan, 0, False
        while self.now() < plan.last and self.up():
            began = self.now()
            work = plan.crew[0] <= began < plan.crew[1]
            if at_work and not work:
                self.crew_ends()
            at_work = work
            self.faces(turn, work)
            if work:
                self.crew()
            leaves = [page for page in range(len(PAGES)) if page != WORLD][turn % (len(PAGES) - 1)]
            used = self.now()
            self.uses(plan.busy, turn, leaves)
            self.did["rounds"].append({"from": used, "to": self.now(), "left": PAGES[leaves][2], "seen": self.sees()})
            self.rests(min(began + plan.round, plan.last), work=work)
            turn += 1
        if self.up():
            self.say("behind another window")
            self.hands.move(5, 5)
            self.cover = subprocess.Popen([sys.executable, str(HERE / "cover.py")])
            time.sleep(5)
            self.did["covered"] = not self.hands.in_front()
            self.touched = self.now()
            self.rests(plan.end, behind=True)

    def sees(self):
        """The page the app itself says it shows, so that a night in which no key arrived is not taken for one."""
        page = re.search(r"(?m)^Page in view: (.*)$", self.asks("desk_status") or "")
        self.touched = self.now()
        return page.group(1).strip() if page else ""

    def ends(self):
        self.did["up"] = self.up()
        if self.up() and sys.platform == "darwin":
            told = subprocess.run(["ps", "-o", "rss=", "-p", str(self.app.pid)], capture_output=True, text=True, check=False).stdout
            self.say(f"ps says {int(told or 0) // 1024} MB, and the system's own count is {self.hands.footprint(self.app.pid) or 0:.0f} MB")
        if self.cover:
            self.cover.terminate()
            time.sleep(1)
        if self.up():
            try:
                self.sends(self.hands.close)
            except SystemExit as why:
                self.say(str(why))
            try:
                self.app.wait(60)
            except subprocess.TimeoutExpired:
                self.say("it did not close when it was asked to")
                self.app.kill()
        self.did["code"] = self.app.wait()
        self.model.terminate()
        self.did["answers"] = self.answers.stat().st_size if self.answers.exists() else 0
        # The app's own log and its crashes. Its folder's keys are the night's own, and stay behind all the same.
        for name in ("logs", "crashes"):
            if (self.data / name).is_dir():
                shutil.copytree(self.data / name, self.out / name, dirs_exist_ok=True)
        for log in (self.data / "ai" / "crews").glob("*/log-*.jsonl"):
            (self.out / "crews" / log.parent.name).mkdir(parents=True, exist_ok=True)
            shutil.copy(log, self.out / "crews" / log.parent.name)
        (self.out / "night.json").write_text(json.dumps(self.did, indent=1))
        shutil.rmtree(self.home, ignore_errors=True)


# ---- the reading ------------------------------------------------------------------------------------------------------------

# What is the process's alone; where the system tells the app no such thing, what of it is in memory.
MINUTE = re.compile(r"^(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d)  memory "
                    r"(?:.*?\b(?:private|anonymous)|(?!.*\b(?:private|anonymous) \d).*?\bresident) (\d+) MB"
                    r"(?:.*?(\d+) frames in the last minute)?")


def minutes_of(out, began):
    """The app's minute lines: seconds from the start, private MB, and the frames, none where the line says none."""
    rows = []
    for name in ("neue.1.log", "neue.log"):
        log = out / "logs" / name
        for line in log.read_text(encoding="utf-8", errors="replace").splitlines() if log.exists() else []:
            found = MINUTE.match(line)
            if found:
                at = datetime.datetime.strptime(found.group(1), "%Y-%m-%d %H:%M:%S").timestamp() - began
                rows.append((at, int(found.group(2)), None if found.group(3) is None else int(found.group(3))))
    return rows


def weighed(rows, footprint):
    """The minutes with what the system counted in place of what the app said, and those it said nothing near of."""
    held, without = [], []
    for at, _, frames in rows:
        near = min(footprint, key=lambda one: abs(one[0] - at), default=None)
        if near is None or abs(near[0] - at) > UNSAID:
            without.append(at)
        else:
            held.append((at, round(near[1]), frames))
    return held, without


def climb(rows):
    """MB an hour, by the least squares line through (seconds, MB); none of fewer than three."""
    if len(rows) < 3:
        return None
    n = len(rows)
    x, y = sum(at for at, *_ in rows) / n, sum(row[1] for row in rows) / n
    over = sum((at - x) ** 2 for at, *_ in rows)
    return 3600 * sum((row[0] - x) * (row[1] - y) for row in rows) / over if over else None


def rise(rows):
    """What `climb` comes to from the first of the rows to the last, in MB."""
    an_hour = climb(rows)
    return None if an_hour is None else an_hour * (rows[-1][0] - rows[0][0]) / 3600


def said(rows):
    return "not known" if climb(rows) is None else f"{rise(rows):+.1f} MB ({climb(rows):+.1f} an hour)"


def tasks_of(out, began):
    """How each task of the crews ended, by their own logs: seconds from the start, in what state, and in what words."""
    ends = []
    for log in sorted((out / "crews").glob("*/log-*.jsonl")):
        for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
            entry = json.loads(line)
            if entry["kind"] == "ended":
                ends.append((entry["at"] / 1000 - began, entry.get("state"), entry.get("text", "")))
    return sorted(ends, key=lambda end: end[0])


def of_the_crews(did, tasks):
    """What makes the crews' part no work: none begun, a model hardly asked, a task that did not end well, or too few that did."""
    if not did["crews"]:
        yield "no crew was at work"
        return
    # What the end of their part cut off is no fault of theirs.
    ended = did.get("ended", did["minutes"] * 60)
    least = int(ended - did["crews"][0]["at"])
    if did["answers"] < least // ASKED:
        yield f"the crews asked the model {did['answers']} times, and a crew at work {least // ASKED} at the least"
    theirs = [end for end in tasks if end[0] < ended]
    ill = [f"{state} at {int(at) // 60} min: {words[:80]}" for at, state, words in theirs if state != "done"]
    if ill:
        yield f"{len(ill)} of the crews' tasks did not end well: {'; '.join(ill[:3])}"
    if len(theirs) - len(ill) < least // DONE:
        yield f"{len(theirs) - len(ill)} of the crews' tasks were done, and a crew at work does {least // DONE} at the least"


def of_the_log(did, rows, lines):
    """What the log itself says against the night: that it ended, and that it was written all along."""
    if did.get("stopped"):
        yield f"the night was stopped: {did['stopped']}"
    if not did.get("up"):
        yield "the app ended before it was asked to"
    if not lines or "  closed " not in lines[-1]:
        yield f"the log does not end in \"closed\": {lines[-1][:160] if lines else 'there is none'}"
    times = [0, *(row[0] for row in rows), did["minutes"] * 60]
    gaps = [f"{int(a) // 60} to {int(b) // 60} min" for a, b in zip(times, times[1:]) if b - a > UNSAID]
    if gaps:
        yield f"the log says nothing from {', '.join(gaps[:6])}"
    without = sum(row[2] is None for row in rows)
    if without:
        yield f"{without} minutes do not say how many frames were drawn"


def of_what_was_done(did, rows, plan):
    """What makes it no night at all: pages that did not come, nothing drawn, something refused."""
    rounds = did["rounds"]
    if len(rounds) < plan.last // plan.round:
        yield f"{len(rounds)} rounds of {plan.last // plan.round} were made"
    astray = [f"{r['seen'] or 'nothing'} for {r['left']} at {int(r['to']) // 60} min" for r in rounds if r["seen"] != r["left"]]
    if astray:
        yield f"another page was shown than was turned to: {'; '.join(astray[:6])}"
    for r in rounds:
        # A line counts the minute before it.
        drawn = [row[2] or 0 for row in rows if r["from"] + 30 <= row[0] <= r["to"] + 30]
        if max(drawn, default=0) < DRAWN:
            yield f"the round at {int(r['from']) // 60} min drew {max(drawn, default=0)} frames in its busiest minute"
            break
    if not did.get("covered"):
        yield "the last part was not behind another window"
    if did["refused"]:
        yield f"the app refused what was asked of it: {'; '.join(did['refused'][:4])}"


def of_memory(used, second, behind):
    """Where private memory climbs: each of the lines that are drawn through it, against its own bound."""
    for name, rows in used:
        if climb(rows) is not None and climb(rows) > USED and rise(rows) > USED_LEAST:
            yield f"private memory climbs while it is used, {name} the crew: {said(rows)}, past {USED} an hour"
    if climb(second) is None or climb(behind) is None:
        yield "too few minutes at rest to draw a line through"
        return
    if rise(second) > RISE:
        yield f"private memory climbs over the second half: {said(second)}, past {RISE} MB"
    if rise(behind) > IDLE:
        yield f"private memory climbs with nobody there: {said(behind)}, past {IDLE} MB"


def steps(did):
    """Where the system's count of a Mac's app went up or down by STEP between two minutes, and which kinds of memory did."""
    counts, kinds = did.get("footprint", []), did.get("kinds", [])
    for (_, was), (at, now), (_, of), (_, by) in zip(counts, counts[1:], kinds, kinds[1:]):
        if abs(now - was) < STEP:
            continue
        moved = sorted(((by.get(kind, 0) - of.get(kind, 0), kind) for kind in {*of, *by}), key=lambda one: -abs(one[0]))
        yield f"at {at / 60:.1f} min {now - was:+.1f} MB: " + ", ".join(f"{kind} {mb:+.1f}" for mb, kind in moved[:6] if abs(mb) >= 0.5)


def read(out):
    """What a night kept in `out` came to: its lines in Markdown, and why it fails."""
    did = json.loads((out / "night.json").read_text())
    rows, tasks = minutes_of(out, did["began"]), tasks_of(out, did["began"])
    of_the_app, unweighed = rows, []
    if "footprint" in did:
        rows, unweighed = weighed(rows, did["footprint"])
    log = out / "logs" / "neue.log"
    lines = log.read_text(encoding="utf-8", errors="replace").splitlines() if log.exists() else []
    plan = Night(did["minutes"])
    # While a crew works its words are drawn; a while after it was stopped nothing is.
    ended = did.get("ended", plan.crew[1]) + 300
    before = [rest for rest in did["rests"] if rest["to"] <= plan.crew[0]]
    after = [rest for rest in did["rests"] if rest["from"] >= ended]
    quiet = [(row, rest) for rest in before + after for row in rows if rest["from"] <= row[0] <= rest["to"]]
    drew = [f"{row[2]} at {int(row[0]) // 60} min" + (", behind" if rest["behind"] else "") for row, rest in quiet if row[2]]

    def ends(rests):
        """The last minute of each rest."""
        within = ([row for row in rows if rest["from"] <= row[0] <= rest["to"]] for rest in rests if not rest["behind"])
        return [each[-1] for each in within if each]

    # The first round fills what a page makes once.
    used = [("before", ends(before)[1:]), ("after", ends(after))]
    behind = [row for row, rest in quiet if rest["behind"]]
    second = [row for row in ends(did["rests"]) if row[0] >= plan.end / 2] + behind

    wrong = [*of_the_log(did, of_the_app, lines), *of_what_was_done(did, rows, plan), *of_the_crews(did, tasks)]
    if unweighed:
        wrong.append(f"the system did not say what the app held in {len(unweighed)} minutes, the first at {int(unweighed[0]) // 60} min")
    if drew:
        wrong.append(f"frames were drawn at rest: {'; '.join(drew[:12])}")
    if len(quiet) < 3 or not behind:
        wrong.append(f"only {len(quiet)} minutes were at rest: too few to say")
    wrong += of_memory(used, second, behind)
    left = ends(after)[0][1] - ends(before)[-1][1] if ends(before) and ends(after) else None
    if left is not None and left > CREWS:
        wrong.append(f"the crews left {left} MB behind, past {CREWS}")

    on = " with a year's library" if did.get("library") else ""
    text = [f"### A night of the Rust app: {did['minutes']} minutes on {sys.platform}{on}", "",
            "**Passed.**" if not wrong else "**Failed.** " + "; ".join(wrong) + ".", ""]
    if did["minutes"] < 300:
        text += ["This was not a whole night: it shows that the night runs, and not that nothing leaks. A leak of 12 MB an hour is "
                 f"{did['minutes'] / 5:.0f} MB in it.", ""]
    text += ["| | |", "| --- | --- |"]
    if rows:
        tops = max(rows, key=lambda row: row[1])
        named = "The system's count of its memory (physical footprint)" if "footprint" in did else "Private memory"
        text.append(f"| {named}, first minute, most, last | {rows[0][1]}, {tops[1]} (at {int(tops[0]) // 60} min), {rows[-1][1]} MB |")
    if "footprint" in did and of_the_app:
        each = [row[1] for row in of_the_app]
        text.append(f"| What the app itself says is in memory, first minute, most, last | {each[0]}, {max(each)}, {each[-1]} MB |")
    text += [f"| Climb while used, {name} the crew (at most {USED} an hour) | {said(points)} |" for name, points in used]
    text.append(f"| What the crews' part left (at most {CREWS} MB) | {'not known' if left is None else f'{left:+} MB'} |")
    text += [f"| Climb over the second half (at most {RISE} MB) | {said(second)} |",
             f"| Climb in the last part alone, behind (at most {IDLE} MB) | {said(behind)} |",
             f"| Minutes at rest, and frames drawn in them | {len(quiet)}, {sum(row[2] or 0 for row, _ in quiet)} |",
             f"| Frames in the busiest minute | {max((row[2] or 0 for row in rows), default=0)} |",
             f"| Rounds, crews begun, their tasks done, the model's answers | {len(did['rounds'])}, {len(did['crews'])}, "
             f"{sum(state == 'done' for _, state, _ in tasks)}, {did['answers']} |", "",
             *([f"Where the system's count moved by {STEP} MB from one minute to the next, and what did:", "",
                *(f"- {step}" for step in steps(did)), ""] if "kinds" in did else []),
             "<details><summary>Every minute: private MB, frames</summary>", "", "```",
             *(f"{int(at) // 60:4}  {held:5}  {'?' if frames is None else frames:>5}" for at, held, frames in rows), "```", "</details>"]
    kept = "".join(f"{int(at)},{held},{'' if frames is None else frames}\n" for at, held, frames in rows)
    (out / "minutes.csv").write_text("seconds,privateMb,frames\n" + kept)
    text = "\n".join(text) + "\n"
    (out / "summary.md").write_text(text, encoding="utf-8")
    return text, wrong


def main(argv):
    if len(argv) in (5, 6, 7) and argv[1] == "run":
        reach = system.hands()
        missing = reach.needs() if reach else ["a screen (DISPLAY)"]
        if missing:
            raise SystemExit(f"this needs {', '.join(missing)}")
        night = Run(argv[2], argv[3], argv[4], int(argv[5]) if len(argv) > 5 else 300, argv[6] if len(argv) == 7 else None)
        try:
            night.whole()
        except SystemExit as why:
            night.did["stopped"] = str(why)
            night.say(night.did["stopped"])
        finally:
            night.ends()
        out = night.out
    elif len(argv) == 3 and argv[1] == "read":
        out = pathlib.Path(argv[2])
    else:
        raise SystemExit(__doc__)
    text, wrong = read(out)
    print(text)
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
