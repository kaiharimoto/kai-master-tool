"""The last step of the switch's trial (docs/rust/R8.md, step 6): the installed Kotlin app opens a data folder the Rust app wrote.

    switch-read.py put <the Kotlin app's data folder> <what the Rust app wrote> <the Rust app's version>
    switch-read.py read <the Kotlin app's data folder> <what the Rust app wrote> <the Kotlin app's version>

What the Rust app wrote is a data folder, or a library alone. `put` lays it in the Kotlin app's place, whatever was there, with the
Rust app's version as the last that opened it. The Kotlin app is started then, and because another version was there last it backs up
everything it can read before it does anything else. `read` waits for that backup and holds it against what was written: each deck, each
document, and each file it carries. So it is the app itself that read them, and no door in the Rust app is needed: the data comes
from its own code in a test, which may open a made-up folder of this kind.
"""

import json
import os
import shutil
import sqlite3
import sys
import time
import zipfile
from pathlib import Path

LIBRARY = "kai_master_tool.db"
WAIT = 150
# The documents a backup carries.
KEPT = {"neue.ui", "neue.webs", "neue.prep"}


def put(data, wrote, version):
    if data.exists():
        shutil.rmtree(data)
    if wrote.is_dir():
        shutil.copytree(wrote, data)
    else:
        data.mkdir(parents=True)
        shutil.copyfile(wrote, data / LIBRARY)
    # Kotlin 1.3.3 closes when a card's picture has an address that is none, as made-up cards have: not what is tried here.
    library = sqlite3.connect(data / LIBRARY)
    with library:
        library.execute("UPDATE cardEntity SET imageUrl = NULL, imageUrlSmall = NULL")
    library.close()
    (data / "backups").mkdir(exist_ok=True)
    for name in ("last-version.txt", "taken-by.txt"):
        (data / "backups" / name).write_text(version)


def cards(text):
    return [int(card) for card in text.split(",") if card]


def held(library):
    """The decks and the documents of a library, by id and by key."""
    library = sqlite3.connect(library)
    rows = library.execute("SELECT id, name, main, extra, side, notes, extendedJson FROM deckEntity").fetchall()
    decks = {
        row[0]: (row[1], *map(cards, row[2:5]), row[5] or "", json.loads(row[6]) if row[6] else None) for row in rows
    }
    documents = {key for (key,) in library.execute("SELECT prefKey FROM preferenceEntity")}
    library.close()
    return decks, documents


def newest(data, version):
    """The backup `version` made, once it is whole."""
    for path in sorted((data / "backups").glob("*.nmtbackup"), reverse=True):
        try:
            with zipfile.ZipFile(path) as backup:
                if json.loads(backup.read("manifest.json"))["version"] == version:
                    return path
        except (OSError, KeyError, ValueError, zipfile.BadZipFile):
            pass
    return None


def read(data, wrote, version):
    until = time.monotonic() + WAIT
    while (made := newest(data, version)) is None:
        if time.monotonic() > until:
            log = data / "logs" / "neue.log"
            there = "\n".join(sorted(str(path.relative_to(data)) for path in data.rglob("*"))[:60])
            sys.exit(f"Kotlin {version} made no backup in {WAIT} s.\n{there}\n{log.read_text(encoding='utf-8', errors='replace')[-3000:] if log.is_file() else ''}")
        time.sleep(1)
    decks, documents = held(wrote / LIBRARY if wrote.is_dir() else wrote)
    wrong = []
    with zipfile.ZipFile(made) as backup:
        names = set(backup.namelist())
        found = {}
        for name in names:
            if name.startswith("decks/"):
                deck = json.loads(backup.read(name))
                parts = (deck.get(part, []) for part in ("main", "extra", "side"))
                found[deck["id"]] = (deck["name"], *parts, deck.get("notes", ""), deck.get("extended"))
        for deck, is_ in decks.items():
            if found.get(deck) != is_:
                wrong.append(f"the deck {deck}: {is_} was written, {found.get(deck)} was read")
        wrong += [f"the deck {deck} is from nowhere" for deck in found.keys() - decks.keys()]
        wrong += [f"the document {key} was not read" for key in documents if key in KEPT and f"prefs/{key}.json" not in names]
        carried = 0
        if wrote.is_dir():
            for path in sorted(path for path in wrote.rglob("*") if path.is_file()):
                name = path.relative_to(wrote).as_posix()
                if name in names:
                    carried += 1
                    # A log the app adds to as it opens still begins with what was written.
                    if not backup.read(name).startswith(path.read_bytes()):
                        wrong.append(f"{name} is not as it was written")
    aside = [*data.glob(f"{LIBRARY}.damaged-*"), *(data / "backups" / "unread").glob("*.json")]
    before = lambda path: wrote.is_dir() and (wrote / path.relative_to(data)).exists()
    wrong += [f"{path.name} was set aside as not reading" for path in aside if not before(path)]
    if (data / "crash.txt").is_file():
        wrong.append("it closed after an error:\n" + (data / "crash.txt").read_text(encoding="utf-8", errors="replace")[:2000])
    if not decks:
        wrong.append("no deck was written, so this shows nothing")
    if wrong:
        sys.exit("\n".join(wrong))
    files = f", {carried} files" if carried else ""
    print(f"Kotlin {version} opened what the Rust app wrote: {len(decks)} decks as they were written{files}, nothing set aside")


if __name__ == "__main__":
    if os.environ.get("NEUE_THROWAWAY") != "1":
        sys.exit("NEUE_THROWAWAY=1 says this machine may be changed")
    how, folder, source, which = sys.argv[1:]
    {"put": put, "read": read}[how](Path(folder), Path(source), which)
