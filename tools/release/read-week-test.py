#!/usr/bin/env python3
"""read-week.py held to the program: read-week-test.py <the 1.90 program> <a made-up data folder that the old Neue has read> [the commit]

For every row that a made-up folder can bring about, one is made, the program's own two checks are run on it, and what they wrote is read.
The other sentences are held to the program's source at the commit (b670a5dabc, the week's), which has to have each of them.
Made-up folders only, in a place of their own.
"""
import contextlib
import importlib.util
import io
import json
import os
import pathlib
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("read_week", HERE / "read-week.py")
sys.dont_write_bytecode = True
week = importlib.util.module_from_spec(spec)
spec.loader.exec_module(week)

PROGRAM, HOME = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
COMMIT = sys.argv[3] if len(sys.argv) > 3 else "b670a5dabc"
YES, LOOK, NO = 0, 1, 2
wrong = []


def holds(what, whether, more=""):
    print(("  ok   " if whether else "  WRONG ") + what)
    if not whether:
        wrong.append(what)
        print(more)


def read(check, move, place, raw=False, table="own"):
    """What the reader says of the two with box 10's numbers, those of the good copy where nothing else is given, and how it ends."""
    if table == "own":
        table = (str(TABLE[0]), "0") if TABLE else ()
    files = []
    for name, words in (("neue-check.txt", check), ("neue-move.txt", move)):
        files.append(place / name)
        files[-1].write_bytes(words if raw else as_windows(words))
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        ended = week.main([str(f) for f in files] + list(table))
    said = out.getvalue()
    assert said.rstrip().split("\n")[-1] == week.ENDS[ended]
    return ended, said


def as_windows(words):
    """As PowerShell 5 writes it: UTF-16 with its mark, CRLF."""
    return b"\xff\xfe" + words.replace("\n", "\r\n").encode("utf-16-le")


def run(flag, folder, **env):
    done = subprocess.run([PROGRAM, flag, folder], capture_output=True, encoding="utf-8", env=dict(os.environ, **env))
    return done.stdout


def sql(folder, *steps):
    library = sqlite3.connect(folder / "kai_master_tool.db")
    for step in steps:
        library.execute(*step)
    library.commit()
    library.close()


def row(folder, key, change):
    """A settings row's document changed."""
    library = sqlite3.connect(folder / "kai_master_tool.db")
    table, k, v = next((t, k, v) for t, k, v in SETTINGS)
    (text,) = library.execute(f"SELECT {v} FROM {table} WHERE {k} = ?", (key,)).fetchone()
    library.execute(f"UPDATE {table} SET {v} = ? WHERE {k} = ?", (change(text), key))
    library.commit()
    library.close()


def settings_table():
    library = sqlite3.connect(f"file:{HOME / 'kai_master_tool.db'}?mode=ro", uri=True)
    for (table,) in library.execute("SELECT name FROM sqlite_master WHERE type = 'table'").fetchall():
        names = [c[1] for c in library.execute(f"PRAGMA table_info({table})")]
        for k in names:
            if library.execute(f"SELECT 1 FROM {table} WHERE {k} = 'neue.ui'").fetchone():
                yield table, k, next(n for n in names if n != k)


SETTINGS = list(settings_table())
TABLE = []


def with_key(key, value):
    def change(text):
        document = json.loads(text)
        document[key] = value
        return json.dumps(document)
    return change


def first(folder, pattern):
    return next(p for p in sorted(folder.glob(pattern)) if p.is_file())


def spoil(folder, pattern, text):
    first(folder, pattern).write_text(text)


def added(folder, pattern, key):
    file = first(folder, pattern)
    file.write_text(with_key(key, 1)(file.read_text()))


def backup(folder, name, words):
    (folder / "backups").mkdir(exist_ok=True)
    (folder / "backups" / name).write_bytes(words)


def unfinished(folder):
    """A write left in the log beside the library, as an app leaves it that is ended."""
    subprocess.run([sys.executable, "-c", f"""
import os, sqlite3
library = sqlite3.connect({str(folder / 'kai_master_tool.db')!r})
library.execute('PRAGMA journal_mode=WAL'); library.execute('PRAGMA wal_autocheckpoint=0')
library.execute('CREATE TABLE IF NOT EXISTS madeUp (n)'); library.execute('INSERT INTO madeUp VALUES (1)'); library.commit()
os._exit(0)"""], check=True)


def cleaned(place):
    """A copy of the made-up folder with no file in it that does not read, or that holds a default: those are what the rows put in."""
    folder = place / "clean"
    shutil.copytree(HOME, folder)
    for name in ("secrets", "cli-run", "browser", "backups"):
        shutil.rmtree(folder / name, ignore_errors=True)
    for _ in range(9):
        said = run("--copy-check", folder)
        kinds = [k for k in week.KINDS if re.search(rf"^  {re.escape(k)}: ", said, re.M)]
        if not kinds:
            return folder
        for kind in kinds:
            for file in folder.glob(kind):
                file.unlink()
    raise SystemExit(f"the folder is not fit for this:\n{said}")


# What is done to the folder; what the check's file, then the other's, has to be read as; how both end together.
ROWS = [
    ("nothing", lambda f: None, ["nothing lost"], ["each of them is as it was"], YES),
    ("a width the app puts right", lambda f: row(f, "neue.ui", with_key("poolWidth", 5000.0)), ["LOOK  nothing lost, but values moved: 1", "280 to 960", "neue.ui: poolWidth"], [], LOOK),
    ("a file with a key of no Neue", lambda f: added(f, "ai/sessions/*.json", "aLaterBuildsKey"), ["no reason known here", "ai/sessions/*.json: aLaterBuildsKey"], [], LOOK),
    ("a file that holds its default", lambda f: shutil.copytree(HOME / "deckversions", f / "deckversions", dirs_exist_ok=True), ["most likely a default", "deckversions/*/*.json: version"], [], LOOK),
    ("a file that does not read", lambda f: spoil(f, "ai/sessions/*.json", "{"), ["WAITS lost, files that do not read", "ai/sessions/*.json: 1 of 1 do not read"], ["each of them is as it was"], NO),
    ("a backup that is none", lambda f: backup(f, "2026-01-01 0000 Weekly.nmtbackup", b"made up"), ["LOOK  lost, in an old backup", "2026-01-01 0000 Weekly.nmtbackup"], [], LOOK),
    ("settings that do not read", lambda f: row(f, "neue.ui", lambda _: "{"), ["WAITS settings kept as they are", "cannot read the settings"], [], NO),
    ("settings with a key of no Neue", lambda f: row(f, "neue.ui", with_key("aLaterBuildsKey", 1)), ["WAITS settings kept as they are", "never save the settings"], [], NO),
    ("webs that do not read", lambda f: row(f, "neue.webs", lambda _: "{"), ["cannot read the webs"], [], NO),
    ("a settings row of no Neue", lambda f: sql(f, (f"INSERT INTO {SETTINGS[0][0]} ({SETTINGS[0][1]}, {SETTINGS[0][2]}) VALUES ('made.up', '{{}}')",)), ["a row of no Neue we know"], [], LOOK),
    ("no deck", lambda f: sql(f, ("DELETE FROM deckEntity",)), ["with no deck, or no settings"], ["0 decks"], LOOK),
    ("a folder that box 10 leaves out", lambda f: (f / "secrets").mkdir(exist_ok=True), ["secrets ought not to be in the copy"], [], YES),
    ("no library", lambda f: (f / "kai_master_tool.db").unlink(), ["WAITS the check did not run"], ["WAITS any other: no library"], NO),
    ("a library that does not open", lambda f: (f / "kai_master_tool.db").write_bytes(b"made up" * 900), ["WAITS the check did not run"], ["WAITS any other: the library does not read"], NO),
    ("a newer library", lambda f: sql(f, ("PRAGMA user_version = 9",)), ["the library is a newer Neue's"], ["WAITS any other: a newer library"], NO),
    ("a write not finished", unfinished, ["Neue was open, or ended in a write"], ["good  a write settled on the copy", "each of them is as it was"], NO),
]

# What a made-up folder does not bring about: each as the program words it, and the words of the source it is made of.
LOST = ["decks: 3 read, 2 back", "deck 2 of 3: not back", "deck 1 of 3: its cards differs", "cards: 9 read, 8 back, 1 not as they were",
        "cards: the time the pool was saved differs", "settings neue.webs: not back", "settings neue.ui: as the app reads it, 2 not as they were: scale, ai.name",
        "settings made.up: 1 not as they were: a.b", "settings made.up: its text differs"]
OLD = ["backup a b.nmtbackup: 3 decks said, 2 back", "backup a.nmtbackup: ai/made up.json left: it does not read, so what is here stays", "backup a.nmtbackup: did not restore (Sqlite(Made up))"]
MOVES = ["the database did not come back as it was kept", "2 of 137 files did not come back as they were", "137 files to keep, 136 kept",
         "Neue needs 812 MB of free space to keep a copy of your decks before it updates them. Nothing was changed. Make room on the disk your data is on, then open Neue again.",
         "Neue is already open. Close it, then try again.",
         "In your data folder, ai/decks is a link to another place, and Neue opens only what is in the folder itself. Put what it leads to where the link is, then open Neue again. Nothing was changed.",
         "Your data could not be opened, so nothing was changed: ai/made-up.json: The process cannot access the file because it is being used by another process. (os error 32)",
         "Your data is only partly put back: made up. Open Neue again and it goes on. Nothing is lost.",
         "There is not enough space on the disk. (os error 112)", "words that are in no source"]
SOURCE = {
    "check.rs": ["copy-check: lost\\n  ", "nothing lost, but reading moved {} stored values", "nothing lost of the database, the backups and the files read as data",
                 "the files counted above are carried as they are and not read as data, so this run says nothing of them", "the check did not run: ",
                 "is the Kotlin app's own data folder, or inside or round it: copy it somewhere else and", "not read as data yet: ", "{name}: not listed", "beside the database: {loose} files",
                 "database: version {}, {} decks, {} cards, settings rows {}", "written into a store of the preview's own and read back: {} lost",
                 "a deck's payload holds a number that is not finite", "settings {key}: kept as it is: {why}", "settings {key}: not saved ({why:?})",
                 "settings {key}: as the app reads it, {added} defaults added{}", ", {} moved: {}", "backup {name}: by {} ({}), {} decks and {} files back, settings {}",
                 "decks: {} read, {} back", "deck {} of {}: not back", "deck {} of {}: its {field} differs", "cards: {} read, {} back, {differing} not as they were",
                 "cards: the time the pool was saved differs", "settings {key}: not back", "settings {key}: as the app reads it, {} not as they were: {}", "settings {key}: {} not as they were: {}",
                 "settings {key}: its text differs", "{kind}: {} of {} do not read", "{kind}: {} read as data", "{kind}: {key} (in {files})", "backup {name}: does not read ({why:?})",
                 "backup {name}: did not restore ({why:?})", "backup {name}: {} decks said, {} back", "backup {name}: {entry} left: {why}"],
    "trial.rs": ["move-check: kept: the database with {decks} decks, and {files} files", "after every deck was deleted and every file spoilt, {} files were put back",
                 "each of them is as it was; the folder you gave was only read", "a write the app had not finished was settled on the copy", "the database did not come back as it was kept",
                 "{wrong} of {files} files did not come back as they were", "{files} files to keep, {} kept", "is the Kotlin app's own data folder, or inside or round it: copy it somewhere else and"],
    "adopt.rs": ["there is no data here to take over", "Neue is already open", "Your decks were saved by a newer version of Neue", "Your decks could not be read, so nothing was changed",
                 "Neue needs {} MB of free space", "Your data could not be opened, so nothing was changed: {why}", "Your data is only partly put back: {why}", "is a link to another place"],
    "prefs.rs": ["the preview writes only the format and the effect search into it", "this build does not know it", "it does not read", "it holds keys this build does not know"],
    "lib.rs": ["lies beside the database", "written by a newer app", "there is too little free space"],
}


def source(path):
    words = subprocess.run(["git", "-C", HERE, "show", f"{COMMIT}:rust/crates/{path}"], capture_output=True, encoding="utf-8", check=True).stdout
    # A sentence goes on over a line's end.
    return re.sub(r"\\\n\s*", "", words)


print(f"The program's source at {COMMIT}")
for name, sentences in SOURCE.items():
    words = source(f"neue-store/src/{name}")
    gone = [s for s in sentences if s not in words]
    holds(f"{name}: {len(sentences)} sentences", not gone, gone)
kinds = re.findall(r'^    \("([^"]+)", (?:Whole|Lines),', source("neue-store/src/files.rs"), re.M)
holds(f"the {len(kinds)} kinds of file", kinds and sorted(kinds) == sorted(week.KINDS), set(kinds) ^ set(week.KINDS))
rules = source("neue-core/src/stored/sanitise.rs")
snake = lambda place: re.sub(r"[A-Z]", lambda m: "_" + m[0].lower(), place.split(".")[-1])
gone = [place for place in week.RULES if f" {snake(place)}" not in rules]
holds(f"the {len(week.RULES)} places with a rule", not gone, gone)

with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as place:
    place = pathlib.Path(place)
    print("Files that the program wrote")
    good, clean = None, cleaned(place)
    for name, does, of_check, of_move, ends in ROWS:
        folder = place / "Made Up Person" / "neue-copy"
        shutil.copytree(clean, folder)
        does(folder)
        # As `robocopy` counts what it copied.
        TABLE[:] = [sum(1 for p in folder.rglob("*") if p.is_file() and p.relative_to(folder).parts[0] not in ("secrets", "cli-run", "browser"))]
        check, move = run("--copy-check", folder), run("--move-check", folder)
        ended, said = read(check, move, place)
        one, other = said.split("neue-move.txt\n  ", 1)
        fits = all(w in one for w in of_check) and all(w in other for w in of_move) and ended == ends
        holds(f"{name}: {week.ENDS[ends]}", fits and "not known" not in said and "Made Up Person" not in said, f"{check}\n{move}\n{said}")
        good = good or (check, move)
        shutil.rmtree(folder.parent)
    folder = place / "person" / ".local/share/neue-master-tool"
    shutil.copytree(clean, folder)
    env = {"HOME": str(place / "person"), "XDG_DATA_HOME": ""}
    ended, said = read(run("--copy-check", folder, **env), run("--move-check", folder, **env), place)
    holds("Neue's own folder: no", ended == NO and said.count("Neue's own folder") == 2 and str(place) not in said, said)

    print("A copy that is not whole")
    check, move = good
    TABLE[:] = [sum(1 for p in clean.rglob("*") if p.is_file())]
    for name, does, words in (
        ("the library alone", lambda f: [shutil.rmtree(p) if p.is_dir() else p.unlink() for p in f.iterdir() if p.name != "kai_master_tool.db"], "no file of Ai's folder"),
        ("with no folder of Ai's and of the duel", lambda f: [shutil.rmtree(f / n) for n in ("ai", "duel")], "no file of Ai's folder"),
        ("with no folder of the duel", lambda f: shutil.rmtree(f / "duel"), "Either the copy is not whole"),
        ("two files fewer", lambda f: [first(f, "duel/*/*.json").unlink() for _ in range(2)], "Either the copy is not whole"),
    ):
        folder = place / "half"
        shutil.copytree(clean, folder)
        does(folder)
        half = run("--copy-check", folder), run("--move-check", folder)
        ended, said = read(*half, place)
        holds(name, ended == LOOK and words in said, said)
        holds(name + ", beside a second file of the whole one", read(half[0], move, place)[0] != YES)
        if "Ai" in words:
            holds(name + ", beside a first file of the whole one", read(check, half[1], place)[0] != YES)
        shutil.rmtree(folder)
    holds("with no numbers of the table", (said := read(check, move, place, table=()))[0] == LOOK and f"are {TABLE[0]}." in said[1], said)
    holds("one file more, which box 10 passes over", read(check, move, place, table=(str(TABLE[0] + 1), "0"))[0] == YES)
    for table in ((TABLE[0] + 2, 0), (TABLE[0] - 1, 0), (0, 0)):
        holds(f"the table says {table[0]}", read(check, move, place, table=tuple(map(str, table)))[0] == LOOK)
    holds("1 under FAILED", read(check, move, place, table=(str(TABLE[0]), "1"))[0] == NO)

    print("Sentences that no made-up folder brings about")
    to_lost = check.split("copy-check: nothing lost")[0] + "copy-check: lost\n"
    for words in LOST:
        ended, said = read(to_lost + f"  {words}\n", move, place)
        holds(words[:70], ended == NO and "not known" not in said, said)
    for words in OLD:
        ended, said = read(to_lost + f"  {words}\n", move, place)
        holds(words[:70], ended == LOOK and "no fault of the move" in said and "not in this file then" in said, said)
    for words in MOVES:
        ended, said = read(check, f"move-check: {words}\n", place)
        holds(words[:70], ended == NO and ("any other: words" in said) == (words == MOVES[-1]), said)
    for words, ends in (("settings neue.ui: not saved (Unreadable)", NO), ("a deck's payload holds a number that is not finite", NO), ("words that are in no source", LOOK)):
        ended, said = read(check.replace("copy-check: written", f"copy-check: {words}\ncopy-check: written"), move, place)
        holds(words[:70], ended == ends, said)
    ended, said = read(check, move.replace("2 decks", "3 decks"), place)
    holds("another number of decks in each", ended == NO and "not of one copy" in said, said)

    print("As a PC writes them, and as they may come to us")
    ways = {"UTF-8, CRLF": ("utf-8", ""), "UTF-8 with its mark, CRLF": ("utf-8-sig", ""), "UTF-16, big end first": ("utf-16-be", "\ufeff"), "UTF-16 with no mark": ("utf-16-le", ""), "as one saved it in an old editor": ("cp1252", "")}
    for name, (coding, mark) in ways.items():
        both = [(mark + words.replace("\n", "\r\n")).encode(coding) for words in good]
        holds(name, read(*both, place, raw=True)[0] == YES)
    ended, said = read(move, check, place)
    holds("the two the other way round", ended == YES and "the other way round" in said, said)
    for name, both in {"one of them twice": (check, check), "one of them empty": (check, ""), "both empty": ("", ""), "another file": (check, "made up\n")}.items():
        ended, said = read(*both, place)
        holds(name, ended == LOOK and "it is not here" in said, said)
    # Cut off after any letter, neither is ever a yes. Without its last line's end alone, it is whole.
    for at, words in enumerate(good):
        yes = []
        for end in range(len(words.rstrip("\n"))):
            both = list(good)
            both[at] = words[:end]
            if read(*both, place)[0] == YES:
                yes.append(end)
        holds(f"{('neue-check.txt', 'neue-move.txt')[at]} cut off after each of its {len(words)} letters is never a yes", not yes, yes)
    holds("without the last line's end, a yes", read(good[0].rstrip("\n"), good[1].rstrip("\n"), place)[0] == YES)
    for path in (r"C:\Users\Made Up Person\neue-copy", r"\\?\C:\Users\Made Up Person\neue-copy", "/home/made-up-person/neue-copy"):
        for words in (f"{path} is the Kotlin app's own data folder", f'"{path}" cannot be used', f"x {path}"):
            holds(f"no path: {week.no_path(words)}", "ade" not in week.no_path(words).replace("made", "") and "person" not in week.no_path(words).lower())

print(f"\n{len(wrong)} wrong" if wrong else "\nall of it holds")
sys.exit(bool(wrong))
