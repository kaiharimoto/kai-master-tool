# Settings, files, backups and sync

Paths are under `rust/crates/`. The formats people exchange are specified in `docs/formats/`; every store there is, in
`docs/release/STORES.md`; how two devices meet, in `docs/SYNC.md`.

**What it does.** Decks, the card pool and four settings documents live in one SQLite file. Everything else is a file in the data folder:
guides, duels, presentations, what Ai knows. A backup is all of it in one zip. Sync carries it between a person's devices through a place they
choose, each device writing only its own list.

## The files that matter

| File | What |
| --- | --- |
| `neue-core/src/stored/generated.rs` | The settings documents, field by field, with their defaults. (Its name is history: it is written by hand now) |
| `neue-core/src/stored/sanitise.rs` | What a value is brought back to when it is out of range |
| `neue-core/src/kotlinx.rs` | How a stored class is read and written: `kotlinx_class!`, `kotlinx_enum!` |
| `neue-core/src/sync/synced_prefs.rs` | Which settings travel |
| `neue-core/src/sync/sync.rs` (`rule`), `sync_merges.rs` | What becomes of a file two devices changed |
| `neue-core/src/backup/paths.rs` | What of the folder is this device's alone, and what may be put back |
| `neue-profile` | `DataRoot`: the only way to a file |
| `neue-store/src/schema.rs`, `decks.rs`, `prefs.rs`, `backup.rs`, `secrets.rs` | The database, its rows, the zip, the keys |
| `neue-pages/src/sync/` | A sync running: this device's side, the window's half, when it is due |
| `neue-pages/src/backups.rs`, `backups/whose.rs` | The dialog; whose a backup is, for what is known of its conversations |

## Add a setting

1. `neue-core/src/stored/generated.rs`, in `NeuePreferences` (or `AiPrefs` for Ai's own, and so on). The word in quotes is the stored name
   and is for good; the default is what everybody has who never chose:

   ```rust
   /// Whether Decks says how long ago each deck was saved.
   "deckAges" => pub deck_ages: bool = false,
   ```

2. `neue-core/src/sync/synced_prefs.rs`: the stored name in `SYNCED` when it is about the person, in `DEVICE` when it is about this machine
   (a size, a folder, a switch that opens a door). Ai's go in `AI_SYNCED` or `AI_DEVICE`. A field of a document inside another (`DuelPrefs`,
   which is `duel`) needs neither this step nor the next: the whole document is listed already.
3. `neue-core/src/ai/ai_settings.rs`: a line in `DESCRIBED`, in words Ai can act on; or the name in `INTERNAL`, when Ai must not set it.
   Whatever protects the person from Ai is internal.
4. A value with a range: `sanitise.rs`.
5. Its row on the page: [builder](builder.md#add-a-setting). A page's own switch may stand in the page's menu: Duel's are in `table_menu`,
   `pages/duel/bar.rs`. It is read by `app.settings().deck_ages` and changed by
   `app.update_settings(|s| s.deck_ages = on)`, which saves it.
6. `cargo test -p neue-core --test sync --test ai_tools`, then the
   [kept answers](../../CLAUDE.md#the-kept-answers): `stored-docs` (some nine hundred, each a sum), `stored-schema`, `sync-items`, and for one
   that Ai is told of, `ai-settings`; `settings-catalogue` once it has its row. `--test tools` of `neue-pages` moves by `get_settings`, which says them all.

## Add a file

1. Its reader and writer in `neue-core`, a class of `kotlinx_class!`. The reader tells "does not read" apart from "is empty".
2. Reached through `DataRoot` (`app.folder`), written whole. **Before writing, read what is there: when it does not read, say so and leave
   it.** `neue-pages/src/ai/stored.rs` has that step for Ai's files, `pages/duel/store.rs` for the duel's.
3. Where it lives decides where it goes. Inside `ai`, `custom-art`, `present`, `duel`, `world`, `shootout`, `deckversions` or `effects` it is
   synced and backed up. If it is this device's alone, say so in `backup/paths.rs`, and see that both ask it: `travels` in
   `neue-pages/src/sync/items.rs` and `travels` in `neue-store/src/backup.rs`. They differ on purpose: the duel in play, a course and a
   campaign's record are backed up and never synced. A folder of Ai's is spelt in small letters, digits and hyphens: `ai_private` takes no other
   to be one that travels. A name that travelled once and no longer does stays where it is, and is dropped from what was agreed before the plan is made
   (`Items::undone`), or it would be told as deleted. A new folder joins `FOLDERS` in
   `neue-pages/src/sync/items.rs` and in `neue-store/src/backup.rs`, or `DEVICE_FOLDERS`.
4. Two devices may change it at once. The newer file wins, unless `rule` in `sync/sync.rs` names a merge. A file that collects things over
   several days needs one, entry by entry, in `sync_merges.rs`. An older build joins it too, an object key by key and a list whole: so give a new
   collection as an object by id.
5. If it is kept for a deck, it goes when the deck does: `neue-core/src/ai/deck_learning.rs` for what Ai learned, `delete` in
   `neue-pages/src/library.rs` for the rest.
6. If a page holds it in memory, the page joins `neue-pages/src/kept_pages.rs`, or it writes the old one over what a sync brought.
7. A new kind of file is a row of `neue-store/tests/stores.txt` (never of `xtask/src/stores.txt`: that is the list of what Kotlin can write, which its own test reads until `app/` goes): `neue-store --test homes` backs
   one of each up, moves it and restores it. Then the page of stores is written anew from that list, and is red until it is:
   `NEUE_ANSWERS_WRITE=1 cargo test -p neue-pages --lib stores_page` (`docs/release/STORES.md`, never edited by hand).
8. A shape you change later leaves its old one in `fixtures/old/documents.json`, a line: what it is a test of, what reads it (a name in
   `neue-store/tests/old_data/mod.rs`), its text. `neue-store --test old_shapes` reads each.

## While the way back is open

From the switch until kai closes the way back (`docs/rust/R8.md`), the Kotlin app may still open what this one wrote. Each rule was tried with
Kotlin's own code:

- **A stored document may gain a field with a default, and nothing else changes**: no name, kind or meaning. The database's schema stays 4.
- **No feature that adds a field to the settings, webs, Prep or decks goes out while any Kotlin app still syncs with the library**: its next
  sync sends them back without the field, and it is lost on every device, with nobody saving. What a new feature makes is best kept in a file of
  its own.
- **These refuse a field they do not know, and gain none**: a brain's pins, archive and sleep record; the Companion's match; a review in a guide's
  notes; a lab's variant; a profile's outline; a guide's book, for Heavy Swarm; an effect's script, which takes a higher `vocab` instead.
- What holds it is Kotlin's own app opening what Rust wrote: the workflow `rust-switch-trial.yml`, and here `tools/rewrite/stores.sh`.

Why, and the whole table: *Where a new field is not passed over*, in `docs/rust/R8.md`.

## Add a column or a table

A new entry in `MIGRATIONS` and the same in `CREATE`, `VERSION` one higher (`neue-store/src/schema.rs`). Its tests prove that an upgraded file
and a new one are the same. No earlier build opens the file again, so it is rarely worth it. A document with a default is.

## What breaks when done wrong

Beside what [the first page](../../CLAUDE.md#stored-data-outlives-every-version) says of a field renamed, a file that does not read and a bare list:

- **A field an older device drops.** It reads and saves the whole document. What must survive that goes in a file of its own.
- **A new key inside a deck's `siding`.** An older app writes the whole of `siding` anew at any edit of a plan, and the key is gone on every
  device. No test holds this. Give what is new a key of its own in the deck's payload, beside `siding`: every version hands that on untouched.
- **A new setting that may be empty.** An empty one is not written, so it looks like one an older app never knew. Give it a value that means
  nothing chosen (`""`, `0`, `"none"`); `neue-core/tests/older_apps.rs` fails otherwise, and `fields_left_out.rs` where one is
  left out at its default (no `never`). The three there are (`MAY_BE_EMPTY` in
  `synced_prefs.rs`) are told apart by a neighbour that came with them.
- **A key in a synced place.** Keys go in `secrets/`, by `neue-store/src/secrets.rs`, which nothing else reads.

- **A place that goes away taken for one that has nothing.** A sync that cannot ask what two edits began from joins nothing and tries again: taken for
  gone, what one device took out would come back everywhere.
- **A damaged backup let in by halves.** What still reads of it is offered, with what does not named (`read_rest` in `neue-store/src/backup.rs`).
  Something that is safe only as a whole, as a campaign without its log or a study without its notes, is left out whole: a new store of that kind joins
  them in `whole_of`.
- **A conversation put back from another device's backup** says that it came from elsewhere before it is in its place, or what was read in it would pass for
  known here.
- **A file that a sync brings doing something.** It shows. What sets something going is kept in `ai/run/`, which stays here ([nights](nights.md)).

Its tests: `neue-core --test sync`; `neue-store --test old_shapes --test homes --test kotlin_backups --test secrets`;
`neue-host --test faults`; `neue-pages --test sync --test keeping`; the lanes that start `sync-`, `stored-`, `backup-`.
