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
    *[(name, name, SAVED if name.startswith("teach") else []) for name in TALKS],
    *[(f"{name}-tall", name, TALL) for name in ("words", "tables", "charts", "charts-more", "cards", "boards")],
    *[(f"{name}-dark", name, DARK) for name in ("words", "charts", "boards", "queue")],
    *[(f"{name}-material", name, MATERIAL) for name in ("cards", "charts", "asked")],
    *[(f"{name}-tablet", name, TABLET) for name in ("words", "cards", "asked", "queue")],
    *[(f"{name}-phone", name, PHONE) for name in ("words", "tables", "charts", "boards", "queue", "empty", "context", "quick", "offered", "charts-more")],
    *[(f"{name}-phone", name, [*PHONE, *SAVED]) for name in ("teach", "teach-course", "about")],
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
