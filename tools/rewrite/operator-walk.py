"""Claude at your desk, walked as Claude walks it: a client that speaks MCP over HTTP to an app that is really running, in a
folder of its own with made-up cards. `operator-walk.sh` builds both apps and calls this.

    operator-walk.py --rust <the program> [--kotlin <a file with its class path>] [--keep <folder>] [--show]

Each app is started twice before it is asked anything: once to make its library, and again with the operator on, as after a
restart. Then every call of the walk is made, a second start is tried on the same folder, the app is told to close and started once
more, and the operator turns itself off. What must hold is checked in each app by itself. Where both ran, their answers are laid
side by side: the lines known to differ are named in KNOWN with why, and any other line that differs is a failure.

It opens no way out of this machine: the apps are given a proxy that is not there.
"""

import argparse
import base64
import difflib
import json
import os
import re
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent.parent
SCENE = HERE / "fixtures/ui/builder"
DECK = "made-up-deck"
FIRST = "Made-up Lantern"
WAIT = 120

# What the walk asks, in order: a name for it, the tool, what it is given, and whether it must be refused.
ASKS = [
    ("hello", "desk_hello", {}, False),
    ("status", "desk_status", {}, False),
    ("crashes", "desk_crashes", {}, False),
    ("tree", "desk_tree", {}, False),
    ("screenshot", "desk_screenshot", {}, False),
    ("a part of it", "desk_screenshot", {"crop": {"x": 0, "y": 0, "w": 200, "h": 100}}, False),
    ("files", "desk_files", {}, False),
    ("the log", "desk_log", {"tail": 5}, False),
    ("settings", "desk_prefs", {}, False),
    ("runs", "desk_runs", {}, False),
    ("inbox", "desk_inbox", {}, False),
    ("digest", "desk_digest", {}, False),
    ("decisions", "desk_decisions", {}, False),
    ("measures", "desk_measures", {}, False),
    ("feedback", "desk_feedback", {}, False),
    ("the keys' file", "desk_read", {"path": "secrets/credentials.json"}, True),
    ("a way out of the folder", "desk_read", {"path": "../outside.txt"}, True),
    ("an action", "desk_action", {"action": "GO_DECKS"}, False),
    ("where that led", "desk_status", {}, False),
    ("an action there is none of", "desk_action", {"action": "FLY"}, True),
    ("the phone", "desk_action", {"action": "PHONE_OPEN"}, False),
    ("the phone's tree", "desk_tree", {"window": "phone"}, False),
    ("the phone closed", "desk_action", {"action": "PHONE_CLOSE"}, False),
    ("a tool of Ai's: a card", "desk_ai_tool", {"tool": "card_info", "input": {"cards": [FIRST]}}, False),
    ("a tool of Ai's: the decks", "desk_ai_tool", {"tool": "list_decks", "input": {}}, False),
    ("a tool of Ai's: a sum", "desk_ai_tool", {"tool": "calculate", "input": {"expression": "2+2"}}, False),
    ("a tool there is none of", "desk_ai_tool", {"tool": "fly", "input": {}}, True),
    ("a setting", "desk_set_prefs", {"patch": {"theme": "INK"}}, False),
    ("a setting there is none of", "desk_set_prefs", {"patch": {"fly": True}}, True),
    ("its own door", "desk_set_prefs", {"patch": {"operator": {"door": True}}}, True),
    ("where keys are sent", "desk_set_prefs", {"patch": {"ai": {"connections": []}}}, True),
    ("a crew with nothing to run on", "desk_crew", {"op": "start", "brief": "Count them", "preset": "look-only"}, True),
    ("a crew that is not there", "desk_crew", {"op": "stop", "conversation": "nobody"}, True),
    ("a turn with nobody there", "desk_ai_say", {"words": "Hello"}, True),
    ("a note", "desk_note", {"text": "A made-up word", "request_id": "walk-1"}, False),
    ("the window with it", "desk_tree", {}, False),
    ("the same note again", "desk_note", {"text": "A made-up word", "request_id": "walk-1"}, False),
    ("what has come since", "desk_wait", {"seconds": 1}, False),
]

ASKED = {name: tool for name, tool, _, _ in ASKS}

# The lines known to be otherwise in the two, by the answer they are in, and why. All others must be the same.
KNOWN = {
    "(what it says of itself)": (r'"(name|title|version|instructions)":', "the preview says which app it is"),
    "(its tools)": (r'"name": "desk_lab"', "the harness lab comes with its own slice"),
    "hello": (r"the operator's contract|^Operate, as kai", "the app's name, and no desk_lab"),
    "status": (r"^App: |^Running for: ", "the app's name, and what a Java program says of its memory"),
    "files": (r"kai_master_tool|neue-rs-|neue\.lock|nmtbackup|ai/$|run/$|cli-run/|updates/|notes\.json|desk\.id", "each app's own files"),
    "the log": (r"^<when>", "each app's own words"),
    "settings": (r'"window"|"(x|y|width|height|maximised)": |^    },$|"seen": ', "where the window stood, kept as it is moved"),
    "a crew with nothing to run on": (r"^Not started: ", "Rust says which of the two it is"),
}
KNOWN["the settings again"] = KNOWN["settings"]
KNOWN["where that led"] = KNOWN["status"]
KNOWN["what it did"] = (r'"why":"(No tree|Not started): ', "how often the phone's window was asked for, and the crew's words above")
# What Kotlin's window offers and Rust's did not as the walk went by: the card read is the one under a pointer nobody moves.
READ = {"Normal", "One more copy", "Spell", "Trap", "Cards like this"}


def fail(words):
    raise SystemExit(f"FAILED: {words}")


def free():
    with socket.socket() as held:
        held.bind(("127.0.0.1", 0))
        return held.getsockname()[1]


class App:
    """One of the two, in a home of its own."""

    def __init__(self, name, version, command, folder, library, home):
        self.name, self.version, self.command, self.home = name, version, command, home
        self.data = home / "share" / folder
        self.library = self.data / library
        self.port, self.token, self.session = free(), None, None
        self.process = None

    def start(self):
        said = open(self.home / "said.txt", "ab")
        dead = "http://127.0.0.1:9"
        env = {k: v for k, v in os.environ.items() if not re.search("proxy|token|JAVA_TOOL", k, re.I)}
        env |= {"XDG_DATA_HOME": str(self.home / "share"), "HOME": str(self.home), "SKIKO_RENDER_API": "SOFTWARE"}
        env |= {name: dead for name in ("HTTPS_PROXY", "HTTP_PROXY", "https_proxy", "http_proxy")}
        env["NO_PROXY"] = "127.0.0.1"
        return subprocess.Popen(self.command, env=env, cwd=self.home, stdout=said, stderr=said)

    def opened(self, what, has):
        until = time.monotonic() + WAIT
        while not (found := has()):
            if self.process.poll() is not None or time.monotonic() > until:
                said = (self.home / "said.txt").read_text(errors="replace")[-3000:]
                fail(f"{self.name}: never {what} (it is {self.process.poll()})\n{said}\n{self.log()[-3000:]}")
            time.sleep(0.2)
        return found

    def log(self):
        log = self.data / "logs/neue.log"
        return log.read_text(encoding="utf-8", errors="replace") if log.is_file() else ""

    def closes(self):
        """The system asks it to stop, as at a logout: it keeps what is owed and says that it closed."""
        self.process.send_signal(signal.SIGTERM)
        try:
            self.process.wait(60)
        except subprocess.TimeoutExpired:
            self.process.kill()
            fail(f"{self.name}: it did not close in a minute")

    def lays(self):
        """The cards, a deck and the operator's switch, as its page would have left them."""
        library = sqlite3.connect(self.library)
        row = library.execute("SELECT prefValue FROM preferenceEntity WHERE prefKey = 'neue.ui'").fetchone()
        settings = json.loads(row[0]) if row else {}
        settings.setdefault("operator", {}).update(on=True, port=self.port)
        settings.setdefault("start", {}).update(
            done=["look", "play", "decks", "sync", "ai", "art", "voice", "world", "record", "lounge"], seen="9.9.9"
        )
        cards = json.loads((SCENE / "pool.json").read_text())["data"]
        main, extra, side = deck((SCENE / "deck.ydkx").read_text())
        with library:
            library.execute("INSERT OR REPLACE INTO preferenceEntity VALUES ('neue.ui', ?)", (json.dumps(settings),))
            library.execute("DELETE FROM cardEntity")
            library.executemany(
                "INSERT INTO cardEntity(id, name, type, frameType, description, race, attribute, atk, def, level)"
                " VALUES (:id, :name, :type, :frameType, :desc, :race, :attribute, :atk, :def, :level)",
                [dict.fromkeys(("race", "atk", "def", "level")) | {"attribute": "UNKNOWN"} | card for card in cards],
            )
            library.execute("INSERT OR REPLACE INTO cardSyncState VALUES (1, ?, ?)", (int(time.time() * 1000), len(cards)))
            library.execute(
                "INSERT OR REPLACE INTO deckEntity VALUES (?, 'A made-up deck', ?, ?, ?, '', NULL, 1, 1)",
                (DECK, main, extra, side),
            )
        library.close()

    def comes_up(self):
        """Started, and its operator open by itself."""
        alive = self.data / "operator/alive.json"
        before = alive.read_text() if alive.is_file() else ""
        self.process = self.start()

        def stamp():
            text = alive.read_text() if alive.is_file() else ""
            return text != before and '"serverAt"' in text and json.loads(text).get("serverAt")

        self.opened("open its door", stamp)
        self.token = json.loads((self.data / "secrets/credentials.json").read_text())["operator:token"]
        self.session = None

    def knocks(self, body, token=None, method="POST", origin=None):
        """One request: its status, its headers and its answer."""
        headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        headers["Authorization"] = f"Bearer {token or self.token}"
        headers["User-Agent"] = "operator-walk"
        if self.session:
            headers["Mcp-Session-Id"] = self.session
        if origin:
            headers["Origin"] = origin
        data = json.dumps(body).encode() if body is not None else None
        ask = urllib.request.Request(f"http://127.0.0.1:{self.port}/mcp", data, headers, method=method)
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        try:
            with opener.open(ask, timeout=90) as came:
                return came.status, came.headers, came.read().decode()
        except urllib.error.HTTPError as came:
            return came.code, came.headers, came.read().decode()

    def rpc(self, method, params=None):
        status, headers, text = self.knocks({"jsonrpc": "2.0", "id": 1, "method": method, "params": params or {}})
        if status != 200:
            fail(f"{self.name}: {method} came back {status}: {text}")
        if text.startswith(("event:", "data:")):
            text = [line[5:] for line in text.splitlines() if line.startswith("data:")][-1]
        self.session = headers.get("Mcp-Session-Id") or self.session
        came = json.loads(text)
        if "result" not in came:
            fail(f"{self.name}: {method}: {came}")
        return came["result"]

    def shut(self):
        try:
            self.knocks({"jsonrpc": "2.0", "id": 1, "method": "ping"})
            return False
        except (urllib.error.URLError, ConnectionError):
            return True


def deck(text):
    """A deck file's three parts, as the library keeps them."""
    parts, now = {"main": [], "extra": [], "side": []}, None
    for line in text.split("#ydkx-extended")[0].splitlines():
        if line[1:] in parts:
            now = parts[line[1:]]
        elif line.isdigit():
            now.append(line)
    return [",".join(part) for part in parts.values()]


def said(result):
    words = [part["text"] for part in result["content"] if part["type"] == "text"]
    pictures = [part for part in result["content"] if part["type"] == "image"]
    for picture in pictures:
        raw = base64.b64decode(picture["data"])
        kind = {b"\xff\xd8": "image/jpeg", b"\x89P": "image/png"}.get(raw[:2])
        if kind != picture["mimeType"] or len(raw) < 1000:
            fail(f"a picture that is none: {picture['mimeType']}, {len(raw)} bytes")
        words.append(f"({kind})")
    return "\n".join(words)


def walked(app):
    """The whole walk in one app: each answer by its name."""
    app.process = app.start()
    app.opened("made a library", lambda: ready(app.library))
    time.sleep(3)
    app.closes()
    app.lays()
    app.comes_up()
    print(f"{app.name}: open on {app.port}")
    answers = {}

    begun = app.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "walk", "version": "1"}})
    app.knocks({"jsonrpc": "2.0", "method": "notifications/initialized"})
    answers["(what it says of itself)"] = json.dumps(begun, indent=1, ensure_ascii=False)
    tools = app.rpc("tools/list")["tools"]
    answers["(its tools)"] = "\n".join(json.dumps(t, sort_keys=True, ensure_ascii=False) for t in tools)
    for name, tool, given, refused in ASKS:
        began = time.monotonic()
        result = app.rpc("tools/call", {"name": tool, "arguments": given})
        # The phone's window opens as any window does, a moment after it was asked for.
        while name == "the phone's tree" and result.get("isError") and time.monotonic() - began < 5:
            time.sleep(0.1)
            result = app.rpc("tools/call", {"name": tool, "arguments": given})
        took = time.monotonic() - began
        answers[name] = said(result)
        if bool(result.get("isError")) != refused:
            fail(f"{app.name}: {name} ({tool} {given}) was {'answered' if refused else 'refused'}: {answers[name][:1500]}")
        if took > 10:
            fail(f"{app.name}: {name} took {took:.1f} s")

    # What the answers must hold in either: what was asked for was done, and is on the screen.
    if "Page in view: Decks" not in answers["where that led"]:
        fail(f"{app.name}: the action led nowhere: {answers['where that led']}")
    if "Claude: A made-up word" not in answers["the window with it"]:
        fail(f"{app.name}: the note is not in the window")
    for name, words in {"the settings again": ("desk_prefs", {}), "what it did": ("desk_read", {"path": "operator/log.jsonl"})}.items():
        answers[name] = said(app.rpc("tools/call", {"name": words[0], "arguments": words[1]}))
    if '"INK"' not in answers["the settings again"]:
        fail(f"{app.name}: the setting is not kept")
    calls = [json.loads(line) for line in (app.data / "operator/log.jsonl").read_text().splitlines()]
    if len(calls) < len(ASKS) or [c for c in calls if c["tool"] == "desk_note"][0]["input"] != "text: A made-up word":
        fail(f"{app.name}: its calls are not written down: {calls[-3:]}")
    for path in [p for p in app.data.rglob("*") if p.is_file() and "secrets" not in p.parts]:
        if app.token.encode() in path.read_bytes():
            fail(f"{app.name}: the token is in {path.relative_to(app.data)}")
    if any(app.token in answer for answer in answers.values()):
        fail(f"{app.name}: the token is in an answer")

    # A page of the web's is refused by its origin, and a wrong token shut out, while the right one goes on.
    if (code := app.knocks({"jsonrpc": "2.0", "id": 1, "method": "ping"}, origin="https://example.com")[0]) != 403:
        fail(f"{app.name}: a web page got {code}")
    codes = [app.knocks({"jsonrpc": "2.0", "id": 1, "method": "ping"}, token="wrong")[0] for _ in range(7)]
    answers["(a wrong token, seven times)"] = str(codes)
    if 200 in codes:
        fail(f"{app.name}: a wrong token came in: {codes}")
    app.rpc("ping")

    # A second start on the same folder leaves, and the first goes on.
    second = app.start()
    try:
        code = second.wait(60)
    except subprocess.TimeoutExpired:
        second.kill()
        fail(f"{app.name}: a second start stayed open")
    if code != 0 or app.process.poll() is not None:
        fail(f"{app.name}: a second start ended {code}, the first is {app.process.poll()}")
    app.rpc("ping")

    # Closed, it is shut; opened, it is back by itself, with the setting and the first answer to a request it had before.
    app.closes()
    if not app.shut() or "closed" not in app.log().splitlines()[-1]:
        fail(f"{app.name}: it closed without a word: {app.log().splitlines()[-3:]}")
    app.comes_up()
    again = said(app.rpc("tools/call", {"name": "desk_note", "arguments": {"text": "A made-up word", "request_id": "walk-1"}}))
    if again != answers["the same note again"]:
        fail(f"{app.name}: the same request after a restart: {again}")
    # And it turns itself off, its answer first; the app stays open.
    result = app.rpc("tools/call", {"name": "desk_set_prefs", "arguments": {"patch": {"operator": {"on": False}}}})
    answers["itself, off"] = said(result)
    app.opened("shut its door", app.shut)
    if app.process.poll() is not None:
        fail(f"{app.name}: it closed with its door")
    app.closes()
    print(f"{app.name}: walked, {len(answers)} answers")
    return answers


def ready(library):
    if not library.is_file():
        return False
    try:
        with sqlite3.connect(f"file:{library}?mode=ro", uri=True) as open_library:
            return bool(open_library.execute("SELECT count(*) FROM preferenceEntity").fetchone())
    except sqlite3.Error:
        return False


def plain(app, text):
    """An answer without what is only this run's: the hour, the port, the folder, how long and how much."""
    for own in (str(app.data), str(app.home)):
        text = text.replace(own, "<home>")
    text = text.replace(app.version, "<version>").replace(str(app.port), "<port>")
    text = re.sub(r"\d{4}-\d\d-\d\d[ T]\d\d:\d\d(:\d\d)?(\.\d+)?Z?", "<when>", text)
    text = re.sub(r"\b1[78]\d{11}\b", "<when>", text)
    text = re.sub(r',?"ms":\d+|Refused: ', "", text)
    text = re.sub(r"\b\d\d:\d\d(:\d\d)?\b", "<hour>", text)
    return re.sub(r"\b\d+([.,]\d+)?( ?)(ms|MB|KB|GB|B|bytes|s|min)\b", r"<n>\2\3", text)


def offers(tree):
    """What a window's tree says can be pressed, by its first name."""
    kinds = r"push button|check box|combo box|radio button|text field"
    return {name.split(",")[0].split(":")[-1].strip() for name in re.findall(rf'^ *(?:{kinds}) "([^"]+)"', tree, re.M)}


def beside(kotlin, rust, k, r, show):
    """Every answer of the two, side by side. The names of those that differ and nobody said why."""
    other = []
    for name in k:
        if ASKED.get(name) == "desk_tree":
            gone = {one for one in offers(k[name]) - READ if f'"{one}' not in r[name] and one not in offers(r[name])}
            found = [f"Kotlin offers {one}, Rust does not" for one in sorted(gone)]
            why = f"{len(offers(k[name]))} things to press in Kotlin's"
        else:
            known, why = KNOWN.get(name, (r"(?!)", ""))
            lines = [[line for line in plain(app, text).splitlines() if not re.search(known, line)] for app, text in ((kotlin, k[name]), (rust, r[name]))]
            found = [line for line in difflib.unified_diff(*lines, "Kotlin", "Rust", n=0, lineterm="")][2:]
        if name == "(what it says of itself)":
            own = [json.loads(of[name])["instructions"] for of in (k, r)]
            found += [] if own[1].endswith(own[0]) else ["What Rust tells Claude to do does not end in Kotlin's words"]
        print(f"  {name}: {'OTHERWISE' if found else 'the same'}{f' ({why})' if why else ''}")
        if found:
            other.append(name)
            print("\n".join("    " + line[:400] for line in found[:60]))
        elif show:
            print("\n".join("    " + line[:200] for line in r[name].splitlines()[:40]))
    return other


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--rust", type=Path)
    ask.add_argument("--kotlin", type=Path)
    ask.add_argument("--keep", type=Path)
    ask.add_argument("--show", action="store_true")
    of = ask.parse_args()
    folder = of.keep or Path(tempfile.mkdtemp())
    folder.mkdir(parents=True, exist_ok=True)
    apps = []
    if of.kotlin:
        dead = [f"-D{way}.proxy{part}" for way in ("http", "https") for part in ("Host=127.0.0.1", "Port=9")]
        java = ["java", "-Dneue.version=9.9.9", "-Dfile.encoding=UTF-8", *dead, "-cp", of.kotlin.read_text(), "com.kaiharimoto.neue.MainKt"]
        apps.append(App("Kotlin", "9.9.9", java, "neue-master-tool", "kai_master_tool.db", folder / "kotlin"))
    if of.rust:
        apps.append(App("Rust", "0.0.0", [str(of.rust.resolve())], "neue-rs-preview", "neue-rs-store.db", folder / "rust"))
    came = []
    try:
        for app in apps:
            shutil.rmtree(app.home, ignore_errors=True)
            app.home.mkdir(parents=True)
            came.append(walked(app))
            (app.home / "answers.json").write_text(json.dumps(came[-1], indent=1, ensure_ascii=False))
    finally:
        for app in apps:
            if app.process and app.process.poll() is None:
                app.process.kill()
    other = beside(*apps, *came, of.show) if len(came) == 2 else []
    if not of.keep:
        shutil.rmtree(folder, ignore_errors=True)
    if other:
        fail(f"{len(other)} answers differ and nobody said why: {', '.join(other)}")


if __name__ == "__main__":
    sys.stdout.reconfigure(line_buffering=True)
    main()
