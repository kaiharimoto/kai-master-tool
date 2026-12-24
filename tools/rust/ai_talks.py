#!/usr/bin/env python3
"""The made-up conversations Ai's panel is drawn from, into fixtures/ui/ai: `<name>.talk.json` each, read by the studio
(`--ai=talk`, StudioTalk.kt) and by the Rust tests, and `shots.json`, which page_shots.py shoots. The cards are the made-up
scene's, and nobody and nothing real is in them."""

import json
import pathlib

OUT = pathlib.Path(__file__).resolve().parents[2] / "fixtures" / "ui" / "ai"
AT = 1_797_975_000_000
CONNECTION = {
    "id": "made-up",
    "provider": "compatible",
    "label": "Paper Lamp",
    "model": "paper-lamp-2",
    "baseUrl": "https://llm.example.com/v1",
}


def text(words):
    return {"type": "text", "text": words}


def turn(role, *parts):
    return {"role": role, "parts": [text(p) if isinstance(p, str) else p for p in parts], "at": AT}


def user(*parts):
    return turn("USER", *parts)


def said(*parts):
    return turn("ASSISTANT", *parts)


def result(name, summary, wrong=False, queued=()):
    out = {"type": "tool_result", "id": f"t-{name}", "name": name, "content": "{}", "summary": summary, "isError": wrong}
    if queued:
        out["queued"] = list(queued)
    return out


def answer(name, line):
    """What a tool answered with a card for the person in it: the card's own line, as the app reads it."""
    return {"type": "tool_result", "id": f"t-{name}", "name": name, "content": line, "summary": name, "isError": False}


def talk(*turns, more=None, **around):
    session = {"id": "made-up-talk", "title": "Paper lanterns", "createdAt": AT, "updatedAt": AT, "connection": "made-up"}
    session["turns"] = list(turns)
    session.update(more or {})
    return {"connection": CONNECTION, "session": session, **around}


def fence(kind, body):
    return f"```{kind}\n{body}\n```"


def chart(**of):
    return fence("chart", json.dumps(of))


WORDS = """## What the deck wants

It opens with **one card** and holds *two back*. [[Made-up Lantern]] finds `any` monster; [[Made-up Heron]] and a card nobody has printed, [[Paper Comet of Nowhere]], do not.

- One [[Made-up Kettle]] is enough, since the second is dead beside the first and never comes back.
- Two of the rest

7. Then the seventh
8. And the eighth, which says a little more so that it runs on to a second line

> Kept from the last time: draw first.

---

```text
draw 1
  then discard 1
```

The last words stand after the code."""

TABLES = """Here is how they compare.

| Card | Why |
| --- | --- |
| [[Made-up Lantern]] | Finds the first play and still works from the hand going second. |
| [[Made-up Heron]] | Answers one effect without a card set first. |

| Matchup | First | Second | Share |
| --- | --- | --- | ---: |
| Paper | Hold the kettle | Heron, Compass | 22% |
| Glass | Lantern early | Orchard | 18% |

| Card | Copies | Role | Opens | Dead going second | Side out against |
| --- | ---: | --- | ---: | --- | --- |
| [[Made-up Orchard]] | 3 | Starter | 34% | No | Nothing |
| [[Made-up Ledger]] | 3 | Engine | 34% | Sometimes | Glass |

The last is too wide, so it reads a row at a time."""

CHARTS = "\n\n".join(
    [
        "At least one starter:",
        chart(
            type="bar",
            title="In the opening hand",
            labels=["9", "12", "15"],
            series=[{"name": "First", "values": [78, 88, 94]}, {"name": "Second", "values": [83, 91, 96]}],
            unit="%",
        ),
        chart(
            type="line",
            title="Wins by week",
            labels=["W1", "W2", "W3", "W4", "W5"],
            series=[
                {"name": "Paper", "values": [2, 5, 3, 8, 7]},
                {"name": "Glass", "values": [1, 1, 4, 4, 6]},
                {"name": "Tin", "values": [6, 4, 4, 2, 1]},
                {"name": "Wax", "values": [0, 3, -2, 1, 3]},
            ],
        ),
        chart(type="hbar", labels=["Lantern", "Heron and a longer name", "Kettle"], values=[34.5, 12, -6], unit="%"),
        chart(
            type="stacked",
            title="Where the copies are",
            labels=["Main", "Extra", "Side"],
            series=[
                {"name": "Monsters", "values": [20, 9, 5]},
                {"name": "Spells", "values": [12, 0, 6]},
                {"name": "Traps", "values": [8, 0, 4]},
                {"name": "Other", "values": [2, 6, 0]},
            ],
        ),
    ]
)

FIGURES = "\n\n".join(
    [
        "| Card | Now | Odds | Copies | Mixed |\n| --- | --- | --- | --- | --- |\n"
        "| Heron | \u22123 | 12.5% | 3 cards | 3 |\n| Kettle | +2 | 1,024 | 1 game | x |\n| Quill |  | 7 x | 2 games | 5 of 9 |",
        "| Middle | End | Start |\n| :---: | ---: | :--- |\n| one | two | 3 |\n| three | 4 | 5 |",
        "| Heading | Alone |\n| --- | --- |",
        "One series is numbered over its bars, and one with no name has no legend:",
        chart(type="bar", labels=["Opens", "Never", "Falls"], series=[{"values": [34.5, 0, -2]}], unit="%"),
        chart(type="bar", labels=[str(i) for i in range(1, 14)], series=[{"name": " ", "values": list(range(13))}]),
        chart(type="line", title=" ", labels=["A", "B", "C"], series=[{"values": [1, 3, 2]}]),
        chart(type="hbar", labels=["Paper", "Glass"], series=[{"name": "First", "values": [4, 0]}, {"values": [2, 3]}]),
    ]
)

CARDS = "\n\n".join(
    [
        fence("cards", "Starters:\n3 Made-up Lantern\n1 Made-up Heron\nHeld back:\n2 Made-up Compass\n1 Paper Comet of Nowhere"),
        fence("compare", "Out:\n2 Made-up Kettle\n1 Made-up Ledger\nIn:\n1 Made-up Orchard"),
        fence("line", "1. [[Made-up Lantern]]: Normal Summon it and find [[Made-up Heron]].\n2. Then draw a card.\n3. [[Made-up Pergola]]: play it."),
    ]
)

BOARDS = "\n\n".join(
    [
        fence(
            "board",
            "EMZ: Made-up Quarry\nMonsters: -, Made-up Lantern, Made-up Ivory\nSpells: Made-up Abacus (set), -, Made-up Quill\n"
            "Field: Made-up Pergola\nHand: 2 Made-up Heron\nGY: Made-up Kettle, Made-up Compass\nBanished: Made-up Ledger",
        ),
        fence(
            "deck",
            "Main:\n3 Made-up Lantern\n3 Made-up Heron\n3 Made-up Kettle\n2 Made-up Pergola\n1 Made-up Abacus\n"
            "Extra:\n1 Made-up Ivory\n2 Made-up Quarry\nSide:\n2 Made-up Chisel",
        ),
    ]
)

THOUGHT = (
    "The deck has nine ways to begin and two to stop.\nA third would help when they answer the first, which is one game in "
    "three at most. Worth working out how often two are drawn together."
)
STEPS = ["[x] Read the deck", "[x] Work out the odds", "[>] Weigh it against the field", "[ ] Suggest the cut"]

CLAIMS = [
    {"claim": "Lantern finds any monster", "verdict": "OK", "correction": "", "source": "card text"},
    {
        "claim": "It can be used from the hand at any time",
        "verdict": "WRONG",
        "correction": "only while you control no cards",
        "source": "card text",
    },
    {"claim": "Heron answers it", "verdict": "UNSURE", "correction": "", "source": ""},
]

OFFER = {
    "id": "made-up-offer",
    "what": "the starters of this deck",
    "write": [900000001, 900000002, 900000003],
    "repair": [900000004],
    "reused": [900000005, 900000006],
    "nothing": [900000007],
    "perCard": 24_000,
    "measured": True,
    "measuredFrom": 6,
    "usd": 0.42,
}
PROPOSAL = {
    "id": "made-up-proposal",
    "title": "A second Heron for a Kettle",
    "ops": [
        {"op": "remove", "card": "Made-up Kettle", "count": 2},
        {"op": "add", "card": "Made-up Heron", "count": 1},
        {"op": "add", "card": "Made-up Compass", "count": 1, "section": "side"},
    ],
    "why": "The second Kettle is dead beside the first.",
    "evidence": ["hand_odds", "goldfish"],
    "expect": [{"metric": "opens a starter", "before": 78.0, "after": 83.5, "low": 1.5, "high": 9.0}],
    "at": AT,
}

def chapter(n, state="NOTED", **more):
    return {
        "n": n,
        "title": f"Lanterns, part {n}",
        "url": f"https://guides.example.com/lanterns/{n}",
        "kind": "TEXT",
        "state": state,
        "words": 900,
        "scanned": True,
        "depth": 2,
        "videoChecked": True,
        "saved": state != "PENDING",
        "pictures": 2 if state != "PENDING" else 0,
        **more,
    }


def replay(n, state="NOTED", **more):
    who = [("Robin", "Sasha"), ("Robin", "Noor"), ("Sasha", "Robin")][n % 3]
    return {
        "n": n,
        "url": f"https://www.duelingbook.com/replay?id=100-{n:04}",
        "chapter": n,
        "state": state,
        "players": " vs ".join(who),
        "games": 2,
        "depth": 2,
        **more,
    }


def play(what, who, words=None):
    out = {"play": what, "username": who}
    if words:
        out["log"] = {"public_log": words}
    return out


def record(one, two):
    """A replay as DuelingBook sends one, of two games."""
    first = [
        play("Enter M1", one),
        play("Normal Summon", one, 'Normal Summoned "Made-up Lantern"'),
        play("Activate", one, 'Activated "Made-up Kettle"'),
        {"play": "Duel message", "username": two, "message": "Nothing on that."},
        play("End turn", one),
        play("Enter DP", two),
        play("Draw card", two, "Drew a card"),
        play("Enter M1", two),
        play("Special Summon", two, 'Special Summoned "Made-up Heron"'),
        play("End turn", two),
        play("Enter DP", one),
        play("Activate", one, 'Activated "Made-up Kettle"'),
        play("Admit defeat", two, f"{two} admitted defeat"),
    ]
    second = [play("Begin next duel", two), {**play("Duel message", two), "message": "One more."}, play("Enter M1", two),
              play("Set", two, "Set a card"), play("End turn", two)]
    return json.dumps({"player1": {"username": one}, "player2": {"username": two}, "plays": first + second})


def course(of="lanterns", **more):
    """A course's files: its document, its replays as they were sent, its notes, and its exam's sittings."""
    document = {
        "id": of,
        "start": "https://guides.example.com/lanterns",
        "title": "Lanterns from the beginning",
        "author": "Robin",
        "deckId": "<deck>",
        "deckName": "deck",
        "listed": True,
        "createdAt": AT,
        "updatedAt": AT,
        "chapters": [chapter(1), chapter(2, hasVideo=True), chapter(3, "READ"), chapter(4, "PENDING")],
        "replays": [replay(1), replay(2, "READ", exam=True), replay(3, "PENDING")],
        "examDrawn": True,
        "state": "PAUSED",
        **more,
    }
    files = {f"ai/courses/{of}/course.json": json.dumps(document)}
    for n, (one, two) in ((1, ("Robin", "Noor")), (2, ("Sasha", "Robin"))):
        files[f"ai/courses/{of}/replays/{n}.json"] = record(one, two)
    files[f"ai/courses/{of}/replay-notes/1.md"] = "- Robin holds the kettle until the heron is out."
    return files


def sat(control, right):
    answers = [
        {"id": f"2.1.{n + 1}", "replay": 2, "game": 1, "turn": n + 1, "target": ["Made-up Lantern"],
         "answer": ["Made-up Lantern" if n < right else "Made-up Heron"], "first": n < right,
         "recall": 1.0 if n < right else 0.0, "precision": 1.0 if n < right else 0.0}
        for n in range(12)
    ]
    return {"at": AT, "deckId": "<deck>", "course": "lanterns", "model": "paper-lamp-2", "effort": "high",
            "playbook": 0 if control else 24, "answers": answers, "version": 2, "control": control}


STUDY = {
    "calls": [
        {"name": "course_read", "input": {"chapter": 3}, "summary": "Read chapter 3: Lanterns, part 3",
         "content": '<outside source="guides.example.com">\n## \u00a71 Going first\nOpen on [[Made-up Lantern]] alone, and keep the kettle for their turn.\n\n## \u00a72 Going second\nThe heron first, whatever is set.\n</outside>'},
        {"name": "course_notes", "input": {"chapter": 3, "notes": "- Open on one lantern (ch. 3 \u00a71).\n- Keep the kettle for their turn."}, "content": "Kept."},
        {"name": "playbook_write", "content": "Kept.", "input": {"op": "add", "entries": [{
            "kind": "line", "title": "One lantern", "needs": ["Made-up Lantern"], "end_board": "Made-up Heron, one card set",
            "steps": [{"card": "Made-up Lantern", "action": "Normal Summon", "result": "add Made-up Kettle"}, {"card": "Made-up Kettle", "action": "Set"}]}]}},
        {"name": "playbook_write", "input": {"op": "add"}, "content": "Not kept: a line needs its steps.", "isError": True},
        {"name": "memory", "input": {"scope": "guide", "action": "add", "text": "Goals: Resolve the kettle on their turn."}, "content": "Kept."},
    ],
    "thinking": "The kettle is kept back in both games, so it is a choice and not a habit. The third part says why; the replays show when.",
}

def decided(n, outcome, title, **more):
    return {"n": n, "at": AT + n * 60_000, "campaign": "made-up", "draft": f"d{n}", "title": title, "outcome": outcome, **more}


DECIDED = [
    decided(1, "KEPT", "One lantern opens the whole board", sure=4, sameModel=True, reasons=["The line runs to its end.", "It is new."]),
    decided(2, "UNDONE", "Always open on the bell", sure=2, outside=["a page"], reasons=["It says what an entry says already."]),
    decided(3, "HELD", "The kettle after the lantern, when the first is answered and there is still a card left in the hand to go on with",
            by={"person": "desk"}, why="Not sure of this one."),
    decided(4, "REFUSED", "A line with a card the deck does not hold", reasons=["The deck holds no Tin Whistle."], by={"gate": "G2"}),
]

def book(*titles):
    chapter = lambda at, title: {"id": f"c{at}", "title": title, "sections": [
        {"id": f"s{at}", "title": "First", "blocks": [{"type": "text", "id": f"b{at}", "text": "Open on one lantern."}]}]}
    return json.dumps({"title": "deck", "chapters": [chapter(at, title) for at, title in enumerate(titles)]})


def lab(**picks):
    """A trial of two ways, two pairs, as its folder holds it."""
    plan = {"id": "paper", "deckId": "made-up", "connection": "made-up", "arms": ["baseline", "short"], "repeats": 2, "seed": 7,
            "why": "Whether a shorter brief writes a better book."}
    runs = {}
    for seq, (pair, arm) in enumerate([(0, "baseline"), (0, "short"), (1, "short"), (1, "baseline")]):
        name = f"lab/trials/paper/runs/{seq:02}-{arm}"
        runs[f"{name}/run.json"] = json.dumps(
            {"trial": "paper", "arm": arm, "pair": pair, "seq": seq, "end": "done", "ended": AT, "usage": {"input": 1000, "output": 200}})
        runs[f"{name}/book.json"] = book("The old start", f"Going second, {arm}", "What to side")
    return {
        "lab/trials/paper/trial.json": json.dumps(plan),
        "lab/trials/paper/snapshot.json": json.dumps(
            {"deckId": "made-up", "deckName": "deck", "main": [], "book": book("The old start")}),
        "lab/trials/paper/picks.json": json.dumps(list(picks.values())),
        **runs,
    }


def seminars():
    """Two seminars: one written out, with a duel and its sound kept here, and one the app closed during."""
    done = {
        "version": 1, "id": "s-1", "title": "Lanterns, card by card", "deck": "<deck>", "deckName": "deck", "startedAt": AT,
        "durationMs": 3_725_000,
        "events": [
            {"at": 1_000 + 40_000 * n, "kind": kind, "words": words}
            for n, (kind, words) in enumerate([
                ("deck-opened", "Opened the deck deck"), ("card-opened", "Opened Made-up Lantern"),
                ("deck-edit", "Made-up Lantern: 2 to 3 in the Main Deck"), ("mark", "Marked: this matters"),
                ("page", "Went to Duel"), ("opening-hand", "Your opening hand: Made-up Lantern, Made-up Kettle"),
                *[("duel-move", f"You: move {n} of a long turn, said in the duel log's own words") for n in range(1, 31)],
            ])
        ],
        "speech": [
            {"from": 3_000, "to": 9_000, "text": "Three lanterns, because one in the opening hand is the whole plan."},
            {"from": 47_000, "to": 61_000, "text": "The kettle goes in second, and only when the first was answered: it is the card "
             "that keeps the turn going after somebody has stopped it, so it is never the one to open on."},
        ],
        "transcription": {"state": "done", "upToMs": 3_725_000, "model": "base.en", "language": "en", "at": AT},
    }
    cut = {
        "version": 1, "id": "s-2", "deck": "<deck>", "deckName": "deck", "startedAt": AT - 86_400_000, "durationMs": 754_000,
        "events": [{"at": 1_000, "kind": "page", "words": "Went to Builder"},
                   {"at": 754_000, "kind": "pause", "words": "The app closed here"}],
        "transcription": {"state": "partial", "upToMs": 300_000, "model": "base.en"},
    }
    return {
        "ai/seminars/<deck>/s-1.json": json.dumps(done),
        "ai/seminars/<deck>/s-2.json": json.dumps(cut),
        "seminar-audio/<deck>/s-1.wav": "made up",
        "seminar-audio/<deck>/s-1.duels/d-1.json": "{}",
    }


PROFILE = {"name": "Study this deck", "minutes": 45}


def desk(**more):
    """What a desk with something of everything tells a phone."""
    schedule = {"id": "m-1", "brief": "Read the newest lantern lists", "profile": {"name": "Look only"}, "everyMinutes": 1440, "desk": "made-up"}
    feed = {
        "questions": [
            {"conversation": "c-1", "id": "q-1", "who": "scout", "title": "May it read a page outside?", "detail": "A list from a shop's locals."},
            {"conversation": "c-1", "id": "q-2", "who": "worker", "title": "A long question", "detail": "", "tooLong": True},
        ],
        "reviews": [
            {"conversation": "c-1", "n": "1", "who": "a worker", "on": "The playbook", "summary": "a line added", "outside": True,
             "words": "Lantern, then kettle, and end on the heron."},
        ],
        "crews": [
            {"conversation": "c-1", "title": "Lantern lists", "limit": "12 of 45 minutes", "tasks": [
                {"id": "t-1", "role": "scout", "state": "running", "progress": "reading the second list"},
                {"id": "t-2", "role": "worker", "state": "done", "report": "Three lists share two lanterns, a kettle and a heron."}]},
            {"conversation": "c-0", "title": "Yesterday's", "over": True, "tasks": [{"id": "t-9", "role": "scout", "state": "stopped"}]},
        ],
        "profiles": [PROFILE, {"name": "Overnight", "minutes": 480}],
        "schedules": [
            {"id": "m-1", "brief": "Read the newest lantern lists", "rhythm": "every day", "paused": False, "runsHere": False, "schedule": schedule},
            {"id": "m-2", "brief": "An older desk's", "rhythm": "every week", "paused": True, "runsHere": True},
        ],
        "deck": "made-up", "deckName": "Paper lanterns",
    }
    return {"feed": {**feed, **more}}


def on_the_swarm():
    row = lambda n, outcome, title, **of: {"campaign": "c1", "n": n, "title": title, "outcome": outcome, "by": "the advisor", **of}
    return {
        "campaigns": [
            {"id": "c1", "name": "Paper lanterns", "deck": "made-up", "state": "running", "running": 2, "queued": 3, "waiting": 4, "held": 1,
             "spot": [2], "spend": "Today: $3.5 of your $150 line", "counts": {"kept": 7, "undone": 2},
             "targets": [{"id": "goal", "words": "How the deck opens"}, {"id": "side", "words": "What to side against tin"}]},
            {"id": "c2", "name": "Tin kettles", "deck": "other", "state": "paused"},
        ],
        "journal": [
            row(1, "kept", "One lantern opens the whole board", sure=4, reasons=["The line runs to its end."]),
            row(2, "undone", "Always open on the bell", sure=2, outside=True),
            row(3, "held", "The kettle after the lantern", sameModel=True, reasons=["Two entries say the opposite.", "It names no board."]),
        ],
        "drafts": [{"campaign": "c1", "draft": "d9", "title": "Against tin, going second", "outcome": "waiting"}],
        "classes": [{"cls": "line", "words": "Lines are waiting for you: three were turned in a row.", "paused": True, "campaign": "c1"}],
        "orders": ["Paper first"],
    }


TALKS = {
    "words": talk(user("What does the deck want?"), said(WORDS)),
    "tables": talk(user("Compare them, and the matchups."), said(TABLES)),
    "charts": talk(user("Show me."), said(CHARTS)),
    "charts-more": talk(user("In figures."), said(FIGURES)),
    "cards": talk(user("What changes?"), said(CARDS)),
    "boards": talk(user("What does it end on?"), said(BOARDS)),
    "steps": talk(
        user("Tune this for the regional, and group it."),
        said("Let me look at the list first."),
        turn("USER", result("get_deck", "Read the open deck"), result("search_cards", "Found 12 cards")),
        said({"type": "reasoning", "text": THOUGHT}, "One change: a second [[Made-up Heron]]."),
        turn("USER", result("edit_deck", "+1 Made-up Heron"), result("set_groups", "no such group", wrong=True)),
        said("Done \u2014 one step of undo if you want it back."),
        todos=STEPS,
    ),
    "checked": talk(
        user("What do I bring in?"),
        said("Bring in two [[Made-up Lantern]]: it finds any monster, and you can use it at any time."),
        said("**Correction:** only while you control no cards."),
        more={"checks": [{"turn": 1, "claims": CLAIMS}]},
    ),
    "asked": talk(
        user("Let us begin."),
        said("Let me see whether I have you right."),
        question={
            "question": "Which of [[Made-up Lantern]] and Heron is your real starter?",
            "options": ["Lantern", "Heron", "Both, by the hand"],
            "cards": [900000001, 900000002],
            "heard": ["You take the lanterns to the regional.", "You want short answers."],
        },
    ),
    "confirm": talk(
        user("Clear out the old decks."),
        confirm={"title": "Delete 3 decks?", "detail": "Paper, Glass and Tin. They can be brought back from a backup.", "action": "Delete"},
    ),
    "problem": talk(
        user("And now?"),
        problem={"message": "The key was refused. Make another where the model is from.", "connection": True},
    ),
    "queue": talk(
        user("Side this deck for the field."),
        said("Reading the deck and the field first."),
        turn("USER", result("get_deck", "Read the open deck", queued=["Keep three Heron whatever you do."])),
        working="Reading the field's lists",
        streaming="So far **two** cards stand out: [[Made-up Heron]] and",
        reasoning="Two copies are enough.",
        activity=[{"name": "field", "summary": "Read 12 lists"}],
        queued=["And write the plan for going second as well", "Then check the Side Deck stays at fifteen"],
        served="paper-lamp-2-mini",
        draft="Also",
    ),
    "context": talk(
        *[t for i in range(1, 9) for t in (user(f"Question {i} about the siding."), said(f"Answer {i}: bring in [[Made-up Heron]]."))],
        more={
            "summary": "They play lanterns and side against paper.",
            "summarized": 10,
            "context": 128_400,
            "usage": {"input": 180_000, "output": 9_400, "cacheRead": 610_000, "cacheWrite": 90_000},
        },
        open="context",
    ),
    "offered": talk(
        user("Write what the starters do."),
        said("These are what the deck opens on."),
        turn("USER", answer("fx_request", "Offered.\nRequest card: " + json.dumps(OFFER))),
    ),
    "proposed": talk(
        user("What would you change?"),
        said("One thing."),
        turn("USER", answer("deck_propose", "Proposed.\nProposal card: " + json.dumps(PROPOSAL))),
    ),
    "empty": {"connection": CONNECTION},
    "quick": {"connection": CONNECTION, "open": "quick"},
    "teach": {"connection": CONNECTION, "open": "teach:tune"},
    "teach-study": {"connection": CONNECTION, "open": "teach:study"},
    "teach-course": {"connection": CONNECTION, "open": "teach:course"},
    "teach-refactor": {
        "connection": CONNECTION,
        "open": "teach:refactor",
        "files": {"ai/guides/<deck>.md": "# How the deck plays\n\n- Goals: Open on one lantern.\n"},
    },
    "teach-seminar": {
        "connection": CONNECTION,
        "open": "teach:seminar",
        "files": {
            f"ai/seminars/<deck>/{name}.json": json.dumps(
                {"version": 1, "id": name, "deck": "<deck>", "deckName": "deck", "startedAt": at, "durationMs": long}
            )
            for name, at, long in (("s-1", AT, 3_725_000), ("s-2", AT - 86_400_000, 754_000))
        },
    },
    "course": {
        "connection": CONNECTION,
        "files": {**course(), "ai/exams/<deck>.json": json.dumps([sat(False, 9), sat(True, 4)])},
    },
    "course-more": {
        "connection": CONNECTION,
        "files": course(state="DONE", chapters=[chapter(1), chapter(2, depth=1)], distilled=True, consolidated=True),
    },
    "course-login": {
        "connection": CONNECTION,
        "files": course(note="Waiting for you to log in to the course, then Begin.", listed=False, chapters=[], replays=[]),
    },
    "course-watch": {"connection": CONNECTION, "files": course(), "study": STUDY, "open": "watch"},
    "replays": {
        "connection": CONNECTION,
        "files": {
            **course(),
            "ai/replays/library.json": json.dumps([{
                "id": "200-0001", "url": "https://www.duelingbook.com/replay?id=200-0001", "players": "Noor vs Sasha",
                "games": 1, "addedAt": AT, "note": "locals"}]),
        },
        "open": "replays",
    },
    "crew": {"connection": CONNECTION, "open": "crew"},
    "crew-proposed": {
        "connection": CONNECTION,
        "open": "crew",
        "proposal": {"brief": "Read the three newest lantern lists and say what they share.", "preset": "study", "minutes": 45},
        "files": {"ai/run/routes-seen.json": json.dumps({"study": {"scout": "paper-lamp-1", "worker": "paper-lamp-2"}})},
        "ai": {
            "connections": [CONNECTION, {**CONNECTION, "id": "second", "label": "Tin Lamp", "model": "tin-lamp-1"}],
            "routes": {"preset": "custom", "roles": {"scout": {"model": "tin-lamp-mini", "effort": "low"}}},
            "routeConnections": {"scout": "second"},
        },
    },
    "campaign": {"connection": CONNECTION, "open": "campaign", "ai": {"heavySwarm": True}},
    "campaign-two": {
        "connection": CONNECTION,
        "open": "campaign",
        "ai": {
            "heavySwarm": True,
            "connections": [CONNECTION, {**CONNECTION, "id": "second", "label": "Tin Lamp", "provider": "openai", "model": "tin-lamp-1"}],
        },
    },
    "journal": {
        "connection": CONNECTION,
        "open": "journal",
        "ai": {"heavySwarm": True},
        "files": {"ai/swarm/made-up/journal.jsonl": "".join(json.dumps(one) + "\n" for one in DECIDED)},
    },
    "journal-empty": {"connection": CONNECTION, "open": "journal", "ai": {"heavySwarm": True}},
    "lab": {"connection": CONNECTION, "open": "lab:paper", "files": lab()},
    "lab-picked": {
        "connection": CONNECTION,
        "open": "lab:paper",
        "files": {
            **lab(one={"pair": 0, "left": "00-baseline", "right": "01-short", "chosen": "01-short", "at": AT}),
            "lab/kept.jsonl": json.dumps(
                {"trial": "paper", "run": "01-short", "title": "What to side", "chapterId": "c2", "after": "{}", "at": AT}) + "\n",
        },
    },
    "seminar": {"connection": CONNECTION, "open": "seminar"},
    "seminars": {"connection": CONNECTION, "open": "seminars", "files": seminars()},
    "seminars-none": {"connection": CONNECTION, "open": "seminars"},
    "seminar-read": {"connection": CONNECTION, "open": "seminars:s-1", "files": seminars()},
    "desk": {"connection": CONNECTION, "open": "desk", "desk": desk()},
    "desk-swarm": {
        "connection": CONNECTION,
        "open": "desk",
        "desk": {**desk(questions=[], reviews=[], crews=[], profiles=[], schedules=[], swarm=on_the_swarm()), "note": "Done."},
    },
    "desk-waits": {"connection": CONNECTION, "open": "desk", "desk": {}},
    "about": {"connection": CONNECTION, "open": "about"},
    "history": talk(user("What does the deck want?"), said("One card."), open="history"),
}

TABLET = ["--width=2560", "--height=1600", "--density=2", "--touch=true"]
PHONE = ["--form=phone", "--width=1080", "--height=2400", "--density=2.625", "--touch=true"]
LYING = ["--form=phone", "--width=2400", "--height=1080", "--density=2.625", "--touch=true"]
DARK = ["--theme=ink"]
MATERIAL = ["--look=material", "--material-motion=false"]
# The deck kept in the library, as a lesson of it needs.
SAVED = ["--save=true"]
TALL = ["--height=2200"]

SHOTS = [
    *[(name, name, SAVED if name.startswith(("teach", "course", "replays", "crew", "campaign", "journal", "seminar")) else []) for name in TALKS],
    *[(f"{name}-tall", name, TALL) for name in ("words", "tables", "charts", "charts-more", "cards", "boards")],
    *[(f"{name}-dark", name, DARK) for name in ("words", "charts", "boards", "queue")],
    *[(f"{name}-material", name, MATERIAL) for name in ("cards", "charts", "asked")],
    *[(f"{name}-tablet", name, TABLET) for name in ("words", "cards", "asked", "queue")],
    *[(f"{name}-phone", name, PHONE) for name in ("words", "tables", "charts", "boards", "queue", "empty", "context", "quick", "offered", "charts-more")],
    *[(f"{name}-phone", name, [*PHONE, *SAVED]) for name in ("teach", "teach-course", "about")],
    *[(f"{name}-phone", name, [*PHONE, *SAVED]) for name in ("course", "course-watch", "replays", "crew", "crew-proposed", "campaign-two", "journal")],
    *[(f"{name}-phone", name, PHONE) for name in ("desk", "desk-swarm")],
    ("desk-tall", "desk", TALL),
    ("crew-tall", "crew", [*SAVED, *TALL]),
    ("crew-proposed-tall", "crew-proposed", [*SAVED, *TALL]),
    ("course-watch-dark", "course-watch", [*SAVED, *DARK]),
    ("teach-seminar-dark", "teach-seminar", [*SAVED, *DARK]),
    ("teach-material", "teach", [*SAVED, *MATERIAL]),
    *[(f"{name}-lying", name, LYING) for name in ("tables", "queue")],
]


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, of in TALKS.items():
        (OUT / f"{name}.talk.json").write_text(json.dumps(of, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    shots = [
        {"name": name, "args": ["--ai-off=false", "--ai=talk", f"--ai-step=<repo>/fixtures/ui/ai/{of}.talk.json", *more]}
        for name, of, more in SHOTS
    ]
    lines = ",\n".join("  " + json.dumps(shot, ensure_ascii=False) for shot in shots)
    (OUT / "shots.json").write_text(f"[\n{lines}\n]\n", encoding="utf-8")


if __name__ == "__main__":
    main()
