# Moving a person's data from the Kotlin app

What the Rust app does with a data folder the Kotlin one wrote, and what holds it. The switch itself is
[R8](../rust/R8.md). Made-up data only: nobody's own data is needed for any of this.

| Question | Answer | Held by |
| --- | --- | --- |
| What does the Kotlin app keep? | [Every store](STORES.md), found by reading its source | `cargo xtask stores --check` |
| Can two apps write one folder at once? | No. The lock is Java's own kind, so each sees the other's | `neue-profile/tests/lock.rs`, with a real Java |
| Is a file that cannot be read ever written over? | Not the database's rows, nor the pages' files that are ported | `neue-store`'s `prefs`; each page's own store |
| Does a full disk leave a half-written file? | No. A file is written beside its place and moved in | `neue-store/tests/homes.rs`, with a small limit on a file's size |

## The first start

`neue_store::adopt::keep` is the first start's first half: it holds the folder, copies the database with whatever lies
beside it and the person's files, settles the copy, looks at every page of it, reads everything in it, and only then gives the copy its name,
`backups/before-<version>/`. The original is not touched. **Only the switch's own build opens the Kotlin app's folder** (`docs/rust/R8.md`, "The door").

| The folder | What happens |
| --- | --- |
| Whole, from any schema since the first (1 to 4) | Kept byte for byte, and read |
| The app was ended in a write | The write is undone, or finished, on the copy. Android leaves this often |
| Cut short, scribbled over, emptied or filled with nothing | Refused. "Your decks could not be read, so nothing was changed" |
| Written by a newer version | Refused, and says which way out there is |
| The old app is still open | Refused, and says so |
| No room on the disk | Refused, and says how much is needed. Nothing half made is left |

An emptied database is worth its own row. SQLite opens one without a complaint, as a new one with no decks, so without the
check a person whose file was lost to a power cut would simply find no decks.

## What is kept, and the way back

The kept copy holds the database and every file, each read back after it is written, but these:

| Left out | Why |
| --- | --- |
| Card pictures, the speech model, pages looked up, effects' tests | Made again when missing |
| `secrets/`, `ai/credentials.*`, `browser/` | Keys and logins lie in one place only. The Rust app never writes over a keys file it cannot read |
| Recorded takes, a seminar's sound, `updates/` | Too large to have twice. **The app that takes over must not write over them** |
| `logs/`, `cli-run/`, the locks, `operator/alive.json`, `quit` and `update.log` | Of this moment. An `alive.json` put back would speak for an app that is not running |
| `backups/` | They are the other copies |

A link in the folder is passed by, and the note at the first start says how many there are. A file that cannot be read stops the first start,
and is named. A file that may only be read is copied, and its copy may be written.

A store Kotlin gains is kept without anybody asking, and a test fails for one that is left out and not on its list.

`adopt::put_back` is the way back. What it will write over is copied to `backups/replaced/` first, a file made since stays, and a file keeps the
time it was changed, by which sync tells the newer. `--move-check` tries both on a copy
([the steps](../rust/R8.md#trying-it-on-kais-own-computer)).

Everything it writes is on the disk before the first file takes its place, and the database goes last. Ended half way, it is done again at the
next start. Refused half way, it is undone. Where it cannot be undone either, the next two starts try again, and then the app opens and says
where both halves lie; no test has met that last case. **A way back that was asked for is dropped once the Kotlin app has been used again**, so
old decks never go over new work.

Each file's SHA-256 is kept in `sums.txt` beside the copy, and nothing is put back from a copy that no longer matches it. 1.2 GB in 10,100 files
was kept in 2.5 seconds on a fast disk here; a slow one has not been tried. The operator's update waits 120 seconds for the new app.

**When it is made.** `backups/taken-by.txt` lists the versions of this app that opened the folder. When `last-version.txt` names one that is
not there, the Kotlin app was the last to use it, and everything is kept again.

**When the library was away.** A start that finds the folder used and no library in it writes which version that was in
`backups/gone.txt`. The app makes an empty library in the place, marked as its own (`application_id`), so the one that comes back is known
for Kotlin's, however often the app was used in between: it is kept, under the version that made it.

**Sync goes back with it.** `sync/state.json` is put back with the decks it speaks of. Left at the newer one, the older decks would count as
changes made here and be sent over the newer ones elsewhere.

## The files beside the database

`neue_store::files` reads 66 kinds of file with the core's own readers, writes each again and compares. The copy check
kai runs (`--copy-check`) now does this for the whole folder. It prints kinds, counts and the names of keys. It never
prints a file's name or a value.

The made-up homes of `neue-store/tests/homes.rs` hold 83 documents of 27 kinds, taken from Kotlin's own `OldDataTest`
as the tests run. A shape added there is in the homes at once. Each is also cut in half, emptied, filled with nothing and
scribbled on, and none is then taken for a file that was read.

## Every store through the app itself

`tools/rewrite/stores.sh <folder>` goes the whole way round, with made-up data and no Android SDK. The Kotlin app writes a folder
with one of every store on [the list](STORES.md), every field of each filled, and some with a key no version knows. The Rust
app opens it with its own holders, changes one thing in each store its pages reach, and closes. The Kotlin app reads the
folder again. `--home` makes the first folder alone. The code is `neue/stores/EveryStoreTest.kt` and `neue-host/tests/every_store.rs`.

**On 24 December 2026 nothing was lost.** Of 145 files and database rows, 107 were left as they were, byte for byte, and 38
were changed. No file was renamed, and Kotlin read every one again.

| Store | What was done to it | A later version's key |
| --- | --- | --- |
| Decks | A card added in the builder, saved | Kept |
| Settings, webs, Prep | A setting, a web's name, the person's name | **The row is not saved over.** See below |
| `ai/MEMORY.md`, `USER.md`, `webs/*.md`, `guides/*.md`, skills | A line added, a skill's words changed | It is text: every line stays |
| `ai/guides/*.notes.json`, `ai/feedback.jsonl`, Heavy Swarm's journal, a World's log | A mark or a line added | Kept |
| `ai/guides/*.book.json`, playbooks, evidence, predictions, proposals | A writing style, an entry, a chance, a proposal | Lost, as in Kotlin |
| The duel in play, house rulings, puzzles | A note, a ruling, a new name | Lost, as in Kotlin |
| Effects' reviews and marks, the goldfish | A warning accepted, a card played, an end board | Lost, as in Kotlin |
| The Mapper's boards, run, presets and suite | Two hands mapped, a preset and a set kept | Lost, as in Kotlin. The boards that were there stay |
| Shootout's hands and rubric | A hand judged, a rule added | Lost, as in Kotlin |
| Presentations and takes | A new name each | Lost, as in Kotlin |
| A World and its desktop | A file written, a window opened | Lost, as in Kotlin |
| The Companion's match | 100 life points taken off | Neither app opens a match with one; both leave the file |
| `secrets/credentials.json`, `logs/neue.log`, `backups/` | A key and a line added, a backup made | Not tried |

"As in Kotlin" is read from the Kotlin source: its serializers pass over a key they do not know, and the next save is without it.
It matters only to somebody who goes back from a newer version to an older one.

**Settings, webs and Prep that hold a key this version does not know are never saved over.** The app opens on them, says that
they are left as they are, and every change lasts only while it is open. Kotlin saves over
them instead. It cannot happen on the day of the switch if the Rust app knows every setting of the last Kotlin release, so the
last Kotlin release before it must not add one.

**Not changed in this round**, only opened over and found as they were: conversations, reports, exams, courses, seminars, crews,
schedules, the lab, Sleep's files, Ai's code, kept replays, finished duels, combos, reviews, series, the ladder, the starter table and the
training, earlier deck versions, sync's memory, the site, banlists, the field and crash reports. Whether each has a
test of its own that changes a file of Kotlin's was not looked into. Nothing here opens an installer, Windows or a Mac: `rust-switch-trial.yml` does.

## Still open

- **The files the core cannot read yet**, the first table of [the list](STORES.md). Four belong to slices already marked
  done: the ladder's book, saved puzzles, and the Mapper's boards and stress suites have their logic ported and not their
  file's reader. R7.5 needs them.
- **Keys on Android.** The Rust app reads Kotlin's file on a desk, and on Android asks the Keystore for the same key by its name. No device has
  shown that an app installed over the old one is given it.
- **The door itself**, and the start on Android ([what is missing](../rust/R8.md#what-a-folder-must-pass)).
