"""The app as a Claude at the desk meets it who has never seen it: open, with a made-up home and a model that answers from a script, and one call
at a time from a shell. What a tool's own words lead to is found by whoever plays that Claude, who reads `--tools` and nothing else.

    operator-stranger.py --rust <the program> --keep <folder>          the app, until <folder>/stop is there
    operator-stranger.py --keep <folder> --tools [<name> ...]          what a client is given: the instructions and each tool, or those named
    operator-stranger.py --keep <folder> --ask <tool> ['<its JSON>']   one call and its answer, counted in <folder>/calls.jsonl

The home has a deck with a studied course, one that is not legal, a crash and a newer release. A swarm started with NIGHT in its brief, by `--ask desk_crew`, writes two lines that
wait for a Keep and then ends, as its model does no more. It needs Linux with xvfb and openssl, and opens no way out of this machine (`walk_pretends.py`). The model does as its conversation
asks by a word in it: see `Model`.
"""

import argparse
import json
import sqlite3
import sys
import threading
import time
from pathlib import Path

import walk_pretends as pretends
from walk_app import DECK, NEWER, App, fail, said
from walk_systems import THIS

ILLEGAL = "made-up-four-of-one"
CRASH = {"kind": "caught", "version": "0.0.0", "headline": "panicked: no lantern at 7", "trace": "panicked at crates/neue-pages/src/made_up.rs:7: no lantern at 7",
         "fingerprint": "no lantern | made_up.rs", "id": "a1b2c3d4", "page": "Duel", "running": ["a duel"], "log": ["12:00:00 a duel begins", "12:00:07 no lantern"]}

COURSE = {"id": "lamps", "deckId": DECK, "deckName": "A made-up deck", "title": "Lamps, a course", "author": "A Writer", "start": "https://guides.example/lamps",
          "createdAt": 1, "updatedAt": 2, "listed": True, "state": "DONE",
          "chapters": [{"n": n, "title": title, "url": f"https://guides.example/lamps/{n}", "kind": "TEXT", "state": "NOTED"} for n, title in ((1, "The opening"), (2, "Going second"))]}
PAGES = {"pages/1.md": "Open with Made-up Lantern.\n\nThen Made-up Heron, and keep Made-up Kettle for their answer.\n\nEnd on Made-up Ivory and Made-up Juniper.",
         "pages/2.md": "Going second, clear the board with Made-up Saddle first.\n\nOnly then lead with the Lantern.",
         "notes/1.md": "\u00a71 Lantern, Heron, and the Kettle held back: ends on Ivory and Juniper.", "notes/2.md": "\u00a71 The Saddle before the Lantern."}


def more(app):
    """A deck with four of one card and no forty, a crash of an hour ago, and a course of two lessons that was studied for the other deck."""
    for name, text in {"course.json": json.dumps(COURSE), **PAGES}.items():
        file = app.data / "ai/courses/lamps" / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding="utf-8")
    at = int(time.time() * 1000) - 3_600_000
    library = sqlite3.connect(app.library)
    with library:
        library.execute("INSERT OR REPLACE INTO deckEntity VALUES (?, 'Four of one', ?, '', '', '', NULL, ?, ?)", (ILLEGAL, ",".join(["900000005"] * 4 + ["900000006"] * 3), at, at))
    library.close()
    (app.data / "crashes").mkdir(exist_ok=True)
    (app.data / "crashes/20270101-110000.json").write_text(json.dumps(CRASH | {"at": at}))


class Model(pretends.Model):
    """One that works: a swarm's root has a scout count, writes two lines in the playbook and then finds its provider's limit."""

    def __init__(self):
        super().__init__()
        self.lock, self.turn = threading.Lock(), 0

    def says(self, ask):
        offered = [tool["function"]["name"] for tool in ask.get("tools", [])]
        turns = ask["messages"]
        done = sum(turn["role"] == "tool" for turn in turns)
        brief = json.dumps([turn["content"] for turn in turns if turn["role"] == "user"])
        if "NIGHT" not in brief or "playbook_write" not in offered:
            return None
        if done < 2:
            line = {"kind": "principle", "title": f"Night line {done + 1}", "body": "Hold one back until the other has been answered, or the turn ends with both of them lost.",
                    "cards": [], "sources": [{"ref": "get_deck"}], "confidence": "inferred"}
            return "playbook_write", {"op": "add", "entries": [line]}
        return None


def stage(of):
    folder = of.keep.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "stop").unlink(missing_ok=True)
    app = App("Rust", "0.0.0", "neue-rs-store.db", folder / "rust", lambda app: THIS.stands(app, of.rust))
    app.out = pretends.GitHub(folder / "github", {"neue-rs-v" + NEWER["Rust"]: NEWER["Rust"]}, False)
    app.model = Model()
    app.extra = {"factCheck": False, "active": "c", "connections": [
        {"id": "c", "provider": "custom", "label": "Paper Lamp", "model": "lamp", "baseUrl": app.model.at}]}
    try:
        app.process = app.start()
        app.pid = app.process.pid
        app.opened("drew its window", lambda: "first frame drawn" in app.log() and app.library.is_file())
        time.sleep(3)
        app.closes()
        app.lays()
        more(app)
        app.comes_up()
        (folder / "door.json").write_text(json.dumps({"port": app.port, "token": app.token, "data": str(app.data)}))
        print(f"open on {app.port}; its home is {app.data}")
        while not (folder / "stop").exists():
            time.sleep(0.5)
    finally:
        for pid in [*THIS.own(app), *app.ran()]:
            if THIS.alive(pid):
                THIS.kills(pid)


def client(folder):
    """The same door, for one call."""
    door = json.loads((folder / "door.json").read_text())
    app = App.__new__(App)
    app.name, app.port, app.token, app.session = "Rust", door["port"], door["token"], None
    begun = app.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "stranger", "version": "1"}})
    return app, begun


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--rust", type=Path)
    ask.add_argument("--keep", type=Path, required=True)
    ask.add_argument("--tools", nargs="*")
    ask.add_argument("--ask", nargs="+")
    of = ask.parse_args()
    if of.rust:
        return stage(of)
    app, begun = client(of.keep)
    if of.tools is not None:
        if not of.tools:
            print(begun["instructions"])
        for tool in app.rpc("tools/list")["tools"]:
            if not of.tools or tool["name"] in of.tools:
                print(f"\n## {tool['name']}\n{tool['description']}\n{json.dumps(tool['inputSchema'].get('properties', {}), ensure_ascii=False)}")
        return None
    if not of.ask:
        fail("nothing is asked")
    given = json.loads(of.ask[1]) if len(of.ask) > 1 else {}
    came = app.rpc("tools/call", {"name": of.ask[0], "arguments": given})
    words, wrong = said(came), bool(came.get("isError"))
    with (of.keep / "calls.jsonl").open("a", encoding="utf-8") as log:
        log.write(json.dumps({"tool": of.ask[0], "given": given, "refused": wrong, "words": len(words)}, ensure_ascii=False) + "\n")
    print(f"{'REFUSED ' if wrong else ''}{words}")
    return None


if __name__ == "__main__":
    sys.stdout.reconfigure(line_buffering=True, encoding="utf-8")
    main()
