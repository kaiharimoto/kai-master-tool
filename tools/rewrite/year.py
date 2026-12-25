"""A made-up data folder the size of one that was used for a year, for measuring (docs/release/SLOW.md):

    year.py <a folder stores.sh --home wrote> <a folder to make>

The Kotlin app wrote one of each store; this makes many of the ones that grow: 14,000 cards, 200 decks, 40 guides with books,
300 replays, 500 conversations and a World. Every word is made up. Both apps open it, so they are measured on the same thing.
What begins work of its own (crews, courses, Heavy Swarm, sync, the operator) is left out: it would be measured with the rest.
"""

import copy
import json
import random
import shutil
import sqlite3
import sys
from pathlib import Path

CARDS, DECKS, GUIDES, REPLAYS, TALKS = 14_000, 200, 40, 300, 500
NOW = 1_797_800_000_000
DAY = 86_400_000
say = random.Random(7)
WORDS = (
    "you can add one made up lantern from your deck to your hand then discard if this card is sent to the graveyard special "
    "summon it but banish during the main phase opponent controls effect negate target monster spell trap once per turn "
    "activate only when both players draw until end next standby level attack position face down fern kite paper boat"
).split()


def words(n):
    return " ".join(say.choice(WORDS) for _ in range(n)).capitalize() + "."


def library(database):
    c = sqlite3.connect(database)
    few = [list(row) for row in c.execute("SELECT * FROM cardEntity ORDER BY id")]
    many = []
    for n in range(CARDS):
        card = list(few[n % len(few)])
        if n >= len(few):
            card[0] = 910_000_000 + n
            card[1] = f"{card[1]} {words(2)[:-1].title()} {n}"
            card[18] = str(card[0])
            card[13] = f"Made up {n % 400}"
        card[4] = words(say.randint(20, 90))
        # An address nobody answers at: neither app fetches a picture.
        card[14] = card[15] = None
        many.append(card)
    with c:
        c.execute("DELETE FROM cardEntity")
        c.executemany(f"INSERT INTO cardEntity VALUES ({','.join('?' * len(many[0]))})", many)
        c.execute("DELETE FROM cardSyncState")
        c.execute("INSERT INTO cardSyncState VALUES (1, ?, ?)", (NOW, CARDS))
        c.execute("DELETE FROM deckEntity")
        monsters = [card[0] for card in few]
        for n in range(DECKS):
            ids = [str(910_000_000 + 40 + (n * 61 + k * 7) % (CARDS - 40)) for k in range(14)]
            main = ",".join(x for x in ids for _ in range(3))[: 10 * 42 - 1]
            groups = {"groups": [{"id": f"g{g}", "name": f"Group {g}", "color": g, "cards": [int(x) for x in ids[g * 4 : g * 4 + 4]]} for g in range(3)]}
            row = (f"deck-{n:03}", f"Made-up deck {n}", main, "900000021,900000022,900000023", ",".join(str(m) for m in monsters[:15]), words(30))
            c.execute("INSERT INTO deckEntity VALUES (?,?,?,?,?,?,?,?,?)", (*row, json.dumps(groups), NOW - (300 - n) * DAY, NOW - (200 - n) * DAY))
        c.execute("DELETE FROM preferenceEntity WHERE prefKey <> 'card.pool'")
        # Shown everything, a deck to open with, and Ai on a made-up server of this machine's (`slow-hands.py` answers there).
        model = {"id": "made-up", "provider": "ollama", "label": "Made up", "model": "made-up", "baseUrl": "http://127.0.0.1:11434/v1"}
        settings = {"start": {"seen": "9.9.9"}, "defaultDeckId": "deck-000", "world": {"open": "made-up"}, "ai": {"connections": [model], "active": "made-up"}}
        c.execute("INSERT INTO preferenceEntity VALUES ('neue.ui', ?)", (json.dumps(settings),))
    c.execute("VACUUM")
    c.close()


def book(deck):
    """Twenty chapters of five sections: words, lists, cards and callouts, about as long as a guide that was written over months."""
    made = {"title": f"The guide to {deck}", "subtitle": words(8), "bigIdea": words(30), "roles": [], "chapters": [], "updatedAt": NOW}
    for chapter in range(20):
        sections = []
        for section in range(5):
            at = f"{chapter}-{section}"
            blocks = [{"type": "text", "text": words(120), "id": f"b{at}-{k}"} for k in range(5)]
            blocks.append({"type": "callout", "kind": "tip", "text": words(30), "id": f"b{at}-c"})
            blocks.append({"type": "checklist", "title": "Before you begin", "items": [words(10) for _ in range(5)], "id": f"b{at}-l"})
            sections.append({"id": f"s{at}", "title": words(4)[:-1], "blocks": blocks})
        made["chapters"].append({"id": f"c{chapter}", "title": words(4)[:-1], "summary": words(20), "sections": sections})
    return made


def main(home, out):
    if out.exists():
        sys.exit(f"{out} is there already")
    out.mkdir(parents=True)
    shutil.copy(home / "kai_master_tool.db", out)
    library(out / "kai_master_tool.db")

    guides, decks = out / "ai/guides", out / "ai/decks"
    guides.mkdir(parents=True)
    decks.mkdir()
    for n in range(GUIDES):
        notes = "\n".join(f"- [2026-{say.randint(1, 12):02}-{say.randint(1, 28):02}] {words(40)}" for _ in range(200))
        (guides / f"deck-{n:03}.md").write_text(notes + "\n")
        (guides / f"deck-{n:03}.book.json").write_text(json.dumps(book(f"Made-up deck {n}")))
        (decks / f"deck-{n:03}.md").write_text("\n".join(f"- [2026-11-01] {words(30)}" for _ in range(30)) + "\n")
    (out / "ai/MEMORY.md").write_text("\n".join(f"- [2026-11-01] {words(30)}" for _ in range(200)) + "\n")

    duel = json.loads((home / "duel/replays/duel-one.json").read_text())
    (out / "duel/replays").mkdir(parents=True)
    for n in range(REPLAYS):
        made = copy.deepcopy(duel)
        made["header"]["id"] = f"duel-{n:03}"
        made["header"]["created"] = made["saved"] = NOW - n * DAY
        made["name"] = f"Made-up replay {n}"
        entries = made["entries"]
        phases = ["STANDBY", "MAIN1", "BATTLE", "MAIN2", "END"]
        for k in range(240):
            action = {"t": "note", "text": words(12)} if k % 2 else {"t": "phase", "phase": phases[k // 2 % 5]}
            entries.append({"i": len(entries), "at": NOW + k, "seat": k // 40 % 2, "group": k + 2, "action": action})
        (out / f"duel/replays/duel-{n:03}.json").write_text(json.dumps(made))

    (out / "ai/sessions").mkdir()
    for n in range(TALKS):
        turns = []
        for k in range(30):
            role = "ASSISTANT" if k % 2 else "USER"
            turns.append({"role": role, "parts": [{"type": "text", "text": words(150 if k % 2 else 25)}], "at": NOW - n * DAY + k})
        made = {"id": f"talk-{n:03}", "title": words(5)[:-1], "createdAt": NOW - n * DAY, "updatedAt": NOW - n * DAY, "connection": "", "turns": turns}
        (out / f"ai/sessions/talk-{n:03}.json").write_text(json.dumps(made))

    world = out / "world/made-up"
    shutil.copytree(home / "world/made-up", world)
    for n in range(60):
        (world / f"files/made-{n}.js").write_text("\n".join(f"// {words(12)}" for _ in range(60)))
    # What the last to open it was: neither app takes it for somebody new.
    (out / "backups").mkdir()
    (out / "backups/last-version.txt").write_text("1.3.5")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(Path(sys.argv[1]), Path(sys.argv[2]))
