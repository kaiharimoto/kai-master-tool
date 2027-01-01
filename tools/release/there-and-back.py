#!/usr/bin/env python3
"""One made-up data folder through one version of the app after another, there and back, and what became of what was in it.

    tools/rewrite/stores.sh --home <made>                                        a folder with one of every store, as Kotlin writes it
    there-and-back.py --year <made>/home-plain <folder>                          the same with a year of use in it beside (year.py)
    xvfb-run -a -s '-screen 0 1600x1000x24' python3 -B tools/release/there-and-back.py <folder> <program> <program>...

Each program is the app itself: a released package's, taken out with `dpkg -x` and not installed, or one built with
`NEUE_VERSION=<x> cargo build -p neue-app --bin neue-preview --features switched`. The same one may be named twice, for the way back.
Every one opens the folder by its own first start, is used as Claude at the desk uses it (a deck, a web, a game, a play, a word of memory,
and a goal where there are goals), and is closed as a logout closes it. Before and after each the whole folder is read: a deck, a setting,
a key of a document or a file that is gone or shorter is said, and ends it badly. Linux; made-up data alone, in the folder given. It reaches
no network but its own made-up GitHub.
"""
import argparse
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REWRITE = Path(__file__).resolve().parents[1] / "rewrite"
sys.path.insert(0, str(REWRITE))

import walk_pretends as pretends  # noqa: E402
from walk_app import App, said  # noqa: E402
from walk_systems import THIS  # noqa: E402

LIBRARY = "kai_master_tool.db"
# What an app writes for itself as it runs, or keeps of this folder.
ITS_OWN = re.compile(r"(^|/)(logs|neue\.(open|lock)|operator|crashes|traces|backups|banlists|updates|cli-run|card-art)(/|$)|\.db(-|$)")
# One of each kind of file that came after 2.0.0, under a deck's name (neue-store/tests/stores.txt): put there once a program of 2.1 or
# later has had the folder. The older apps know none of them and have to leave them be, the nine that say
# what this device alone is at too: every older app empties `ai/run/` as it opens, where those stood until they were given a place of
# their own (B1826).
SINCE = [
    "ai/remembered/decks/made-up.json", "ai/better/skills/made-up/5-a1b2c3d4e5f6.json", "ai/brain/made-up/chapters.json", "ai/goals/made-up.json",
    "ai/rules/made-up.json", "ai/questions/made-up.json", "ai/nights/made-up/1-abc.json", "ai/brain/nights.json", "ai/remote/started.json",
    "ai/swarm/made-up/day-stop.json", "duel/net/current.json", "duel/cover.json", "prep/next-round.json", "lounge/rooms/made-up.room",
    *(f"ai/brain/this.device/{name}.json" for name in (
        "questions", "awake", "nights", "nights-seen", "goals", "skill-versions", "skill-versions.unread", "better", "drafts")),
]
COLUMNS = ("name", "main", "extra", "side", "notes", "extendedJson")


def year(made, folder):
    """`made`, which holds one of every store, with the many that a year leaves."""
    with tempfile.TemporaryDirectory() as at:
        many = Path(at) / "year"
        subprocess.run([sys.executable, "-I", str(REWRITE / "year.py"), str(made), str(many)], check=True)
        data = folder / "share/neue-master-tool"
        shutil.copytree(made, data)
        library = sqlite3.connect(data / LIBRARY)
        library.execute("ATTACH ? AS y", (str(many / LIBRARY),))
        with library:
            for table in ("cardEntity", "cardSyncState"):
                library.execute(f"DELETE FROM {table}")
                library.execute(f"INSERT INTO {table} SELECT * FROM y.{table}")
            library.execute("INSERT OR IGNORE INTO deckEntity SELECT * FROM y.deckEntity")
        library.close()
        for file in many.rglob("*"):
            to = data / file.relative_to(many)
            if file.is_file() and not file.name.startswith(LIBRARY) and not to.exists():
                to.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(file, to)
    print(f"{sum(1 for one in data.rglob('*') if one.is_file())} files in {data}")


def holds(data):
    """The decks, the settings, what the library says of itself, and every file."""
    library = sqlite3.connect((data / LIBRARY).as_uri() + "?mode=ro", uri=True, timeout=30)
    try:
        decks = {row[0]: row[1:] for row in library.execute(f"SELECT id, {', '.join(COLUMNS)} FROM deckEntity")}
        settings = dict(library.execute("SELECT prefKey, prefValue FROM preferenceEntity"))
        about = [library.execute(ask).fetchone()[0] for ask in ("SELECT count(*) FROM cardEntity", "PRAGMA user_version", "PRAGMA integrity_check")]
    finally:
        library.close()
    files = {}
    for file in data.rglob("*"):
        name = file.relative_to(data).as_posix()
        if file.is_file() and not ITS_OWN.search(name):
            files[name] = file.read_bytes()
    return decks, settings, about, files


def read(text):
    try:
        return json.loads(text)
    except (ValueError, TypeError):
        return None


def gone(was, now, at=""):
    """The keys of `was` that `now` has not, and the lists that are shorter."""
    if isinstance(was, dict) and isinstance(now, dict):
        for key, value in was.items():
            if key not in now:
                yield f"{at}/{key} is gone"
            else:
                yield from gone(value, now[key], f"{at}/{key}")
    elif isinstance(was, list) and isinstance(now, list):
        if len(now) < len(was):
            yield f"{at} had {len(was)} and has {len(now)}"
        elif len(now) == len(was):
            for n, (one, other) in enumerate(zip(was, now)):
                yield from gone(one, other, f"{at}/{n}")
    elif was is not None and now is None:
        yield f"{at} is empty"


def lost(was, now):
    """Everything of `was` that `now` has not."""
    for name, row in was[0].items():
        if name not in now[0]:
            yield f"the deck {name} is gone"
            continue
        for column, one, other in zip(COLUMNS, row, now[0][name]):
            if one != other and (read(one) is None or read(one) != read(other)):
                yield f"the deck {name}: its {column} is another"
    for key, text in was[1].items():
        if key not in now[1]:
            yield f"the setting {key} is gone"
        elif text != now[1][key]:
            yield from (f"{key}{one}" for one in gone(read(text), read(now[1][key])))
    if was[2][0] > now[2][0] or was[2][1] != now[2][1] or now[2][2] != "ok":
        yield f"the library: cards, schema and whether it is whole were {was[2]} and are {now[2]}"
    for name, body in was[3].items():
        after = now[3].get(name)
        if after is None:
            yield f"{name} is gone"
        elif after != body:
            if name.endswith(".json") and (one := read(body)) is not None:
                yield from (f"{name}{it}" for it in gone(one, read(after)))
            elif len(after) < len(body) or not after.startswith(body[:200]):
                yield f"{name} is shorter, or begins otherwise"


class Installed(App):
    """The app in the folder given, its operator on."""

    def __init__(self, folder, out):
        scratch = Path(tempfile.mkdtemp(prefix="there-and-back-"))
        super().__init__("the app", "", LIBRARY, scratch / "home", lambda _: ([], folder / "share/neue-master-tool"))
        self.out, self.home = out, folder
        library = sqlite3.connect(self.library)
        row = library.execute("SELECT prefValue FROM preferenceEntity WHERE prefKey = 'neue.ui'").fetchone()
        settings = json.loads(row[0]) if row else {}
        settings.setdefault("operator", {}).update(on=True, port=self.port, door=False, hostname="")
        settings.setdefault("start", {})["seen"] = "999.0.0"
        with library:
            library.execute("INSERT OR REPLACE INTO preferenceEntity VALUES ('neue.ui', ?)", (json.dumps(settings),))
        library.close()

    def calls(self, tool, given, may=False):
        """A tool of the operator's. Its first call may only hand over what Ai had written to Claude."""
        for _ in range(3):
            came = self.rpc("tools/call", {"name": tool, "arguments": given})
            if not came.get("isError") or "make it again" not in said(came):
                break
        if came.get("isError") and not may:
            raise SystemExit(f"FAILED: {tool} {given}: {said(came)[:600]}")
        return said(came)

    def does(self, tool, **given):
        return self.calls("desk_ai_tool", {"tool": tool, "input": given})


def uses(app, mark):
    """One of each of what a person makes, all of it called by `mark`."""
    app.does("new_deck", name=mark)
    app.does("create_web", name=mark)
    app.does("playbook_write", op="add", entry={"kind": "principle", "title": mark, "body": f"Count their hand before the last lantern is spent: {mark}.", "source": "person"})
    app.does("log_game", against="Lanterns", turn="first", result="win", note=mark)
    app.does("memory", action="add", scope="user", text=f"A made-up word: {mark}.")
    if "desk_goal" in json.dumps(app.rpc("tools/list")):
        deck = next(iter(holds(app.data)[0]))
        app.calls("desk_goal", {"op": "set", "deck": deck, "words": f"Win more: {mark}", "why": "The event is near.", "proves": [{"kind": "entry", "count": 2}]}, may=True)


def made(now, mark):
    """Which of what `uses` made under `mark` is not there."""
    decks, settings, _, files = now
    there = {
        "deck": any(row[0] == mark for row in decks.values()),
        "web": mark in settings.get("neue.webs", ""),
        "game": mark in settings.get("neue.prep", ""),
        "play": any(mark.encode() in body for name, body in files.items() if name.startswith("ai/playbooks/") and name.endswith(".json")),
        "word": mark.encode() in files.get("ai/USER.md", b""),
    }
    return [what for what, is_there in there.items() if not is_there]


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--year", type=Path, help="make the folder from this one, and no more")
    ask.add_argument("--since", action="store_true", help="put one of each kind of file there that came after 2.0.0, once 2.1 has had the folder")
    ask.add_argument("folder", type=Path)
    ask.add_argument("programs", type=Path, nargs="*")
    given = ask.parse_args()
    folder = given.folder.resolve()
    if given.year:
        return year(given.year.resolve(), folder)
    app = Installed(folder, pretends.GitHub(Path(tempfile.mkdtemp(prefix="github-")), {}, False))
    first, marks, wrong, put = holds(app.data), [], 0, False
    try:
        for n, program in enumerate(given.programs, 1):
            was, app.command, began = holds(app.data), [str(program.resolve())], time.monotonic()
            app.comes_up()
            opened = time.monotonic() - began
            version, mark = json.loads(app.reads("operator/alive.json"))["version"], f"Made at turn {n}"
            marks.append(mark)
            # What it does by itself as it opens, a backup among it.
            time.sleep(5)
            uses(app, mark)
            time.sleep(2)
            app.closes()
            now = holds(app.data)
            missing = list(lost(was, now))
            bad = missing + [f"the {what} of “{of}” is not there" for of in marks for what in made(now, of)]
            wrong += len(bad)
            print(f"{n}. {version}, open after {opened:.1f} s: {len(now[0])} decks, {len(now[3])} files; {'nothing lost' if not bad else f'{len(bad)} LOST'}", flush=True)
            fresh = sorted(set(now[3]) - set(was[3]))
            print(f"   new: {', '.join(fresh[:30]) or 'no file'}", flush=True)
            for one in bad[:40]:
                print(f"   LOST: {one}", flush=True)
            if given.since and not put and tuple(map(int, version.split(".")[:2])) >= (2, 1):
                put = True
                for name in SINCE:
                    file = app.data / name
                    if not file.exists():
                        file.parent.mkdir(parents=True, exist_ok=True)
                        file.write_text('{"madeUp":"kept"}')
                print(f"   and {len(SINCE)} files of its kinds are put beside them", flush=True)
    finally:
        if app.pid and THIS.alive(app.pid):
            THIS.kills(app.pid)
    whole = list(lost(first, holds(app.data)))
    print(f"From the first to the last: {'everything that was there is there' if not whole else whole[:40]}")
    sys.exit(1 if wrong or whole else 0)


if __name__ == "__main__":
    main()
