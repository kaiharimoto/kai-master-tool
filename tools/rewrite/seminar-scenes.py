#!/usr/bin/env python3
"""The made-up seminars of `fixtures/seminars/asked.json` (R6.7e): what the person does while one records, the files an app left
behind as it closed, and the words a seminar is said in. `SeminarFixtureTest` (Kotlin) and `neue-pages/tests/seminars.rs` play
them alike.

    python3 tools/rewrite/seminar-scenes.py fixtures/seminars/asked.json
"""

import json
import sys

CARD = 900000000


def seminar(id, deck, ms, **more):
    return {"id": id, "deck": deck, "deckName": "Lanterns", "startedAt": 1_700_000_000_000, "durationMs": ms, **more}


def done(at, words, kind="mark"):
    return {"at": at, "kind": kind, "words": words}


def text(path, of):
    return {"path": path, "text": of if isinstance(of, str) else json.dumps(of)}


def sound(path, rate, channels, frames, told=0):
    """Made-up sound: `told` the bytes its header says it holds, nothing for a recording a crash cut short."""
    return {"path": path, "rate": rate, "channels": channels, "frames": frames, "told": told}


SPOKEN = {"speech": [{"from": 0, "to": 900, "text": "First, the warden."}], "transcription": {"state": "partial", "upToMs": 900}}

LEFT = [
    {
        "name": "the app closed on one that was never paused",
        "files": [
            text("seminar-audio/a/s1.timeline.json", seminar("s1", "a", 90_000, events=[done(80_000, "This matters")])),
            sound("seminar-audio/a/s1.raw.wav", 48_000, 1, 48_123),
        ],
    },
    {
        "name": "the synced file older, newer, and further written out",
        "files": [
            text("seminar-audio/a/s1.timeline.json", seminar("s1", "a", 90_000, events=[done(80_000, "This matters")])),
            text("ai/seminars/a/s1.json", seminar("s1", "a", 30_000, **SPOKEN)),
            text("seminar-audio/a/s2.timeline.json", seminar("s2", "a", 5_000)),
            text("ai/seminars/a/s2.json", seminar("s2", "a", 9_000, events=[done(8_000, "The app closed here", "pause")])),
            sound("seminar-audio/a/s1.raw.wav", 44_100, 2, 50_000),
            sound("seminar-audio/a/s2.wav", 16_000, 1, 4_000, 8_000),
        ],
    },
    {
        "name": "a copy caught as it was put in place, beside an older one and alone",
        "files": [
            text("seminar-audio/a/s1.timeline.json", seminar("s1", "a", 20_000)),
            text("seminar-audio/a/.s1.timeline.json.tmp", seminar("s1", "a", 40_000, events=[done(30_000, "Later")])),
            text("seminar-audio/b/.s2.timeline.json.tmp", seminar("s2", "b", 7_000)),
            text("seminar-audio/b/s3.timeline.json", "{\"id\":"),
        ],
    },
    {
        "name": "a recording that is not a sound is left as it is",
        "files": [
            text("seminar-audio/a/s1.timeline.json", seminar("s1", "a", 1_000)),
            text("seminar-audio/a/s1.raw.wav", "nothing of a sound"),
        ],
    },
    {
        "name": "sound and duels with no seminar are swept, and no other",
        "files": [
            text("ai/seminars/a/kept.json", seminar("kept", "a", 1_000)),
            sound("seminar-audio/a/kept.wav", 16_000, 1, 100, 200),
            text("seminar-audio/a/kept.duels/d1.json", "{}"),
            sound("seminar-audio/a/gone.wav", 16_000, 1, 100, 200),
            sound("seminar-audio/a/gone.raw.wav", 48_000, 1, 100),
            text("seminar-audio/a/gone.duels/d1.json", "{}"),
            text("seminar-audio/a/gone.duels/d2.json", "{}"),
            text("seminar-audio/b/moved.duels/d1.json", "{}"),
            text("ai/seminars/a/moved.json", seminar("moved", "a", 1_000)),
        ],
    },
    {
        "name": "one of each deleted",
        "files": [
            text("ai/seminars/a/s1.json", seminar("s1", "a", 1_000)),
            sound("seminar-audio/a/s1.wav", 16_000, 1, 100, 200),
            sound("seminar-audio/a/s1.raw.wav", 48_000, 1, 100),
            text("seminar-audio/a/s1.duels/d1.json", "{}"),
            text("ai/seminars/a/s2.json", seminar("s2", "a", 1_000)),
            sound("seminar-audio/a/s2.wav", 16_000, 1, 100, 200),
            text("seminar-audio/a/s2.duels/d1.json", "{}"),
        ],
        "delete": [{"deck": "a", "id": "s1", "sound": True}, {"deck": "a", "id": "s2", "sound": False}],
    },
]


def groups(named, cards):
    return {
        "groups": [{"id": id, "name": name, "order": n} for n, (id, name) in enumerate(named)],
        "cards": [[CARD + card, group] for card, group in cards],
    }


ONE = groups([("g1", "Starters"), ("g2", "Traps")], [(1, "g1"), (2, "g2")])
GROUPS = [
    (ONE, ONE),
    (ONE, groups([("g1", "Starters"), ("g2", "Traps"), ("g3", "Extenders")], [(1, "g1"), (2, "g2")])),
    (ONE, groups([("g1", "Starters")], [(1, "g1")])),
    (ONE, groups([("g1", "Openers"), ("g2", "Traps")], [(1, "g2"), (2, "g1")])),
    (groups([], []), ONE),
    (ONE, groups([("g2", "Traps"), ("g1", "Starters")], [(2, "g2"), (1, "g1")])),
    (ONE, groups([("g4", "Élan"), ("g1", "starters")], [(3, "g4"), (1, "g1")])),
]

STATES = [
    seminar("s1", "a", 1_000),
    seminar("s1", "a", 1_000, events=[done(1, "One"), done(2, "Two")], **SPOKEN),
    seminar("s1", "a", 1_000, speech=SPOKEN["speech"], transcription={"state": "done", "upToMs": 1_000}),
    seminar("s1", "a", 1_000, events=[done(1_000, "The app closed here", "pause")]),
]


def seat(name, deck, cards):
    return {"name": name, "main": [CARD + n for n in cards], "deckName": deck}


def deal(id, seed):
    mine, theirs = [1, 2, 6, 7, 1, 2, 6, 7, 1, 2], [2, 1, 7, 6, 2, 1, 7, 6, 2, 1]
    seats = [seat("Ada", "Lanterns", mine), seat("Bo", "", theirs)]
    return {"deal": {"id": id, "seed": seed, "seats": seats}}


def act(by, **action):
    return {"act": action, "by": by}


# What the person does, a step at a time; the pages, the cards and the deck are the app's own words for them.
TAUGHT = [
    {"page": "Decks"},
    {"page": "Builder"},
    {"page": "Builder"},
    {"add": 1, "to": "MAIN"},
    {"add": 1, "to": "MAIN"},
    {"add": 6, "to": "SIDE"},
    {"remove": 1, "from": "MAIN"},
    {"read": 2},
    {"read": 2},
    {"read": None},
    {"read": 2},
    {"read": None},
    {"pick": 1},
    {"pick": 7},
    {"pick": None},
    {"group": "g1", "name": "Starters"},
    {"assign": 1, "group": "g1"},
    {"group": "g1", "name": "Openers"},
    {"mark": True},
    {"pause": True},
    {"page": "Prep"},
    {"add": 2, "to": "MAIN"},
    {"mark": True},
    {"resume": True},
    {"page": "Duel"},
    deal("duel-1", 7_712_039_645_005),
    act(0, t="lp", seat=1, delta=-1500),
    act(0, t="note", text="Keep the trap", seat=0),
    act(1, t="note", text="Mine to say", seat=1),
    act(1, t="draw", seat=1, n=1),
    {"undo": True},
    act(0, t="phase", phase="MAIN1"),
    deal("duel-2", 7_712_039_645_006),
    act(0, t="draw", seat=0, n=1),
    {"new": True},
    {"add": 2, "to": "MAIN"},
    {"load": True},
    {"remove": 1, "from": "MAIN"},
]

CLOCKS = [0, 999, 61_000, 3_599_999, 3_600_000, 36_061_001]

if __name__ == "__main__":
    asked = {
        "format": 1,
        "clocks": CLOCKS,
        "states": STATES,
        "groups": [{"before": before, "after": after} for before, after in GROUPS],
        "left": LEFT,
        "taught": TAUGHT,
    }
    with open(sys.argv[1], "w", encoding="ascii") as out:
        json.dump(asked, out, indent=1)
        out.write("\n")
