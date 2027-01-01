# Moving a person's data from the Kotlin app

What the Rust app does with a data folder the Kotlin one wrote, and what holds it. The switch itself is
[R8](../rust/R8.md). Made-up data only: nobody's own data is needed for any of this.

| Question | Answer | Held by |
| --- | --- | --- |
| What does the Kotlin app keep? | [Every store](STORES.md), found by reading its source | `cargo xtask stores --check` |
| Can two apps write one folder at once? | No. The lock is Java's own kind, so each sees the other's | `neue-profile/tests/lock.rs`, with a real Java |
| Is a file that cannot be read ever written over? | Not the database's rows, nor the pages' files that are ported | `neue-store`'s `prefs`; each page's own store |
| Does a full disk leave a half-written file? | No. A file is written beside its place and moved in | `neue-store/tests/homes.rs`, with a small limit on a file's size |
| Does a power cut lose anything in the move? | [Not on any of 5,082 disks made by hand](../rust/R8.md#a-power-cut-and-a-full-disk) | `tools/rewrite/power-cut.sh`, by hand, on Linux |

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
| `lounge/members.json`, and `lounge/.members.json.tmp` where one was cut off | What lets a guest in again: as with keys, in one place only |
| `recovered/cut-off/` | Copied there out of the folder itself (below) |

**What the Kotlin app was cut off in the saving of.** On Windows it deleted a file before it gave the new one its name, so the newest a person
wrote can lie in `.x.json.tmp` with no `x.json` beside it. The first start copies each of these to `recovered/cut-off/` under its own path, once
the kept copy is whole. Nothing is deleted or put in its place, since a file can be gone because the person deleted it. The first start's note says how
many there are and where. One that could not be copied is counted in the note, and is in the kept copy.

A link in the folder is passed by, and the note at the first start says how many there are. A file that cannot be read stops the first start,
and is named. A file that may only be read is copied, and its copy may be written.

A store Kotlin gains is kept without anybody asking, and a test fails for one that is left out and not on its list.

`adopt::put_back` is the way back. What it will write over is copied to `backups/replaced/` first, a file made since stays, and a file keeps the
time it was changed, by which sync tells the newer. `--move-check` tries both on a copy
([how](../rust/R8.md#the-same-on-a-copy-of-a-real-folder)).

Everything it writes is on the disk before the first file takes its place, and the database goes last. Ended half way, it is done again at the
next start. Refused half way, it is undone. Where it cannot be undone either, the next two starts try again, and then the app opens and says
where both halves lie; no test has met that last case. **A way back that was asked for is dropped once the Kotlin app has been used again**, so
old decks never go over new work.

**Both have a window** where they take longer than a second (`neue_host::waiting`), and on Android a page. On a desk, closing it stops at the next
file: what was copied is removed, the folder is as it was but for `operator/quit`, which says as after any quit that nothing is to start Neue again by itself, and the next
start begins again. The files' last step, each in its
place, is not stopped. On Android nothing on the page stops it.

Each file's SHA-256 is kept in `sums.txt` beside the copy, and nothing is put back from a copy that no longer matches it. 1.2 GB in 10,100 files
was kept in 2.5 seconds on a fast disk here; on a slow one every thousand files take 25 seconds ([a slow disk](SLOW.md#a-slow-disk)). The operator's update waits 120 seconds for
the new app.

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
folder again. `--home` makes the first folder alone. The code is `neue/stores/EveryStoreTest.kt` and `neue-app/tests/every_store.rs`; the work Kotlin was in the middle of (`UnderWay.kt`) is gone on with by
`what_kotlin_left_…` in `neue-ai/tests/swarm.rs` and `neue-operator/tests/center.rs`.

**On 24 December 2026 nothing was lost.** Of 166 files and database rows, 95 were left as they were, byte for byte, 69
were changed and the 2 of a replay taken out were gone. No file was renamed, and Kotlin read every other one again.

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

**Settings, webs and Prep that hold a key this version does not know are never saved over.** The app opens on them, says as it
opens that they are left as they are, and every change lasts only while it is open. Kotlin saves over
them instead. It cannot happen on the day of the switch if the Rust app knows every setting of the last Kotlin release, so the
last Kotlin release before it must not add one (`tools/release/kotlin-stores.sh`).

**A conversation of Ai's that this version cannot read** is left as it is and is not in the list; the list says that it is kept.

### A sync that goes on over the switch

`tools/rewrite/stores.sh --sync <folder>`, last on 30 December 2026 with 1.3.9's code, made-up data. A desk with one of every store and a tablet synced in a
folder with the Kotlin app. The Rust app opened the desk's folder, synced, added a card, deleted a deck, added a line to a note
the tablet had written, and synced again. Then Kotlin synced the tablet, and the desk with Kotlin put back on it.

- The desk took what the tablet had sent. It sent nothing of its own but the letter to its paired phone, and that only where Kotlin had not sent it yet. Both were tried.
- The tablet got the three changes and no other. Its own deck and note stayed.
- Kotlin, put back on the desk, had nothing to take, to merge or to choose between.

**The preview does not do this, and must not.** It refuses a place a Kotlin app has used, and the test holds that first: not a
byte there changes. What the app itself does on the person's own data is written beside it and tried in the same run:

- **The wall is not asked** (`neue_core::sync::own_place`): the folder is one taken over (`DataRoot::taken`), which no build opens yet.
- **Kotlin's own agreement is taken over** at the first start (`neue_pages::sync::take_over`), so that the device goes on as the one
  it was. Without that, the desk came back as another device, and a deck deleted on it since its last sync came back; a test
  shows both. It is taken over only where Kotlin itself would hold to it: `sync/place.txt` names a place, and `sync/aside.txt` knows
  every library and document set aside since. Anywhere else the place is met afresh, and nothing is deleted.
- **Both apps mark the library** once the Kotlin release with B183's mend is on the device: a random word in the database (`neue.sync.library`)
  and in `sync/library.txt`, new with each agreement. Then there is nothing to take over: both go by the same mark and the same list of
  what was set aside, in either direction. A database that is gone, or an older one, has not that mark, and deletes nothing anywhere.
- **Both apps mark each folder that travels** the same way: a hidden file `.agreed` in it, and `sync/folders.json` beside the state.
  A folder that is gone, made again empty, or an older copy (Ai's playbooks, say, or the replays) is met afresh: what the other
  devices have comes back, and nothing they wrote since is undone. One single file that is gone is still read as deleted, since
  nothing tells it from one that was.

### A year of use on several devices

`tools/rewrite/two-years.sh`, on 25 December 2026, over the sync of `9e48e2717`. Made-up data: 1,540 files a device, a synced folder whose files
arrive late and out of order, two devices that change one thing at once, edits during a sync, syncs cut short. After every round all
devices have to hold the same, with everything in it that anybody wrote and nobody took out.

| Devices | Rounds | Edits | Lost |
| --- | --- | --- | --- |
| Rust, Rust | 44 | 757 | 0 |
| Kotlin, Kotlin | 53 | 906 | 0 |
| Kotlin, Rust | 52 | 908 | 0 |
| Three devices, both apps | 29 | 551 | 0 |
| A Kotlin app from before this sync, beside Rust | 35 | 666 | 7 |
| The same, three devices | 24 | 494 | 6 |

And with one device on the Kotlin release before until the middle of the time, then updated, over the sync that ships (`233f49192`'s):

| Devices | Rounds before, and lost | Rounds after the update, and lost |
| --- | --- | --- |
| Kotlin, and Kotlin a release behind | 57, 19 | 80, 0 |
| Rust, and Kotlin a release behind | 49, 8 | 66, 0 |

**So every device is updated before two are used at once.** Each of the 13, and of these 27, is one of two changes made to the same thing before either device had seen the
other's: a file of a deck another device deleted, a line of Ai's memory, a list of Prep's games. An app from before says nothing of what
its change was made from, so the newer stands alone, as it did between two of those apps (`docs/rust/BUGS.md`, B900).

**A setting cleared in the Rust app can come back while a Kotlin app syncs in the same place**: Material turned off, no default deck, no
active list. That app keeps its own where nothing came, and sends it with its next change: 22 of 300 made-up plays beside 1.3.6 or 1.3.7.
It ends when that device has the Rust app (B1088).

The Kotlin, Rust play counted one file as changed by nobody. It was a card's effect, which the app makes again when its script
is changed; the play had changed the script. So did the Rust, Kotlin play above, once.

### kai's week on three devices

`tools/rewrite/day_five.py --weeks`, on 1 January 2027, with the week's own apps: 1.90.3 (`b670a5dabc`) and 1.3.9, whose sync 1.5.15 has too. The check was made sharper twice, as its reader (r76b) found what it would pass over; the numbers here are of the last form,
and 140 weeks of the form before had the same result. First the page line by line. Then 42 weeks from a seed in orders the page allows: the PC on the new app, back and forward again; day 5; the tablet; the phone; and the PC's way
back at any point after day 5, synced on the old app or not. All three are used between two steps, sync in turn or at the same moment, and one may be off. In 22 weeks syncs are ended by force in the middle, in 22 the cloud's own program brings its files late and in no order, in 8 of them both.

Each thing is held by its name and by what is in it, from the evening before the week to its end: a deck with its Extra and Side Deck, its groups and its siding plan, a web, a game, a drill, an event, a setting, a pin, a line of a note, an entry of a list, a report, a seminar, a
talk, a replay and every other file (`tools/rewrite/week_ledger.py`, whose own cases are in `week_ledger_test.py`). What nobody touched has to be as it was, and what somebody changed as the last who had seen it made it. An edit says what it means to change, and whatever else
goes in that moment is a fault. At the end of each week one of each kind is changed, and then each is lost by hand, one at a time.

- **Nothing was lost for good.** Each device read all that the others had written. All of some 200 losses a week made by hand were found, of 65 kinds.
- **The other app, opened on the same folder, changes nothing in it**, neither what travels nor what does not: every file and every row of the library is held before and after, connections, keys, courses, takes, the Lounge's and the operator's files among them. What it does write is its copy before the first start (`backups/`) and its lock. No backup went.
- **Nothing was gone from a device on the way either**, to come back before they met.
- **B1710: an older version can stand over a newer one** where a sync stopped in its middle, by force or at "A file another device sent is missing from the store", and the same thing was changed again meanwhile where it had come from. Three times in the 182 weeks: twice a chapter
  of a guide, once a deck. On the new app the newer one is kept each time: a guide's in `ai/guide-recovery`, a deck's beside it as "(from Phone)". On 1.3.9, which has the fault too, a chapter that was taken out came back. It is mended for after the week.
- **Where two devices change one thing not knowing of each other**, which the play does far more often than a person, this is the apps' rule: a deck is there twice, each time; of an effect, a replay or another whole file one stands and the other is kept aside, each time. Of a web, a setting, a thing in
  Prep or the words of an entry one stands and no copy is kept, and of the settings and Prep it was the earlier of the two about every second time (B1007). Judged hands are merged, and the words of one stand. What one changed and another took out stays as it was changed; of Ai's own entries either may stand. The page's own lines walk into none of these.

What this does not show: both old devices are the desktop's Kotlin by other names, so no Android ran and no Google Drive; *Put back* in Backups is not in it, which the page tells kai not to use; the new app's first start makes its copy of the data here, but
without its window; the three are held against each other only after steps in which the PC syncs; when a deck was last saved and a web last changed is not compared; and a setting that is *cleared* may come back from an old app while one still syncs (B1088, above).

To run it: `WALK=day_five.py KOTLIN=<a checkout of neue-v1.3.9> tools/rewrite/fortnight.sh <empty folder> --weeks 1-20 [--cuts] [--carried]`, from a checkout of the new app's commit. Both checkouts need this branch's
`FortnightDevice.kt` and `sync/tests/fortnight.rs`, which are tests alone: they let all of a deck be changed.

### What goes of old crews, on three devices

kai's word of 25 December 2026 (B814): thirty days after a crew ends its full log and its agents' conversations go, and one line stays. `tools/rewrite/old_crews.py` lives 110 days on three devices over one synced folder, with crews that
end on each, and has every device look once a day as the app does. Devices are off for forty days, have a wrong clock, go back to 1.3.9 and forward again, or have their folder put back from an older copy; in some plays a look or a sync is ended in the
middle. On 1 January 2027, with 1.3.9, 1.90.3 and the second tree in 13 mixes: 144 plays, in the last 90 of them 1,764 crews cleared in 24,618 looks.

- **Nothing else ever went**: no duel, no guide, no conversation of the person's, no deck, and not the note of what a conversation read from outside. Each look is held file by file.
- **What was cleared did not come back**, from no device and after no absence. Put back from an older copy, a folder brings its old log with it, and the next look clears it again; where a change waits in that copy, the crew stays.
- **A crew whose changes wait for a Keep was never cleared.** What waits is known to its own device alone, and only that device clears the crew.
- **The line can be lost to B1710**, in two plays of those with forced ends: a sync ended by force on another device just as it took the file of lines, and the older file stood. The line then lies in `sync/kept` on that device. With the mend it does not happen.
- **A wrong clock can clear a crew early**: 76 of the 1,764 went 2 to 30 days after their true end: 45 as the device's clock was ahead when it looked, 31 as it was behind when the crew ended (B1787). The line stays; the log is gone.
- **With the rule of counted days** (B1787, `improve/a`: a crew goes once the device has had it, ended, on thirty different days): 83 more plays of 170 days on 1 January in five mixes, two or three devices each, 3,665 crews cleared in
  34,095 looks. None went wrongly, and none earlier than 27 days after its true end; 45 went at 27 to 30 days, all in plays with a wrong clock. Seven plays of the 90 asked for were not played.
- A device on the old app clears nothing until it is updated.

Whatever was due had gone by the end, each line says what the crew was for, how it ended and what it cost, and no half-written file was left. Planted and found: a duel deleted, a cleared crew's history put back, a look that does nothing, a line without its cost. Not shown: Android, and a cloud that is no folder.

### What was only opened over

The others were found as they were, which shows that opening the app harms none of them. It does not show that the Rust app
can change one and leave it whole. Below, each kind somebody would miss and what a test must do before that is shown. All of
them go into the same round: Kotlin writes the file with every field filled, the Rust app changes it as its page does, and
Kotlin reads it again. "No writer yet" means that nothing in the Rust app writes the file, so there is nothing to test.

**First: conversations, sync and the site**

| Store | What the test does |
| --- | --- |
| `ai/sessions/*.json` | **Done.** A turn said in it and its title changed: every earlier part is still there |
| `ai/images/*/` | **Done.** A second picture shown: the first stays |
| `ai/traces/*.jsonl` | **Done.** A run of the same day adds its line, and the others stay |
| `ai/predictions.json`, by a duel's end | **Done.** A duel ends and the chance given on it is scored, the others left |
| `sync/state.json`, `place.txt`, the synced folder | **Done**, as above |
| `sync/seen.json` | **Done**, in the sync that goes on over the switch |
| `site/site.json` | **Done.** The guide put up again on a stand-in for GitHub, to the repository Kotlin wrote down |
| `ai/guides/*.suggestions.json` | **Done.** A pass begun beside Kotlin's: its suggestion, answers and comments stay |
| `guide-art/*.zip` | Nothing: a pack is named by its content, so a new cover is a new file and none is written over |

**Second: what a deck has been taught**

| Store | What the test does |
| --- | --- |
| `ai/reports/*.json` | **Done.** A run ends with a report after Kotlin's |
| `ai/exams/*.json` and `*.sitting.json` | A sitting half answered goes on from its next question. No writer yet |
| `ai/courses/*/course.json` | **Done** for one pointed at another deck. Paused and gone on with waits for the study itself |
| `ai/courses/*/notes`, `pages`, `pace.txt` | **Done** for the day's count of pages, which goes on. A chapter read adds its page and its notes: not tried |
| `ai/replays/library.json` | **Done.** A replay added from its page, and one taken out with its words |
| `ai/seminars/*/*.json` | **Done.** Its sound written out: what was done in it, its clock and its duels stay. Neither app renames one |
| `ai/brain/*/` (Sleep) | **Done.** From a night Kotlin wrote down, the change it had kept put back and the other kept |
| `ai/brain/*/hypotheses.json` | **Done** for one judged again by the games there are. One more stated waits for a pattern to state it of |
| `ai/code/*/`, `admitted.json` | **Done.** A package written beside Kotlin's and refused here: Kotlin's records stay |
| `ai/brain/*/playbook-series.json` | A series ends and is added. No writer yet |

**Third: work under way**

| Store | What the test does |
| --- | --- |
| `ai/crews/*/log.jsonl`, `wrote.json` | **Done.** A write that waits is kept, and one taken back. A crew Kotlin was cut off in goes on, and its scout ends with a report |
| `ai/crewhistory/*/*.json` | A second crew ends beside the first. Thirty days after its end it is deleted with its log, and `ended-*.jsonl` beside it keeps a line of it (B814) |
| `ai/schedules.json`, `ai/run/confirmed.json` | **Done** for one turned off. One confirmed under Kotlin is not asked about again: not tried |
| `ai/run/routes-seen.json` | A new route is said once, and an old one not again |
| `ai/swarm/*/` but the journal | **Done.** A campaign goes on from its log with the unit that was at work queued again, and a draft held for the person is kept by them |
| `ai/remote/devices.json`, `mail-seq.txt` | A paired phone is still paired, and the next letter takes the next number. No writer of the number yet |
| `ai/evals/*.json` | A set run again stands beside the earlier run. No writer yet |
| `lab/kept.jsonl`, `log.jsonl` | A trial kept, after those there. No trial runs in the Rust app yet |
| `lounge/` | **Done.** A friend is known again by the token their browser kept, with the deck they left. A seat itself is held in memory alone, in both apps |
| `operator/` | **Done.** A call adds to the log, a message of Ai's nobody had read is unread still, and the next is numbered after it |

**Last: the duel, the Mapper and what is read from the network**

| Store | What the test does |
| --- | --- |
| `duel/replays/*.json`, `records/*.json` | **Done** for a replay, a note written in it. A duel that ends is counted beside Kotlin's |
| `duel/combos/*.json` | **Done.** A combo beside the first |
| `duel/coach/*.json` | A replay reviewed half way is gone on with |
| `duel/series/*.json`, `ladder.json`, `search/value-*.json` | A game more in each; the version in use stays the one in use. No writer yet for the ladder |
| `duel/lines.txt` | **Done.** A line made, the older ones still offered |
| `effects/mapper/*/starters.json`, `train/` | A round goes on from Kotlin's checkpoint; the network in use stays |
| `shootout/*/versus/`, `*.priors.json`, `*.ablation.json` | **Done** for the reading, a line of it turned off. A pair judged and a comparison run again are not |
| `deckversions/*/` | **Done.** An older list put back and saved is a version more, and the older one stays |
| `banlists/`, `field/latest.json` | A newer list fetched from a stand-in; the older days stay |
| `crashes/*.json` | A second crash of the same kind is counted with the first |

Not listed: pictures and downloads, which come back by themselves, and this device's locks and scripts. Many of these have a
test in Rust that writes and reads its own file. Those do not count here, because Kotlin has not read what they leave.
Nothing here opens an installer, Windows or a Mac: `rust-switch-trial.yml` does.

## Still open

- **Seven kinds of files that nothing in the Rust app reads**, the first table of [the list](STORES.md): locks, scripts and installers, the keys' old places, the course study's browser, and a deck saved as memory ran out. They stay in the
  folder and are kept or left out as said above.
- **Keys on Android.** The Rust app reads Kotlin's file on a desk, and on Android asks the Keystore for the same key by its name. No device has
  shown that an app installed over the old one is given it.
- **A real person's folder.** None has been through any of this ([kai's week](kais-week.md)).
