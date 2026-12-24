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

A store Kotlin gains is kept without anybody asking, and a test fails for one that is left out and not on its list.

`adopt::put_back` is the way back. What it will write over is copied to `backups/replaced/` first, a file made since stays, and a file keeps the
time it was changed, by which sync tells the newer. Cut off half way, it is only done again. `--move-check` tries both on a copy
([the steps](../rust/R8.md#trying-it-on-kais-own-computer)).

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

### A sync that goes on over the switch

`tools/rewrite/stores.sh --sync <folder>`, 24 December 2026, made-up data. A desk with one of every store and a tablet synced in a
folder with the Kotlin app. The Rust app opened the desk's folder, synced, added a card, deleted a deck, added a line to a note
the tablet had written, and synced again. Then Kotlin synced the tablet, and the desk with Kotlin put back on it.

- The desk took what the tablet had sent. It sent nothing of its own but the letter to its paired phone.
- The tablet got the three changes and no other. Its own deck and note stayed.
- Kotlin, put back on the desk, had nothing to take, to merge or to choose between.

**The app cannot do this yet, and must not.** The preview refuses a place a Kotlin app has used, and the test holds that too:
not a byte there changed. What follows the refusal was run past it, inside the crate. So the switch owes two things:

1. **The wall taken away** (`neue_core::sync::own_place`), as [R8](../rust/R8.md#the-last-kotlin-release) says.
2. **Kotlin's own agreement taken over at the first start**, with the library it was made for. Today `sync/memory.rs` passes over a
   state whose device does not begin with `rs-`, and one with no `sync/library.txt` beside it. With the wall gone and this left out,
   the desk comes back as a new device: the old one stays in every list, and a deck deleted on it since its last sync comes back.
   It must be taken over only where `sync/place.txt` is not empty and `sync/aside.txt` names every library set aside.

### What was only opened over

The other 107 were found as they were, which shows that opening the app harms none of them. It does not show that the Rust app
can change one and leave it whole. Below, each kind somebody would miss and what a test must do before that is shown. All of
them go into the same round: Kotlin writes the file with every field filled, the Rust app changes it as its page does, and
Kotlin reads it again. "No writer yet" means that nothing in the Rust app writes the file, so there is nothing to test.

**First: conversations, sync and the site**

| Store | What the test does |
| --- | --- |
| `ai/sessions/*.json` | Says one thing in a kept conversation to a scripted model, renames it, and finds every earlier turn, tool call and picture still in it |
| `ai/images/*/` | Attaches a second picture; the first is still the one its turn names |
| `ai/traces/*.jsonl` | The same run adds its lines after those there, and none is rewritten |
| `ai/predictions.json`, by a duel's end | A duel ends and the chance given on it is scored, the others left |
| `sync/state.json`, `place.txt`, the synced folder | **Done**, as above |
| `sync/seen.json` | A file another version wrote is read as seen, and asked about once |
| `site/site.json` | The guide's words change and the page is put up again on a stand-in for GitHub, to the same repository and file |
| `ai/guides/*.suggestions.json` | A suggestion added, one withdrawn; the answers and comments under the others stay |
| `guide-art/*.zip` | Nothing: a pack is named by its content, so a new cover is a new file and none is written over |

**Second: what a deck has been taught**

| Store | What the test does |
| --- | --- |
| `ai/reports/*.json` | A Fine Tuning run ends with a report; the earlier ones stay in the file |
| `ai/exams/*.json` and `*.sitting.json` | A sitting half answered goes on from its next question. No writer yet |
| `ai/courses/*/course.json` | Paused and gone on with; the steps done stay done |
| `ai/courses/*/notes`, `pages`, `pace.txt` | A chapter read adds its page and its notes. No writer yet |
| `ai/replays/library.json` | A replay added, and one taken out with its words |
| `ai/seminars/*/*.json` | A seminar renamed and a passage changed; its clock and its duels stay |
| `ai/brain/*/` (Sleep) | One kept and one put back, from a night Kotlin wrote down |
| `ai/brain/*/hypotheses.json` | One more stated; a game logged after it is counted, and none from before |
| `ai/code/*/`, `admitted.json` | A new version beside Kotlin's. What Kotlin let in on this device is still let in, by the same hash |
| `ai/brain/*/playbook-series.json` | A series ends and is added. No writer yet |

**Third: work under way**

| Store | What the test does |
| --- | --- |
| `ai/crews/*/log.jsonl`, `wrote.json` | A crew cut off by the switch is folded and gone on with; a write that waits is kept, and one undone |
| `ai/crewhistory/*/*.json` | A second crew ends beside the first |
| `ai/schedules.json`, `ai/run/confirmed.json` | One turned off; one confirmed under Kotlin is not asked about again |
| `ai/run/routes-seen.json` | A new route is said once, and an old one not again |
| `ai/swarm/*/` but the journal | A campaign goes on from its log, and a draft that waits is decided |
| `ai/remote/devices.json`, `mail-seq.txt` | A paired phone is still paired, and the next letter takes the next number. No writer of the number yet |
| `ai/evals/*.json` | A set run again stands beside the earlier run. No writer yet |
| `lab/kept.jsonl`, `log.jsonl` | A trial kept, after those there. No trial runs in the Rust app yet |
| `lounge/` | A friend sits down at a kept seat with the deck left there. No writer yet |
| `operator/` | A call adds to the log, and an unread message is still unread |

**Last: the duel, the Mapper and what is read from the network**

| Store | What the test does |
| --- | --- |
| `duel/replays/*.json`, `records/*.json` | A replay is named and a step cut; a duel ends and is counted with Kotlin's |
| `duel/combos/*.json` | A combo recorded beside the first |
| `duel/coach/*.json` | A replay reviewed half way is gone on with |
| `duel/series/*.json`, `ladder.json`, `search/value-*.json` | A game more in each; the version in use stays the one in use. No writer yet for the ladder |
| `duel/lines.txt` | A line typed, the older ones still offered |
| `effects/mapper/*/starters.json`, `train/` | A round goes on from Kotlin's checkpoint; the network in use stays |
| `shootout/*/versus/`, `*.priors.json`, `*.ablation.json` | A pair judged, a line of the reading changed, a comparison run again |
| `deckversions/*/` | An older version put back, and compared |
| `banlists/`, `field/latest.json` | A newer list fetched from a stand-in; the older days stay |
| `crashes/*.json` | A second crash of the same kind is counted with the first |

Not listed: pictures and downloads, which come back by themselves, and this device's locks and scripts. Many of these have a
test in Rust that writes and reads its own file. Those do not count here, because Kotlin has not read what they leave.
Nothing here opens an installer, Windows or a Mac: `rust-switch-trial.yml` does.

## Still open

- **The files the core cannot read yet**, the first table of [the list](STORES.md). Four belong to slices already marked
  done: the ladder's book, saved puzzles, and the Mapper's boards and stress suites have their logic ported and not their
  file's reader. R7.5 needs them.
- **Keys on Android.** The Rust app reads Kotlin's file on a desk, and on Android asks the Keystore for the same key by its name. No device has
  shown that an app installed over the old one is given it.
- **The second half of the first start**: the app calling `keep`, the note a person sees, and the way back offered in Settings
  ([what is missing](../rust/R8.md#what-a-folder-must-pass)).
