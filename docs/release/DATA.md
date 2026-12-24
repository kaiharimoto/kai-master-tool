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
`backups/before-<version>/`. The original is not touched. **It refuses the Kotlin app's own folder until the switch.**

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

## Still open

- **The files the core cannot read yet**, the first table of [the list](STORES.md). Four belong to slices already marked
  done: the ladder's book, saved puzzles, and the Mapper's boards and stress suites have their logic ported and not their
  file's reader. R7.5 needs them.
- **Keys on Android.** The Rust app reads Kotlin's file on a desk, and on Android asks the Keystore for the same key by its name. No device has
  shown that an app installed over the old one is given it.
- **The door itself**, and the start on Android ([what is missing](../rust/R8.md#what-a-folder-must-pass)).
