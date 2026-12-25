"""Claude at your desk, walked as Claude walks it: a client that speaks MCP over HTTP to an app that is really running, in a
folder of its own with made-up cards. `operator-walk.sh` builds both apps and calls this.

    operator-walk.py --rust <the program> [--kotlin <a file with its class path>] [--keep <folder>] [--show]

Each app is started twice before it is asked anything: once to make its library, and again with the operator on, as after a
restart. Then every tool is asked, the door is knocked on through a pretend tunnel, and a second start is tried on the same folder.
Closed and started again, the app has a model: Claude takes a turn with Ai, waits for its answer to be read, and starts a crew. It
restarts itself at Claude's word, and the operator turns itself off. On Windows and a Mac (`walk_systems.py`) it is first kept running
by the system, and is given an update whose installer is none.

What must hold is checked in each app by itself. Where both ran, their answers are laid side by side: the lines known to differ are
named in KNOWN with why, and any other line that differs is a failure. Of a window's tree it is only asked that Rust's offers
whatever Kotlin's does: what Rust's offers besides is not looked at.

It opens no way out of this machine: GitHub, the model and the tunnel are made up (`walk_pretends.py`), and the one proxy the apps are
given leads nowhere else.
"""

import argparse
import difflib
import http.client
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import walk_pretends as pretends
from walk_app import FIRST, KEY, NEWER, PING, TUNNEL, App, comes_back, fail, said
from walk_systems import THIS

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
    ("one to open", "desk_crew", {"op": "open", "conversation": "nobody"}, False),
    ("one to go on with", "desk_crew", {"op": "resume", "conversation": "nobody", "task": "t1"}, True),
    ("a question to answer", "desk_crew", {"op": "answer", "row": "nobody", "yes": True}, True),
    ("a write to keep", "desk_crew", {"op": "keep", "conversation": "nobody", "n": 1}, True),
    ("a write to undo", "desk_crew", {"op": "undo", "conversation": "nobody", "n": 1}, True),
    ("a draft to hold", "desk_crew", {"op": "hold", "campaign": "nobody", "n": 1}, True),
    ("the lab", "desk_lab", {"op": "status"}, False),
    ("the lab's variants", "desk_lab", {"op": "variants"}, False),
    ("a trial there is none of", "desk_lab", {"op": "results", "trial": "nobody"}, True),
    ("the guides", "desk_guide", {}, False),
    ("a guide there is none of", "desk_guide", {"deck": "nobody"}, False),
    ("a newer version", "desk_update", {}, False),
    ("it put in place", "desk_update", {"confirm": True}, True),
    ("a turn with nobody there", "desk_ai_say", {"words": "Hello"}, True),
    ("a note", "desk_note", {"text": "A made-up word", "request_id": "walk-1"}, False),
    ("the window with it", "desk_tree", {}, False),
    ("the same note again", "desk_note", {"text": "A made-up word", "request_id": "walk-1"}, False),
    ("what has come since", "desk_wait", {"seconds": 1}, False),
]

# The tools whose answers say how much and how long of the run itself.
OWN = {"desk_status", "desk_files", "desk_log", "desk_screenshot", "desk_digest", "desk_measures"}
ASKED = {name: tool for name, tool, _, _ in ASKS}

# The lines known to be otherwise in the two, by the answer they are in, and why. All others must be the same.
KNOWN = {
    "(what it says of itself)": (r'"(name|title|version|instructions)":', "the preview says which app it is"),
    "hello": (r"the operator's contract", "the app's name"),
    "status": (r"^App: |^Running for: ", "the app's name, and what a Java program says of its memory"),
    "files": (r"kai_master_tool|neue-rs-|neue\.lock|neue\.open|nmtbackup|ai/$|run/$|cli-run/|updates/|notes\.json|desk\.id|tunnel\.txt", "each app's own files"),
    "the log": (r"^<when>", "each app's own words"),
    "settings": (r'"window"|"(x|y|width|height|maximised)": |^    },$|"seen": ', "where the window stood, kept as it is moved"),
    "a crew with nothing to run on": (r"^Not started: ", "Rust says which of the two it is"),
}
KNOWN |= dict.fromkeys(
    ("a newer version", "it put in place"), (r"^This run cannot install", "each says in its own words that it is no installed build")
)
KNOWN |= dict.fromkeys(("the keys' file", "a way out of the folder"), (r"^(Refused: )?(secrets/|No \.\.)", 'Kotlin says "Refused: " before why'))
KNOWN["a write to keep"] = (r"^This crew has no write", "Rust says that its record may not read")
KNOWN["a restart"] = (r"^Restarting: ", "Kotlin names the program that opens")
KNOWN["the settings again"] = KNOWN["settings"]
KNOWN["where that led"] = KNOWN["status"]
KNOWN["status with a model"] = KNOWN["status"]
KNOWN["what it did"] = (r'"tool":"desk_(tree|update|read)"|"why":"(Not started|This crew has no write 1)\b', "how often a window was asked for, and the crew's words above")
# What Kotlin's window offers and Rust's did not as the walk went by: the card read is the one under a pointer nobody moves.
READ = {"Normal", "One more copy", "Spell", "Trap", "Cards like this"}


def walked(app):
    """The whole walk in one app: each answer by its name."""
    app.process = app.start()
    app.pid = app.process.pid
    # Told by its log: a look into the library as it is made would hold it shut to the app.
    app.opened("drew its window", lambda: "first frame drawn" in app.log() and app.library.is_file())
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
    if left := {t["name"] for t in tools} - set(ASKED.values()) - {"desk_restart"}:
        fail(f"{app.name}: nothing is asked of {', '.join(sorted(left))}")
    for name, tool, given, refused in ASKS:
        if THIS.installed and given == {"confirm": True}:
            # It would: `updated`, at the end.
            continue
        began = time.monotonic()
        result = app.rpc("tools/call", {"name": tool, "arguments": given})
        # A window opens, and a note is drawn, a moment after it was asked for.
        waits = {"the phone's tree": "frame", "the window with it": "Claude: A made-up word"}.get(name, "")
        while waits not in said(result) and time.monotonic() - began < 5:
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
    calls = [json.loads(line) for line in app.reads("operator/log.jsonl").splitlines()]
    if len(calls) < len(ASKS) - THIS.installed or [c for c in calls if c["tool"] == "desk_note"][0]["input"] != "text: A made-up word":
        fail(f"{app.name}: its calls are not written down: {calls[-3:]}")
    # But the folder's lock, which nobody else may read on Windows.
    for path in [p for p in app.data.rglob("*") if p.is_file() and "secrets" not in p.parts and p.suffix != ".lock"]:
        held = THIS.read(path)
        for key in (app.token, TUNNEL, KEY):
            if key.encode() in held:
                fail(f"{app.name}: a key is in {path.relative_to(app.data)}")

    # A page of the web's is refused by its origin, and a wrong token shut out, while the right one goes on.
    if (code := app.knocks({"jsonrpc": "2.0", "id": 1, "method": "ping"}, origin="https://example.com")[0]) != 403:
        fail(f"{app.name}: a web page got {code}")
    codes = [app.knocks({"jsonrpc": "2.0", "id": 1, "method": "ping"}, token="wrong")[0] for _ in range(7)]
    answers["(a wrong token, seven times)"] = str(codes)
    if 200 in codes:
        fail(f"{app.name}: a wrong token came in: {codes}")
    app.rpc("ping")

    knocked_through(app, answers)

    # A second start on the same folder leaves, and the first goes on.
    second = app.start()
    try:
        code = THIS.turned_away(second, app)
    except subprocess.TimeoutExpired:
        second.kill()
        fail(f"{app.name}: a second start stayed open")
    if code != 0 or not THIS.alive(app.pid):
        fail(f"{app.name}: a second start ended {code}")
    app.rpc("ping")

    # Closed, it is shut; opened, it is back by itself, with the setting and the first answer to a request it had before.
    app.closes()
    # As the app's own crash journal reads it (`CrashJournal.lastRun`): "closed" anywhere after the last "started ·". A line of
    # the tunnel ending with the app may come after it.
    if not app.shut() or not re.search(r"  closed\b", app.log().rpartition("  started ·")[2]):
        fail(f"{app.name}: it closed without a word: {app.log().splitlines()[-3:]}")
    app.extra = {"factCheck": False, "active": "c", "connections": [
        {"id": "c", "provider": "custom", "label": "Paper Lamp", "model": "lamp", "baseUrl": app.model.at}]}
    app.lays()
    app.comes_up()
    again = said(app.rpc("tools/call", {"name": "desk_note", "arguments": {"text": "A made-up word", "request_id": "walk-1"}}))
    if again != answers["the same note again"]:
        fail(f"{app.name}: the same request after a restart: {again}")
    talked(app, answers)
    restarted(app, answers)
    fell(app)
    if THIS.installed:
        kept_running(app, answers)
        updated(app, answers)
    # And it turns itself off, its answer first; the app stays open.
    result = app.rpc("tools/call", {"name": "desk_set_prefs", "arguments": {"patch": {"operator": {"on": False}}}})
    answers["itself, off"] = said(result)
    app.opened("shut its door", app.shut)
    if not THIS.alive(app.pid):
        fail(f"{app.name}: it closed with its door")
    app.closes()
    if any(key in answer for answer in answers.values() for key in (app.token, TUNNEL, KEY)):
        fail(f"{app.name}: a key is in an answer")
    print(f"{app.name}: walked, {len(answers)} answers")
    return answers


def asks(app, answers, name, tool, given, refused=False):
    result = app.rpc("tools/call", {"name": tool, "arguments": given})
    answers[name] = said(result)
    if bool(result.get("isError")) != refused:
        fail(f"{app.name}: {name} was {'answered' if refused else 'refused'}: {answers[name][:1500]}")
    return answers[name]


def knocked_through(app, answers):
    """The door through the tunnel: who comes in by it, and the tunnel begun again when it ends."""
    claude, other = "160.79.104.7", "203.0.113.9"
    codes = {
        "Claude's own servers": app.knocks(PING, through=claude)[0],
        "them, with a wrong token": app.knocks(PING, through=claude, token="wrong")[0],
        "anybody else, with the right one": app.knocks(PING, through=other)[0],
        "a page's look": app.knocks(None, through=claude, method="GET")[0],
    }
    answers["(through the tunnel)"] = "\n".join(f"{who}: {code}" for who, code in codes.items())
    if codes["Claude's own servers"] != 200 or [*codes.values()][1:3] != [401, 403]:
        fail(f"{app.name}: through the tunnel: {codes}")
    began = app.ran()
    # Its token is handed over where no other program reads it.
    if len(began) != 1 or [line.split()[1:] for line in app.tunnels.read_text().splitlines()] != [["tunnel", "--no-autoupdate", "run", str(len(TUNNEL))]]:
        fail(f"{app.name}: its tunnel was begun as {app.tunnels.read_text()}")
    if "the tunnel runs for" not in answers["status"]:
        fail(f"{app.name}: its status does not say that the tunnel runs")
    THIS.kills(began[0])
    app.opened("began its tunnel again", lambda: len(app.ran()) == 2)


def talked(app, answers):
    """A turn of Claude's with Ai, what waits until its answer is read, and a crew."""
    asks(app, answers, "a turn with Ai", "desk_ai_say", {"words": "Count the lanterns.", "new": True})
    app.opened("sent Ai's answer", lambda: '"ai_reply"' in app.reads("operator/channel.json"))
    ink = {"patch": {"theme": "PAPER"}}
    held = asks(app, answers, "a change before its answer is read", "desk_set_prefs", ink, True)
    if pretends.SAID not in held:
        fail(f"{app.name}: the refusal does not hand the answer over: {held}")
    asks(app, answers, "the same after", "desk_set_prefs", ink)
    asks(app, answers, "the answer", "desk_inbox", {})
    asks(app, answers, "a crew", "desk_crew", {"op": "start", "brief": "Count them again.", "preset": "look-only"})
    app.opened("said that its crew ended", lambda: '"crew_ended"' in app.reads("operator/inbox.jsonl")
               and app.reads("operator/channel.json").count('"ai_reply"') == 2)
    asks(app, answers, "what came of it", "desk_runs", {})
    # The crew's end and its root's answer are told by two threads, either first.
    told = asks(app, answers, "and is told", "desk_inbox", {})
    if "were let go" in told:
        fail(f"{app.name}: messages are said to be let go, and none was: {told}")
    answers["and is told"] = "\n".join(sorted(re.sub(r"^#\d+ ", "", line) for line in told.splitlines()))
    asks(app, answers, "status with a model", "desk_status", {})
    heard = [turn["content"] for ask in app.model.asked for turn in ask["messages"] if turn["role"] == "user"]
    if not any("Claude (working for the person from outside the app)" in json.dumps(words) for words in heard):
        fail(f"{app.name}: Ai was not told who spoke")


def one_at_a_time(app, when, tool, given):
    """While the app goes, for a restart or an update, another is refused: two would wait for one process, and one of them would open
    the app in the middle of the other's work. The app has a second and a half left; where that was too short, it says so."""
    try:
        result = app.rpc("tools/call", {"name": tool, "arguments": given})
    except (OSError, http.client.HTTPException) as gone:
        print(f"{app.name}: NOT TRIED: {tool} {when}: the app had gone ({gone!r})")
        return
    if not result.get("isError") or "already under way" not in said(result):
        fail(f"{app.name}: {tool} {when} was not refused as it should be: {said(result)[:500]}")
    print(f"{app.name}: {tool} {when}: refused")


def restarted(app, answers):
    """The app started again at Claude's word: another process, and all of it back by itself."""
    before, began = app.reads("operator/alive.json"), app.ran()
    asks(app, answers, "a restart", "desk_restart", {})
    one_at_a_time(app, "while it restarts", "desk_restart", {})
    app.ends(began)
    comes_back(app, before)


def falls(app):
    """Ended by force; the tunnel it leaves running."""
    app.opened("began its tunnel", lambda: app.tunnel_lives(app.ran()[-1]))
    left = app.ran()[-1]
    THIS.kills(app.pid)
    until = time.monotonic() + 30
    while THIS.alive(app.pid):
        if time.monotonic() > until:
            fail(f"{app.name}: it could not be ended")
        time.sleep(0.1)
    return left


def fell(app):
    """Ended by force, it leaves its tunnel running; and its next start ends that one."""
    left = falls(app)
    if not app.tunnel_lives(left):
        fail(f"{app.name}: its tunnel ended with it, so nothing is proved of one that is left")
    app.comes_up()
    app.opened("ended the tunnel it left", lambda: not app.tunnel_lives(left))


def kept_running(app, answers):
    """Keep Neue running, at Claude's word: the system's own entry made, what it does for an app that fell, and it taken away."""
    asks(app, answers, "kept running", "desk_set_prefs", {"patch": {"operator": {"keepRunning": True}}})
    app.opened("made what keeps it running", lambda: THIS.entries() == THIS.ENTRIES)
    before, left = app.reads("operator/alive.json"), falls(app)
    THIS.looks()
    comes_back(app, before)
    app.opened("ended the tunnel it left", lambda: not app.tunnel_lives(left))
    print(f"{app.name}: ended by force, and opened again by {THIS.ENTRIES[0]}")

    before = app.reads("operator/alive.json")
    app.closes()
    THIS.looks()
    if THIS.closed_for_good:
        time.sleep(15)
        if THIS.own(app):
            fail(f"{app.name}: the person closed it, and it was opened again")
        app.comes_up()
    else:
        comes_back(app, before)
    asks(app, answers, "kept running no more", "desk_set_prefs", {"patch": {"operator": {"keepRunning": False}}})
    app.opened("took away what kept it running", lambda: not THIS.entries())


def updated(app, answers):
    """An update of Claude's whose installer is none: the script runs whole, the system refuses the file, and the version there was
    opens again."""
    program = Path(app.command[0])
    was, before, began = program.read_bytes(), app.reads("operator/alive.json"), app.ran()
    app.out.releases.append(pretends.release("neue-rs-v" + app.version, app.version))
    asks(app, answers, "an update", "desk_update", {"confirm": True})
    # The script's own first line: from here it waits for this process, and the app goes.
    app.opened("began the update's script", lambda: "waiting for" in app.reads("operator/update.log"))
    one_at_a_time(app, "while an update's script waits", "desk_restart", {})
    app.ends(began)
    comes_back(app, before)
    said = [line.strip() for line in app.reads("operator/update.log").splitlines() if line.strip()]
    print("\n".join(f"  update.log: {line}" for line in said))
    ends = (f"waiting for {app.version} to close, then {NEWER[app.name]} goes in", f"installing {NEWER[app.name]} over {app.version}", f"so {app.version} stays")
    if len(said) != len(ends) or not all(line.endswith(end) for line, end in zip(said, ends)):
        fail(f"{app.name}: its update's log says something else")
    if program.read_bytes() != was:
        fail(f"{app.name}: another program stands in its place")
    if app.reads("operator/quit"):
        fail(f"{app.name}: the update's hold was not let go")
    if "stays" not in asks(app, answers, "how it ended", "desk_status", {}):
        fail(f"{app.name}: its status does not say how the update ended: {answers['how it ended']}")


def plain(app, name, text):
    """An answer without what is only this run's: the hour, the port, the folder, how long and how much."""
    for own in (str(app.data), str(app.home)):
        text = text.replace(own, "<home>")
    text = text.replace(NEWER[app.name], "<newer>").replace(app.version, "<version>")
    text = re.sub(rf"\b{app.port}\b", "<port>", text)
    text = re.sub(r"\d{4}-\d\d-\d\d[ T]\d\d:\d\d(:\d\d)?(\.\d+)?Z?", "<when>", text)
    text = re.sub(r"\b1[78]\d{11}\b", "<when>", text)
    text = re.sub(r"\b[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}\b|\b[0-9a-f]{16,}\b", "<id>", text)
    text = re.sub(r',?"ms":\d+', "", text)
    text = re.sub(r"\b\d\d:\d\d(:\d\d)?\b", "<hour>", text)
    # How much and how long is this run's own only where the app speaks of itself; elsewhere it is a limit, and must be the same.
    if ASKED.get(name) not in OWN and name != "status with a model":
        return text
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
            one, two = plain(kotlin, name, k[name]), plain(rust, name, r[name])
            gone = {word for word in offers(one) - READ if f'"{word}' not in two and word not in offers(two)}
            found = [f"Kotlin offers {word}, Rust does not" for word in sorted(gone)]
            why = f"{len(offers(k[name]))} things to press in Kotlin's"
        else:
            known, why = KNOWN.get(name, (r"(?!)", ""))
            lines = [[line for line in plain(app, name, text).splitlines() if not re.search(known, line)] for app, text in ((kotlin, k[name]), (rust, r[name]))]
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
    folder = (of.keep or Path(tempfile.mkdtemp())).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    apps = []
    newer = {"neue-v" + NEWER["Kotlin"]: NEWER["Kotlin"], "neue-rs-v" + NEWER["Rust"]: NEWER["Rust"]}
    github = pretends.GitHub(folder / "github", newer, bool(of.kotlin))
    if of.kotlin:
        out = [f"-D{way}.proxy{part}" for way in ("http", "https") for part in ("Host=127.0.0.1", f"Port={github.port}")]
        out += [f"-Djavax.net.ssl.trustStore={github.java}", "-Djavax.net.ssl.trustStorePassword=made-up"]
        java = ["java", "-Dneue.version=9.9.9", "-Dfile.encoding=UTF-8", *out, "com.kaiharimoto.neue.MainKt"]
        # In the environment: a program cannot read back a command line as long as this, and the app starts itself by its own.
        os.environ["CLASSPATH"] = of.kotlin.read_text()
        apps.append(App("Kotlin", "9.9.9", "kai_master_tool.db", folder / "kotlin", lambda app: (java, app.home / "share/neue-master-tool")))
    if of.rust:
        apps.append(App("Rust", "0.0.0", "neue-rs-store.db", folder / "rust", lambda app: THIS.stands(app, of.rust)))
    came = []
    try:
        for app in apps:
            app.out, app.model = github, pretends.Model()
            came.append(walked(app))
            (app.home / "answers.json").write_text(json.dumps(came[-1], indent=1, ensure_ascii=False), encoding="utf-8")
    finally:
        for app in apps:
            for pid in [*THIS.own(app), *app.ran()]:
                if THIS.alive(pid):
                    THIS.kills(pid)
            if of.keep and THIS.installed and app.data.is_dir():
                shutil.copytree(app.data, app.home / "data", ignore=shutil.ignore_patterns("secrets", "*.lock"), dirs_exist_ok=True)
        for app in apps:
            THIS.clears(app)
    other = beside(*apps, *came, of.show) if len(came) == 2 else []
    if of.show and len(came) == 1:
        for name, text in came[0].items():
            print(f"  {name}\n" + "\n".join("    " + line[:200] for line in text.splitlines()[:40]))
    if not of.keep:
        shutil.rmtree(folder, ignore_errors=True)
    if other:
        fail(f"{len(other)} answers differ and nobody said why: {', '.join(other)}")


if __name__ == "__main__":
    sys.stdout.reconfigure(line_buffering=True, encoding="utf-8")
    main()
