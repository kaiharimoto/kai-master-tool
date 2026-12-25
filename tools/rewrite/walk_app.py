"""The app as `operator-walk.py` and `operator-night.py` start it: in a folder of its own with made-up cards, its operator on, and
asked over HTTP as Claude's client asks it."""

import base64
import json
import os
import re
import shutil
import socket
import sqlite3
import subprocess
import time
import urllib.error
import urllib.request
from pathlib import Path

import walk_pretends as pretends
from walk_systems import HERE, THIS

SCENE = HERE / "fixtures/ui/builder"
DECK = "made-up-deck"
FIRST = "Made-up Lantern"
WAIT = 120
HOST = "desk.example.com"
TUNNEL = "tunnel-of-nobody-4f1c"
KEY = "sk-of-nobody-9a2b"
# The release each is told of, newer than the one that runs.
NEWER = {"Kotlin": "9.9.10", "Rust": "0.9.1"}
PING = {"jsonrpc": "2.0", "id": 1, "method": "ping"}


def fail(words):
    raise SystemExit(f"FAILED: {words}")


def free():
    with socket.socket() as held:
        held.bind(("127.0.0.1", 0))
        return held.getsockname()[1]


class App:
    """One of the two, in a home of its own."""

    def __init__(self, name, version, library, home, stands):
        self.name, self.version, self.home = name, version, home
        shutil.rmtree(home, ignore_errors=True)
        self.command, self.data = stands(self)
        self.library = self.data / library
        self.port, self.token, self.session = free(), None, None
        self.process, self.pid, self.out, self.extra, self.around = None, None, None, {}, None
        # What else is put in its environment.
        self.more = {}
        self.tunnels = pretends.cloudflared(home / "bin")
        # Numbers of its tunnels that something nobody can name runs under: each is said once.
        self.untold = set()

    def start(self):
        said = open(self.home / "said.txt", "ab")
        out = f"http://127.0.0.1:{self.out.port}"
        env = {k: v for k, v in os.environ.items() if not re.search("proxy|token|JAVA_TOOL", k, re.I)}
        self.around = self.around if self.around is not None else THIS.around(self)
        env |= self.around | {"SKIKO_RENDER_API": "SOFTWARE"} | self.more
        env |= {name: out for name in ("HTTPS_PROXY", "HTTP_PROXY", "https_proxy", "http_proxy")}
        env |= {"NO_PROXY": "127.0.0.1", "PATH": f"{self.home / 'bin'}{os.pathsep}{os.environ['PATH']}"}
        return subprocess.Popen(self.command, env=env, cwd=self.home, stdout=said, stderr=said)

    def opened(self, what, has):
        until = time.monotonic() + WAIT
        while not (found := has()):
            if not THIS.alive(self.pid) or time.monotonic() > until:
                said = (self.home / "said.txt").read_text(errors="replace")[-3000:]
                fail(f"{self.name}: never {what} (it {"runs" if THIS.alive(self.pid) else "has ended"})\n{said}\n{self.log()[-3000:]}")
            time.sleep(0.2)
        return found

    def log(self):
        return self.reads("logs/neue.log")

    def reads(self, name):
        """A file of the app's, as it is now; nothing where there is none."""
        try:
            return THIS.read(self.data / name).decode("utf-8", "replace")
        except FileNotFoundError:
            return ""

    def closes(self):
        """Closed as this system's walk closes it: it keeps what is owed and says that it closed."""
        began = self.ran()
        THIS.closes(self.pid)
        self.ends(began)

    def ends(self, began):
        """Gone, and the tunnels it `began` with it."""
        until = time.monotonic() + 60
        while THIS.alive(self.pid):
            if time.monotonic() > until:
                fail(f"{self.name}: it did not close in a minute")
            time.sleep(0.1)
        # Let go of by whoever began it, or it would still be there to a script that waits for it to go.
        if self.pid == self.process.pid:
            self.process.wait(30)
        time.sleep(0.5)
        left = [pid for pid in began if self.tunnel_lives(pid)]
        for pid in left:
            THIS.kills(pid)
        if left:
            fail(f"{self.name}: it closed and left its tunnel running: {left} of {began}; it wrote down {self.reads('operator/tunnel.txt').split()}")

    def tunnel_lives(self, pid):
        """Whether a tunnel of its is running: that program, and not another the system has since given its number to, as Windows soon does."""
        if not THIS.alive(pid):
            return False
        program = THIS.program(pid)
        # Alive still, or it ended between the two questions.
        if not program and THIS.alive(pid) and pid not in self.untold:
            self.untold.add(pid)
            print(f"{self.name}: NOT KNOWN: {pid} was a tunnel's number and is running, and the system does not tell what: it may be a tunnel that was left")
        return Path(program).stem == "cloudflared"

    def ran(self):
        """The tunnels it began, the last one last."""
        return [int(line.split()[0]) for line in self.tunnels.read_text().splitlines()] if self.tunnels.is_file() else []

    def lays(self):
        """The cards, a deck and the operator's switch, as its page would have left them."""
        library = sqlite3.connect(self.library)
        row = library.execute("SELECT prefValue FROM preferenceEntity WHERE prefKey = 'neue.ui'").fetchone()
        settings = json.loads(row[0]) if row else {}
        settings.setdefault("operator", {}).update(on=True, port=self.port, door=True, hostname=HOST)
        settings.setdefault("ai", {}).update(self.extra)
        settings.setdefault("start", {}).update(
            done=["look", "play", "decks", "sync", "ai", "art", "voice", "world", "record", "lounge"], seen="9.9.9"
        )
        cards = json.loads((SCENE / "pool.json").read_text(encoding="utf-8"))["data"]
        main, extra, side = deck((SCENE / "deck.ydkx").read_text(encoding="utf-8"))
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
        keys = self.data / "secrets/credentials.json"
        keys.parent.mkdir(exist_ok=True)
        kept = json.loads(keys.read_text()) if keys.is_file() else {}
        keys.write_text(json.dumps(kept | {"lounge:tunnel": TUNNEL, "ai:c": KEY}))
        keys.chmod(0o600)

    def comes_up(self, begin=True, before=None):
        """Started, or as it starts itself, and its operator open by itself."""
        before = before or self.reads("operator/alive.json")
        if begin:
            self.process = self.start()
            self.pid = self.process.pid

        def stamp():
            text = self.reads("operator/alive.json")
            return text != before and '"serverAt"' in text and json.loads(text).get("serverAt")

        self.opened("open its door", stamp)
        self.token = json.loads(self.reads("secrets/credentials.json"))["operator:token"]
        self.session = None

    def knocks(self, body, token=None, method="POST", origin=None, through=None):
        """One request: its status, its headers and its answer."""
        headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        headers["Authorization"] = f"Bearer {token or self.token}"
        headers["User-Agent"] = "operator-walk"
        if self.session:
            headers["Mcp-Session-Id"] = self.session
        if origin:
            headers["Origin"] = origin
        if through:
            # As cloudflared hands on what Cloudflare was asked, with where it came from.
            headers |= {"CF-Connecting-IP": through, "Host": HOST}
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


def comes_back(app, before):
    """Open again, begun by somebody else, and its operator with it."""
    until = time.monotonic() + WAIT
    while not (found := [pid for pid in THIS.own(app) if app.reads("operator/alive.json") not in (before, "")]):
        if time.monotonic() > until:
            fail(f"{app.name}: it did not come back\n{app.reads('operator/update.log')}\n{app.log()[-3000:]}")
        time.sleep(0.2)
    app.pid = found[0]
    app.comes_up(begin=False, before=before)
    app.rpc("ping")
