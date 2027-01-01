# rust-work/r62-book: a guide begun by hand and carried on by Ai, and the other way round (1 January)

Asked with usability's `fbc98bd378` laid on this branch in a folder apart: its real dialog and Ai's real `reader_guide` on one guide, both ways.

- **Holds**: Ai reads a chapter written by hand and adds to it, its short words, sections with no title and a number of the person's own standing as they are. An outline
  that forgets the person's chapters keeps them at its end. A rewrite is refused over what was written since Ai read it, and where it leaves the person's words out without
  naming them. A chapter Ai only planned and the person wrote in is not filled over unread. What Ai is told to replace or take out is in the earlier versions.
- **Mended, B1682** (`guide_over.rs`): Ai's tool and a review's Undo left out every field a newer app wrote in the guide, which the person's own edits keep. None is lost today, since
  1.90.3 and both trees know the same fields; the first one added would have been, from every device, by one older device's Ai. A swarm refuses such a book whole, as before.
  **Every Kotlin app drops it as well**, by reading (Ai's tool and a review's Undo write `GuideBook.write` over a book read with `ignoreUnknownKeys`), and so does 1.90.3: until the
  last of them has gone from a person's devices, a new field of the guide may be lost by Ai's writing there, and a new kind of block may not.
- **Stays as a test**: `a_guide_begun_by_hand_is_carried_on_by_ai` (`neue-pages/tests/tools_guards.rs`) and `neue-core/tests/guide_over.rs`.

# rust-work/r62-book: the longest guide (1 January)

22 chapters, 411 blocks of every kind, 521 pages of a print, 373 marks, 900 suggestions in 52 passes. Release build, this container.

| | Desk | Phone |
| --- | ---: | ---: |
| Opened and drawn | 256 ms | 275 ms |
| A turn of the wheel, middle and worst | 7 and 16 ms | 3 and 12 ms |
| The same, marked up by its editor: before | 53 and 106 ms | not asked |
| and now | 18 and 31 ms | 6 and 20 ms |
| Memory, read to its end | 93 MB | 89 MB |
| HTML (11.4 MB), PDF (1.8 MB), slides (1.7 MB) made | 1.4, 0.9 and 1.1 s | 1.2, 0.9 and 1.0 s |

- **Mended, B1681**: each drawing asked some ten times where a guide's lost suggestions are, every one of them against every block, and measured the room under the last row though it
  was nowhere near. And **the person's note on a chapter's summary** (B1680) ("In this chapter") was in no file made with their marks, in Kotlin neither: now it is.
- **Cut**: nothing. Every phrase is in the page; in the prints all but those that run over a page's foot, which are there in two parts.
- **Left**: the page holds its three layouts whole, so a phone four times slower than this computer shows it after 5.5 s and then scrolls at 26 to 35 frames a second; a year's
  guide is the only one that long. Slides carry no marks though *Include my highlights and notes* is on: they are to be shown to others, but nothing says so.
- **How to ask again**: `cargo test --release -p neue-pages --test speed -- --ignored --nocapture long_guide`.

# rust-work/r62-book: my read commits laid on the joined tree (1 January)

On `8a6c809e28`, in their order. The tree had the two of B1639 already, and what stands there is mine, line for line.

- **One clash**, of `e7fe18c241` with the tree's own list of stores: both tests of `backup/paths.rs` stand, the rows of `ai/chapters/` and `ai/better/device.json` are
  one row now, `ai/brain/*/chapters.json`, and the switch lies under `ai/run/`. `docs/release/updates-plan.md` still names the two old places as a fault to come:
  with this it is mended, and release-prep/installs may say so there.
- **Waits for the answers and pictures, which are made once at the end**, and falls until then: lanes `ai-words`, `pdf`, `guide-drawings`, `sheet-pages`,
  `guide-export`, `guide-flow` and `guide-ink`; `neue-pages --test tools` (two conversations, the chapters' new place) and `--test reader_shots` (eighteen, the headings on
  the cover). `guide-export` also wants **three new questions** first: its last three cases in `git show 0ab84eaba5:fixtures/parity/guide-export.json` ("links as …"), each with
  `"expect":null`, then `--write --lane guide-export` before the others. That is why it says 41 and wants 44.
- **Asked**: format, clippy over the workspace, neue-core, neue-ai, neue-store and neue-runs whole, neue-pages whole (4,404 pass, those three fall), the kit's law and the five
  of neue-lanes. No test is gone but `a_book_whose_blocks_share_their_ids_is_read_to_its_end`, which the wider `a_guide_is_read_to_its_end_and_back_…` holds too.

# rust-work/r62-book: a guide's three forms, held against each other (from 31 December, NEXT.md)

Laid on the joined tree with the switch on it, `cbe68c121d`. One made-up book with every kind of block, chart and hard letter
(`fixtures/guide-forms/book.json`), all of whose 370 phrases are asked of the reader on a desk and a phone, of the page in three browsers at three widths,
and of the print and the slides in three readers of prints.

- **Mended, a commit each**: a hollow bar under 1.5 high, which a browser refused; a word longer than its line, which ran off the page or over the next
  column wherever names are marked; a letter and its accent written apart, printed as two; letters a print's font lacks, all copied as the first one.
- **Done, and to be shown to kai before they join**, each also so in the Kotlin app, with before and after in `rust-work-r62-book/`:
  B1618 `links-under-a-block.png`, a block's own links, which no file had; B1619 `headings-in-the-contents.png`, the headings over groups of chapters,
  missing from the contents on a phone's page and in the prints; B1620 `gap-before-a-bold-word.png`, a gap up to twice a space, since a browser set its
  letters closer than they were measured. What is not wanted is taken out by its one commit and the kept answers written again.
- **B1639, mended**: three blocks of one id anywhere in a guide, as "b1" in each chapter, and the reader was thrown back from the third to the
  second at every turn of the wheel. Each row of a block has a name of its own now (`rows.rs`), and of rows that still share one
  the reader keeps the nearest to where it stood (`page.rs`). It takes both: reviewer A found that a chapter called "Cover" or "Glossary", or two terms told
  apart by a mark only, threw the reader back with the first alone. Held by a wheel down and back at a desk and on a phone (`neue-pages/tests/reader.rs`). Tried on the week's commit `9212221541` with guides of 20, 40 and 64 different
  chapters: the wheel in small and large steps and back, flings, the contents, and a guide rewritten while it is read all hold; two alike chapters too.
  For after the switch: B1642, Page Up, Page Down, Home and End do nothing in the reader; B1643, it goes to the beginning if the chapter being read is taken out.
- **What goes by a block's id over the whole book**, by reading alone (as in Kotlin, no hurry; a row for `BUGS.md` once it has a number). Where two blocks have one
  id: a note, a highlight and ticks are kept once and stand at both; an open suggestion is shown at both, though it is applied to the right one, which it finds by
  chapter and section; a reference to a figure goes to the first in the reader and on a page, and to the last in a print. Right already: the contents (chapters and
  sections are made to differ), the person's own writing in the reader, and Ai's `replace_block`, which asks for the chapter and refuses two in one.
  *Where I was* goes by the row's name: with ids of their own it stays as a chapter is put in above; of several alike, it may come back to another of them. The root
  would be a writer that gives a repeated id a new one (`GuideBook::with_ids` leaves it), but the notes and suggestions kept by the old one would need to follow.
- **The headings of B1619 stand on the reader's own cover too**, whose eighteen pictures moved with them: the contents are one.
- **Left, alike in every form**: Japanese and emoji are boxes in a print, whose fonts have none; a deck list's captions go unsaid where the builder's
  groups have other names than the guide's roles; a letter with two accents stays as it came.
- **Green at the end**: neue-pages whole (4,365), neue-core whole, clippy, parity 407 lanes, coverage and stale; `rest_law` fell on a wait of `neue-store/src/ends.rs` that came with the tip.
- **How to ask again**: `tools/rust/guide_forms.py` says how at its top. Its Firefox and WebKit are not in the image; what is missing it says.

# rust-work/r62-book: one device switched and the other not (R8)

- **What it is.** `tools/rewrite/fortnight.sh` (`fortnight.py`, `rename_cut.c`), Kotlin's `FortnightDevice` and `neue-pages/src/sync/tests/fortnight.rs`.
  What is asked of every round is at the top of `fortnight.py`.
- **The counts** are in `docs/rust/R8.md`, "One device switched, the other not".
- **Not touched by B808's mend**: the person's taps, reports and sleep's archive, whose entries never change once written; and an edit to a playbook
  entry the other device merged away, which still lands on its successor only when it is the later (`SyncMergesTest`). Nor Sleep's own times: it gives a
  merged entry the latest of the times it had, and its undo goes by that very time, so an entry Sleep reworded with no later time is settled by the
  fuller copy, as before.

For `BUGS.md`:

| | What | Where | State |
| --- | --- | --- | --- |
| B807 | Two Kotlin apps that hold the same settings in another order (the same art choices made in another order on each) send them back and forth at every sync, without end. Nothing is lost. With a Rust app on either side it ends after one pass, so the switch ends it | `SyncedPrefs.kt`: `bytes` puts only the top keys in order, and what arrives equal is not taken in place of what is there | Left as it is, by the lead's word |
| B808 | What one device alone changed of an entry lost to the other's untouched copy where that had the later time, as one written by a clock that ran ahead has: a playbook's entry, a proof's standing, a suggestion's words, state and pass. A schedule's brief went to the longer writing of the two, and a prediction settled again to whoever merged. Seed 518 | `SyncMerges.kt`, `BookSuggestions.kt`; `sync_merges.rs`, `book_suggestions.rs` | Mended in both, `takesTheirs`: held by `SyncMergesTest` and three lanes. Kotlin's to go out before the last release |
| B809 | A cloud folder's copy of a device's list ("… (conflicted copy).json", "… 2.json") that stays empty or cut short stopped every sync for good | `neue-pages/src/sync/copies.rs` and `SyncCopies.kt`, a layer over the place, the engine untouched. After three tries or an hour of the same bytes sync goes on without it and says so once; it is never deleted, and only while a list it is a copy of is there, reads and is the one of the device it is named after. Both keep the same lines in `sync/copies.txt`, this device's alone. The first Rust mend knew only names in hex, as Rust makes them, and so no copy of a Kotlin device's list; Kotlin's own test found it | Mended in both |
| B850 | A file the Rust app had half written when it was ended ("x.json.writing-7-0") was taken by the Kotlin app's sync for one of the person's, after a way back, and sent to every device. Seed 912 with cuts | `neue-profile/src/lib.rs`, `write_as` | Mended: its name ends in `.tmp`, which Kotlin's sync passes over |

# rust-work/r62-book: the data's move in a power cut (R8)

- **What it is.** `tools/rewrite/power-cut.sh` (its reader of traces is `power_cut.py`), `neue-store/tests/power_cut.rs` (the steps, and what each disk must
  come to) and Kotlin's `PowerCutTest`. The counts are in `docs/rust/R8.md`, "A power cut, and a full disk".
- **How it is held to the truth.** The trace is played into a disk in memory, and what that ends with must be the real folder, byte for byte. With
  the mends taken out it finds 3,515 lost disks; with them none.
- **Mended**: `adopt::settled` (many files at once, every folder on the way), `names_settled` in `neue-profile` behind every write, name and
  removal, `put_in_place` waits for the bytes it names, and a kept copy with no sums is not taken for a whole one.
- **`rust-power-cut.yml` runs it, by hand only.** It has not run yet: the lead turns it on.

For `BUGS.md`:

| | What | Where | State |
| --- | --- | --- | --- |
| B800 | A cut in the seconds after the first start could leave the kept copy with its name and not its files, and no later start made another | `adopt.rs` | Mended |
| B801 | The name of the kept copy, and of what a way back set aside, was not waited for | `adopt.rs` | Mended |
| B802 | A picture, a seminar's sound or a course's pictures gathered in parts got their name before their bytes were on the disk; and no folder was waited for after a write | `neue-profile/src/lib.rs`, `put_in_place` | Mended |
| B803 | On the way back, what was agreed with sync since could stand beside the older library, or a removed journal be played into it, on a disk that keeps names in no order | `adopt.rs` | Mended |
| B804 | A kept copy whose `sums.txt` was gone was taken for whole by a later start, and never goes back | `adopt.rs`, `move_attacks.rs` | Mended |
| B805 | On a Mac, SQLite's own waiting stops at the drive's memory. `fullfsync` is on now; read, not tried | `neue-store/src/lib.rs` | Mended |
| B806 | The Mac update script gave the new app its name with nothing waited for, and between its two `mv`s there is no app under that name | `mac_install.rs`, `MacInstall.kt` | Mended in Rust (`sync` before and after, held by `neue-operator/tests/mac_script.rs`; the lane takes our lines out, `as_kotlin_writes`). The moment between the `mv`s stays, both apps beside it. Open in Kotlin, by the lead's word |

# rust-work/r62-book: Ai in the Lounge's rooms (L5)

- **Where it lives.** `neue-pages/src/lounge/speaker.rs`: the sessions (a seat's, the room's conversation, one player's own), each
  on a model of its own through the duel's `Connect`, waited for on threads of their own. `lounge/host/ai.rs`: the host's half of
  `LoungeHost.kt`: when a seat is cued, its calls made on the table one at a time, the conversations, and the day's tokens
  (`lounge/ai-spend.json`). The core's `room_ai`, `lounge_talk` and `MatchTable` are used as they were.
- **What people see.** The lobby's row and switch, *Ai sits here* and its deck, how hard it thinks, *Stand Ai up*; the room's
  conversation in the duel's log, with *Everyone* or *Just me* in the bar and in a friend's browser; *Ai at the tables* in the
  settings. And *Read …'s game* in a match's bar, which opens that player's conversation in the panel.
- **Held by** `tests/lounge_ai.rs` (made-up models whose every request is read: `tests/common/players.rs`), and by presses in
  `tests/lounge_desk.rs` and `tests/duel_match.rs`.
- **Differences from Kotlin.** Tokens are counted as each request is answered. A room Ai is let into no more ends what it was
  doing there at once. Whoever leaves their seat while their own question is answered is shown no more by its eyes. Ai against Ai's
  next game waits the ten seconds a game's end stands (B211).
- **Never tried**: a real model at a room's table, and Ai's seat in a real browser (`LoungeBrowserHarness`).

# rust-work/r62-book: Ai's own code (`code_propose`, `code_run`, `code_admit`, `code_apply`)

- **Where it lives.** `neue-pages/src/tools/code/`: `library.rs` (versions, the admissions by hash, a run) and `mod.rs` (the four
  tools, the sandbox that reads cards and decks alone, `lib/deck/` in the worlds, an agent package's role). It stands in place of the
  base's own `tools/code.rs`, which puts no target yet; the critic is the base's (`neue_core::ai::helping::Models`).
- **Its answers** are Kotlin's: `CodeToolScenes.kt` writes `fixtures/tools/code.json`, `ais_own_code` asks them again.
  `tools/code/tests.rs` is `CodeLibraryTest.kt`'s part.
- **Shootout** sorts its opening hands by a classifier let in here ("Also by Ai's code").
- **A number proves something only where it was checked** (`Admit.vouches`, `CodeTools.vouchesHere`; both apps): the package's own
  example answered a number that a test holds to the app's maths. Otherwise `code_run` answers with no proof line and says so,
  its older numbers go stale as they are next asked after, and one that prints such a line itself is refused. Still open: one that
  vouches does so for its answer to other arguments too, and for other numbers in its lines.
- **A package out of use** takes its numbers with it: at a new version, and as a crew's write to the library is undone. Where a file
  of the library is there and does not read, they are left as they are.
- **Waits for its callers.** The guide's recheck (`recheckGuide`, `AiTuning.kt:203`) and a series' own prior
  (`PlaybookSeries.kt:79`) are not in Rust yet; the panel runs Ai with no tools, so these four are reached through the host only;
  and `agent_role` has nobody that starts a crew with it.
- **For BUGS.md**, two rows and a remark:
  - A package of Ai's code whose example arguments are not JSON passed two gates it was never held to. The run with them failed, so
    it answered nothing: "checked a second way" read that as "its answer is not a number", and "its output decodes" asks nothing of
    an instrument or an evaluator that answers nothing. **Seen**: one that says 39.4% where the truth is 33.8% (six cards
    counted for five) was refused with `{}` and went past every gate with `five cards`; only the critic was left. Where:
    `ai/code/Admission.kt:106`. **Mended in both**, a gate of its own ("its example runs"): an example that is not JSON, that main
    throws at or that never ends refuses the package, with why. One let in before on "its answer is not a number" is let in no
    longer until `code_admit` judges it again, unless its kind's shape was checked; where it is refused then, its numbers go stale.
  - What a classifier's answer is kept under is the name written inside its file, not the one it is in use by. A file whose two names
    differ, as one arrived by sync may, writes over another classifier's reading. Found by reading. Open in both. Where:
    `neue/ai/AiCodeTools.kt:188`.
- **Differences from Kotlin.** A records' file that cannot be read is never written over. The Mapper's small files are asked for
  once, not three times.

# rust-work/r62-book: R7.5, Gameplay Mapper, the effects and training

In hand. One commit a piece, in the order of `docs/harness/briefs/r75.md`; what R7.3e left is below it.

- **Done.** The files, each held by one Kotlin wrote (lane `duel-stores`): `duel/ladder.json` by `ladder::decode`,
  `duel/puzzles/*.json` by `map_puzzle::decode`, and in `effects/mapper/<deck>/` the library by `board_library::decode`, the run
  by `mapper::decode_run`, the starter table by `mapper_files::decode_starters`, the presets by `mapper_files::decode_presets`
  and the suite by `stress_suite::decode`: as `xtask/src/stores.txt` now names them. A kept
  line made again (lane `mapper-replay`). The holder, `neue-pages/src/mapper/`: every run of `Mappers.kt` on a thread of its own.
- **The page**, `neue-pages/src/pages/mapper/`: the library at its densities and as a map, the weights, the board and the
  starters, held to 14 of the studio's pictures (`fixtures/ui/mapper/`, whose `effects/` are the studio's own scripts compiled).
- **The other tabs and the dialogs**: Stress, Puzzles (`mapper/puzzles.rs`, *Save as puzzle* in the duel's Table menu),
  "Compare with…", "Search the ratios" and simulated series (`mapper/series.rs`), which Siding's "Play them out" uses too.
  28 pictures now (`stress/` and `puzzles/` beside `effects/` are what the studio made for them).
- **A kept line** opens on the duel's page as an unsaved replay, and *Teach Ai* keeps one that still plays, with its proof.
- **The Effects app** (`Alt 8`, `pages/effects/`, holder `effects/`) is a window of World's desktop: `pages/effects/mod.rs`'s
  `Program`, which `pages/world` holds and hands its presses and its typing. The library, the open deck's cards to write with the cost, a
  warning accepted or taken back, "Effect as code" beside a card in the builder and the duel, and in the card opened large, which the
  shell now draws over every page. Every ask says it is R7.8's.
  Its files' readers: `effects/asked.json` and `played.json` by `Shelf::read`, `effects/<card>.review.json` by
  `FxReview::decode`, `effects/goldfish/<deck>.json` by `GoldfishDoc::read`, `duel/combos/<deck>.json` by `ComboBook::read`.
- **The goldfish** (`effects/goldfish.rs`, `pages/effects/{goldfish,target}.rs`): boards made and edited, a run with its Stop, a
  number's hands, kept results, a hand as a replay. 9 pictures in `fixtures/ui/effects/` (`library/` and `scripts/` are the
  studio's own scripts compiled); slow in a debug build, so run `effects_shots` with `--release`.
- **Training** (`pages/mapper/training.rs`, holder `mapper/training.rs`): the switch, the Python, the machine, a round paused,
  gone on with and judged. The process and the network are `neue-prior`'s (`Desk`), which `neue-app` hands in by `train_over` and
  closes as it goes; the core, the pages, the lanes and Android do not see it, and `cargo xtask deps` holds that. `tract` runs the
  trainer's graph within a thousandth of ONNX Runtime (`tests/tiny.rs`), so `ort` was not needed. A whole round with a real
  Python: `NEUE_TRAINER_PYTHON=<python> cargo test --release -p neue-prior --test whole -- --nocapture`.
- **Held to Kotlin's source**: `neue-lanes/tests/mapper_pins.rs` (1,077 lines of the 21 files outside `:core`) and
  `duel_words.rs`, which now reads every sentence of this slice too.
- **Next.** Nothing of the slice: it is with its reviewer. The round trip of every store
  through the app itself (R8) is done: `tools/rewrite/stores.sh`, and what came of it in `docs/release/DATA.md`. After it: Ai's
  own code (`code_*`), then R6.7e's lab and exams beside `hunt/duel`'s.
- **Checks.** `mapper_runs` for the holder, `mapper`, `mapper_tabs`, `training` and `mapper_shots` for the page; `effects`,
  `goldfish` and `effects_shots` for the Effects app; both lanes with their wrong ports; coverage and stale.
- **Decisions.** A library that changed on disk while a run went on is put together with the run's, and one that stopped
  reading is left; presets, sets and the goldfish's file are changed as they are on disk at that moment, and left when they do not read. Playing every line again can be stopped,
  which Kotlin's cannot. The card pool is shared with the threads that search, no longer copied, and an effects kit reads a card
  when it is first asked for.

## R7.5: Gameplay Mapper, the effects, the goldfish and the training

*(The record for `docs/rust/R7.md`, in the lead's hands from here.)*

- **The holder** runs each of Kotlin's runs on a thread of its own, stopped within a second and said when it dies. A library only
  grows: one that changed on disk while a run went on is put together with the run's.
- **The pages**: the Mapper's five tabs, its dialogs, the Effects app and the goldfish, held to 40 of the studio's pictures. 1,077 lines of 21 Kotlin files outside `:core` are pinned.
- **Training** runs the person's own Python, off until they turn it on. `tract` runs the graph on the processor, 1.4 ms an
  answer here. One whole round with PyTorch: mapped, trained, exported, judged, and four whole maps with the same boards in
  the network's order as in the hand-written one.
- **The search at the table** is held to what its seat has seen: with other cards in the person's hand and Deck it makes the same
  moves, on six deals.
- **Differences from Kotlin.** A file that does not read is left and said, never written over; since B430 Kotlin does so for the
  presets, the suite and the goldfish too, and ours is as Kotlin's there. Playing every line again can be stopped. A round's name while it runs is the round being run.
- **Small mistakes**: 8,283 planted in 21 files; one in three of those that change more than words was tried on the tests of its
  own file, 2,153 of them. 816 got past at the last count (947 and 207 never reached before the tests they showed the need of,
  715 and 101 after). Most of what is left is a style, a default, a number of the page's layout, or the words of a fault.
  One was a fault of ours: a series that was stopped played its match on to the end. It ends between two moves now.
- **Left out.** Everything Ai does here (R7.8): writing an effect, `mapper_*` and `train_*`. A combo's "Write its cards" (R7.3d).
- **Found as the Effects app moved into its window**: a window as large as the desktop has a line round it that ours cut off,
  over the page's bar and the taskbar. The desktop is no longer clipped, as Kotlin's is not.
- **Mended in R7.3e's search**: turned off just as a move of its came, it ended with nothing made, and that was taken to say
  there is nothing to make on this table, so turned on again it never took its turn. A test that failed in three runs of ten
  showed it.
- **Long lists** (reviewer A): the library of effects, a run's hands and the starter table are laid out only where they are in
  view (`pages/rows.rs`), each row measured once and kept; up to 40 rows a list is whole. What they say is counted once for the
  files, the library, the pool and the deck (`Effects::today`, `Mappers::starters`). `tests/long_lists.rs` holds every row to
  its place. The first layout after a reading still measures every row.
- **Small things with it**: a folder of effects that cannot be looked into is said; a reading that died is not begun again by
  itself; Python is looked for again as the Training tab is opened.
- **Every core but one** (`map_work.rs`'s `Crew`): the Mapper's runs, a round of training and its gate are spread as Kotlin's
  are, and come to the same answers with any number of workers (`neue-core/tests/workers.rs`, `training.rs`). 200 hands at
  20,000 moves, in release on four cores: 41 s with one worker, 11 s with four.
- **A goldfish's result** was on show a moment before its run was over, and slid from where it was brought when the page was
  drawn between the two; both change at once now.
- **For whoever sits Ai at the table (R7.8)**: Kotlin's `SearchSeat.stop()` has no caller. What should call it is the page left,
  a replay or another duel opened, and the app closing; here the search is let go of at each.

# rust-work/r62-book: R7.3e, the duel page past the table

Replays, records, Solve this turn, the misplay finder, a duel on two devices and the app's own player at the table. All six are
in, each a commit of its own, with the fixtures and the tests of each.

- **Where it lives.** `neue-pages/src/pages/duel/`: `replays`, `replay_bar`, `library`, `charts`, `records`, `solve`,
  `reviews`, `lessons`, `net`, `online`, `search_seat`, `seat_dialog`, `setup`; `effects.rs`, `work.rs` and `playbooks.rs`
  beside the pages; the socket in `neue-net/src/table.rs`, handed in by each app (`table_over`).
- **Lanes.** `search-versions`, `search-words`, `table-cue`. What is Kotlin's outside `:core` is pinned in
  `neue-lanes/tests/duel_pins.rs`, and every sentence in `neue-lanes/tests/duel_words.rs`.
- **Tests.** `duel_replays`, `duel_records`, `duel_solve`, `duel_review`, `duel_net` (two apps over a real socket),
  `duel_link` (each message read by hand), `duel_search`, `duel_setup`, `duel_eyes`, `duel_shots`.
- **Where R7.3d joins.** `search_seat::ask_the_person` is the one place a choice of the person's inside a search's move is
  asked, and `seat_dialog::combos` the block of "Ai and combos" that is its own. The dice are set aside in the shots
  (`resting_dice` in `tests/common/decks.rs`).
- **Left for later.** Ai itself at the table and its face (R7.8), the playbook's lines as a move order (W.5d), the ladder's
  own runs (R7.8), series (R7.5), and a script whose source changed since it was compiled, which plays nothing (R7.6).
- **Not run here.** `neue-android` is not compiled on this machine: its `shell.rs` hands in the network, so CI has to.

## R7.3e: replays, records, the review, two devices and the search at the table

*(The record for `docs/rust/R7.md`, in the lead's hands from here.)*

A cloud worker ported what the duel page has beside its table: the library of replays, the kept results, Solve this turn, the
misplay finder and its lessons, a duel on two devices, and the app's own search in Ai's seat.

- **The lanes**: `table-cue` 163 cases, `search-versions` and `search-words`, each wrong port caught. 19 Kotlin files outside
  `:core` are pinned in `duel_pins.rs`. `duel_words.rs` holds every sentence of the slice to Kotlin's, but for 37 of our own.
- **What a seat has not seen is never named**: `duel_eyes.rs` holds the replay's bar, the library, a review's words, a solved
  line, the guest's table and the search's note to it.
- **Two devices** are two apps over a real socket (`duel_net.rs`), and one app with the other end of its link in the test's
  hands (`duel_link.rs`), so each message is read as it is sent.
- **Pictures**: 27 of the studio's, on the desk, in Dark and on a phone.
- **Small mistakes**: 2,911 planted in 16 files, 2,777 of which build. 609 got past the tests at the last count, some 70 of
  them words that `duel_words.rs` now holds. The tests written after it close about 60 more, and it was not counted again.
  What is left is mostly guarded twice, a style, a default, or the words of a fault nobody sees.
- **Differences from Kotlin.** Leaving the page stops the search and a review, where Kotlin's go on. Solving is refused for a
  seat the eyes do not see. A file that does not read is left and said, never written over. A replay open stands before the
  guest's table. One review a replay, dated by the zone of the device.
- **Mended after the first reading**: a move the search thought out was made on another table with a log as long. The table
  is now told by `Duels::turn()`, for the move and for what is not cued again. Kotlin compares the cursor alone
  (`SearchSeat.kt:94`, `:112`). The turn moves with a replay too, so a search that made no move thinks once more after one
  was looked at.
- **Left for later**: a choice of the person's inside a search's move (the Shortcut window), the deck Ai named as the other
  seat's (`duel_opponent`), its own deck's checked lines at the table (W.5d), Ai itself there (R7.8), series (R7.5), and a
  script whose source changed since it was compiled (R7.6).

# rust-work/r62-book: old crews cleared (B814, D7)

- **Where.** `neue-core/src/ai/crew/crew_clearing.rs` judges and holds no file; `neue-ai/src/crews/clearing.rs` is the only one that deletes;
  `Runs::launch` begins it, in the switched app alone. Tests: `neue-core/tests/crew_clearing.rs` (each thing that keeps a crew),
  `neue-ai/tests/crew_clearing.rs` (two hundred crews byte for byte, the app ended at every step), one in the sync's tests and one of *desk_runs*.
- **Smaller choices.** When a write was decided is not in its record, so the record's own time on the disk is taken: every Keep and Undo writes it.
  A task that stopped and could still be taken up again keeps its crew for good.
- **Heavy Swarm, by the unit** (critic A and hunt/ai). A unit's crew never says that its run is over, and what it wrote is a draft in its campaign's
  folder. So its campaign's log says when it ended (or that the campaign was stopped), and every draft of its must be kept, undone or refused, thirty
  days ago or more by the draft's file and the journal. An open, waiting or held draft, one that is gone, and any record of the campaign that does not
  read keep it. A campaign that runs for months has its ended units cleared all the same. A unit started by hand has no line in a log, and stays.
- **One conversation is judged whole.**
  The last crew of a conversation goes only with all before it, or an earlier one would be taken for it. One log that does not read keeps the
  whole conversation.
- **A clock that jumped clears nothing**: a look may clear only when the last was one to fourteen days before.
- **A phone** keeps no logs: its histories go by sync. A history that comes back from a device that had not heard goes at the next look.
- *desk_digest* reaches back seven days at most, so nothing it tells of can have been cleared.
- **Left alone, on the safe side** (hunt/ai): a unit started by hand stays for good, since no campaign tells of it, and so does one a Stop cut off
  with its draft still open.

# rust-work/r62-book: a way back and the first sync after it

- **Lost by the engine of `f369eedd5`, in both apps.** A device put back by *Before this Neue*, where one more thing is written in a list before
  its first sync, takes its own newer list in the store for where it stood (`GuideHistory.resume`). What the put-back file lacks then goes out as
  taken out: games, Ai's memory, chapters of a guide. Seeds 950, 951 and 960 of the pair undo, each 1 wrong; with that step off, each 0.
  `a972fd842` (the joined work) still does it: 7 of 10 seeds of undo (912, 950, 951, 960, 985, 990, 991; not 980 to 982). The other four pairs: 100 meetings each, 0 wrong.
- `tools/rewrite/fortnight.py` now writes in every list between the way back and the first sync, so every seed of undo asks for it.

# rust-work/r62-book: the open rows of BUGS.md against the code (begun, for the lead's next base)

- 257 open rows are nobody's. 89 of them have a mend in some branch's commits, so those are read on the next base.
- Of the other 168, 54 cite code that has not changed since the row was written; Rust's half of "Open in both" is still to be looked at.
- Read so far, in Kotlin as it stands here. Mended without the row saying so: B1 (settings, webs and Prep: `data/Unread.kt`, `PreferencesRepository`'s
  `held`; B102's kind of file is apart) and B659, which is B627 written twice (`cb12d7ae9`). B655 and B628 are one fault too.
  Still open as told: B9, B109, B112, B113, B141, B214, B221, B682, B683.

# rust-work/r62-book: the rows Kotlin had alone (nine mended; B117 is left)

- Mended with a test each: B141, B133, B138, B125, B76 (`5acae481f`); B164, B180, B860, B881 (`c181a05dc`). Rust changed for B76 (it draws the
  diagram too) and B180. No page is drawn anew by any of them.
- **Not seen here**: the browser page's half of B860 (`GuestApp.kt`) is not compiled on this machine, whose packages have none for the browser. CI's
  `web` job compiles it. What decides is `SeatAway`, tested in `:core`.
- **B117** is left: it changes the sync files of the release under way, and wants a fortnight run after.
- Two wrong ports of `guide-ink` (what a clip holds when it moves) are let through by it, with this work or without: no
  case here touches a clip. By reading, not run: `5565cba90` gave the painters a way past the code they spoil.

# rust-work/r62-book: B901's seven plays (for r710a, as ignored tests)

Two devices, `two` and `both` of `sync_apart.rs`: three contents, each settled on both; then, unseen, the desk's change at 5000 and the
tablet's at 6000; then settled, whichever syncs first. All right at `bef986f82`, all wrong at `b201689ab`. No seeds: they are these steps.

```rust
fn r62_the_later_of_two_stands_though_it_was_so_before() {
    let mut wrong = Vec::new();
    let mut ask = |what: &str, path: &str, was: [&str; 3], desk_says: &str, tablet_says: &str, want: &str| {
        for tablet_first in [false, true] {
            let (desk, tablet) = two(path, was[0]);
            for next in &was[1..] {
                desk.now.set(desk.now.get() + 100);
                desk.put(path, Some(next));
                settled(&[&desk, &tablet]);
            }
            both(&desk, &tablet, path, Some(desk_says), Some(tablet_says));
            carried(&[&desk, &tablet]);
            if tablet_first {
                tablet.sync().expect("a sync");
            }
            settled(&[&desk, &tablet]);
            let held = desk.holds(path).expect("there");
            if held != want {
                wrong.push(format!("{what}, tablet first {tablet_first}: {held}, not {want}"));
            }
        }
    };
    let k = |k: u8| format!(r#"{{"k":{k}}}"#);
    ask("a setting", SETTINGS, [&k(0), &k(1), &k(2)], &k(3), &k(1), &k(1));
    let d = |k: u8| format!(r#"{{"duel":{{"k":{k}}}}}"#);
    ask("one level down", SETTINGS, [&d(0), &d(1), &d(2)], &d(3), &d(1), &d(1));
    let l = |k: &str| format!(r#"{{"covers":[{k}]}}"#);
    ask("a list with no ids", SETTINGS, [&l("1"), &l("1,2"), &l("1,2,3")], &l("4"), &l("1,2"), &l("1,2"));
    let g = |k: u8| format!(r#"{{"games":[{{"id":"a","k":{k}}},{{"id":"b"}}]}}"#);
    ask("a game's score", PREP, [&g(0), &g(1), &g(2)], &g(3), &g(1), &g(1));
    let gone = r#"{"games":[{"id":"b"}]}"#;
    ask("a game taken out there, put right here", PREP, [&g(0), &g(1), &g(2)], gone, &g(1), &g(1));
    ask("a game put right there, taken out here", PREP, [&g(0), &g(1), &g(2)], &g(1), gone, &g(1));
    let w = |k: u8| format!(r#"{{"webs":[{{"id":"a","name":"n","decks":[{{"id":"d","share":{k}}}]}}]}}"#);
    ask("a web's share", "prefs/webs.json", [&w(0), &w(1), &w(2)], &w(3), &w(1), &w(1));
    assert!(wrong.is_empty(), "{wrong:#?}");
}
```

# rust-work/r62-book: the engine that ships (`bef986f82`) against 1.3.6's

- 1.3.6's engine is the Rust port's at `1eed51af7`: Kotlin's sync files there are the tag's, but for `WebDavStore.kt`. The same random plays
  on both: two and three devices, three things in one document, 2 to 7 steps unseen (changes, syncs, carrying), 2,000 plays each.
  "Right" is what was last said of each thing by the clock.

| | 1.3.6 right | ships right | right before, wrong now | wrong before, right now |
|---|---|---|---|---|
| Settings, 2 / 3 devices | 1825 / 1798 | 1860 / 1813 | 14 / 16 | 49 / 31 |
| Prep, 2 / 3 | 1348 / 1152 | 1809 / 1747 | 68 / 62 | 529 / 657 |
| `MEMORY.md`, 2 / 3 | 1945 / 1953 | 1957 / 1962 | 5 / 3 | 17 / 12 |

  Prep's are mostly (106 of 130) an edit that beats a later deletion, as is meant. Counted by the thing over all plays, one that is there with
  1.3.6 alone, and with this engine alone: Prep 37 and 521, settings 12 and 25, memory 11 and 15.
  With the tablet's clock 200 ms slow, 700 plays each: the same picture. No play was unsettled or ended apart.
- **Worse than 1.3.6, first**: a thing taken out and seen so by both, then put back just as it was on one device while the other, unseen,
  changes something else, is always lost. 1.3.6 kept it where that device was the later (and dropped the other's change). So for a line of
  memory, a game by its id and a key of the settings. Cause: `beginning` lays in all that any shared ancestor held, so what came back reads
  as never touched, and the other's lack of it as a deletion.
- **Worse than 1.3.6, second**: `k` changed on the desk and sent; the tablet sends another change, then sets `k` later still and has not
  sent it as the desk syncs first. The desk's merge is stamped with the time it was made, later than the tablet's change, and the desk's
  `k` stands. Where the tablet syncs first it is right.
- These two are B1006 and B1007.
- **An older app beside this one, whole files and cuts**: two devices, each with either engine, 300 plays for each pair of a deck, a file
  that is one thing (`SOUL.md`), settings, Prep and memory, with syncs cut off and without: 12,000. Nothing written is gone in a mixed pair, or with
  ours on both, that two of 1.3.6 kept. Every version of a deck and of a whole file is there with ours on both (300 of 300, in the file, a copy or put
  aside); with two of 1.3.6 a deck's was gone in 18 of 300 and a whole file's in 171, and with one of each in 18 and in 91 or 101.
- Not played: a deck deleted, the playbook, the ledger and Shootout, three devices of two versions.

# rust-work/r62-book: B117, two versions of the app beside each other (Rust alone)

- They settled already: the shelf (`sync/shelf.rs`) keeps a newer app's document whole and it stands until changed here.
- **An edit here** now goes out with what this version does not know of it still in it: `Items::carried` compares three things, what came,
  what this device made of it (kept on the shelf too now, by its hash) and what is here. Without that last text, on a shelf of before,
  it is as it was: this device's own goes out.
- **Brought up to date**, `known_now` reads each such document again: a setting this app has just come to know is what the newer app set, not its
  first word for it. If the person changes that very setting before the first sync after the update, the newer app's stands.
- Not played: two real builds of two versions beside each other (`two_years.py` on `rust-work/r710a-sync`).

# rust-work/r62-book: what an older app leaves out (over r710a's `Items::known`)

- **No new machinery for decks and empty fields, but a rule each, held by `neue-core/tests/older_apps.rs`**: a new field of the settings or a web
  is never an `Option`; a thing of a list has an id; a new thing of a deck has a key of its own in the payload, which Kotlin hands on
  untouched; a new choice goes into the settings and not into `prefs/format.json`. Not held: a new key inside a deck's `siding`.
- **Plays** (`sync/tests/stripped.rs`): two devices of this version beside one that strips. Where both have heard of a change before the older
  app sends the document back, 300 plays, five fields it does not know: nothing wrong. Without `known`, 4 of the 5 are lost.
  In any order at all, 300 plays: every one comes to rest. There a field is still lost where the older app strips it before the other
  has looked (r710a's hole).
- Reviewer C's list: played are 1, 2, 5 (one deleted, moved, or edited there), 7 (none here), 8, 9 (more than one trip through the older app) and 10.
  3 does not arise, since no version is asked for. 4 and 14: no such field. 6: `three_versions.rs` (one within `duel`).
  11, 12 but for decks, and 13 are not played.
- **B1088, mended in both**: a setting that may be empty, cleared on one device, is cleared on the other. `SyncedPrefs.MAY_BE_EMPTY` names each with a
  neighbour that every app that knows it writes always: the neighbour there and the setting not is cleared, neither there is an older app.
  Rust fills in what an older app left out before it applies, the neighbour too, so there the three are looked at first
  (`with_unknown`); without that the random plays lose Material (seen). They follow `look` now, with an older app that knows no look.

# rust-work/r62-book: random inputs once there is no Kotlin, and B1096 to B1098

- **Two of the four rules stood already** in `neue-lanes/tests/hurt/main.rs`: no panic, and a time and a size, over every lane. `hurt/again.rs` has the
  other two, over 120 readers of `neue-core`: what is written of what was read reads as the same, and the unknown fields each keeps are named.
- **A new reader**: `every_reader_that_writes_is_here` finds a file with a public `read`/`decode`/`parse` of a text and a `write`/`encode`/`text`/`line`
  that gives one. It gets a line in `READERS`, with the lanes that hold samples of its own (`which_lanes`, ignored, says them), or in `NO_PAIR`.
- `KNOWN` has what is found and stays: a number no document can hold (B1097). `SETTLES` has three readers whose own words change once and
  then stand, on words the app never made.
- **The long share** (`for_long`) is the lanes that read what comes from outside, and every reader. The other lanes at 2,000 each were looked at
  one by one: what they said was the app's own numbers made bad (a card's name of 100,000 letters, a window without an end, a runner that
  feeds a text five letters at a time). Two are not that: B1153 and B1154, mended (`neue-core/tests/damaged_duel.rs`).
- **B1097**: `KeptNumbers` at the agent loop and at the server the command-line apps ask. A document of our own is not changed.
- **B1098**: ten kinds of document. Those whose text cannot fail (whole numbers, words, switches) still answer with a text alone, and stand in
  `EMPTY_TEXTS` with why (`hurt/again.rs`): a new place that takes a failed text for an empty one fails there.
- **A conversation that could not be saved** is said by its name, in both apps: `UnkeptConversationTest` (Kotlin), `ai_panel.rs` and
  `talks.rs` (Rust: the note, the waking, once until one is kept again).

# rust-work/r62-book: the referee's and the players' mends, for the day after the switch

- **In crates here since 30 December**, the first twenty-two commits after the last *Begin again from the lead's line*, and as patches on that line in
  [referee/](referee/README.md) with the order of the day. What they change is what they changed before; only one lint moved, from patch 19 to 14, so
  that each commit is clean by itself.

# rust-work/r62-book: a Field Spell over one's own (B1192), in both apps

- **The seam**: a person's line is read with `any_copy` false, and `combos::plan` with it true. So `With::over` (`over` in Kotlin) is asked for by
  the press, the drop, a person's line, a combo and Ai's `duel_act`, and by nobody else; `Playing::over` false is the road of the search
  (`SearchSeat`), a match, the puzzles, a World and Ai's list of moves.
- **No lane holds the new way**: no kept case puts a Field Spell over one's own, so Kotlin's exporter moved no fixture. The twins do
  (`field_over.rs`, `DuelFieldOverTest`), and `duel_corners.rs` through the window.
- After the switch patch 16 of [referee/](referee/README.md) gives it to the app's players too.

# rust-work/r62-book: a direct attack as it is made (B1076, B1077), in both apps

- **B1077**: `DuelBattle.arrow` says whose arrow stands: the attack declared last, until life points are lost or a monster goes by battle, or the phase
  ends. What an effect takes (an entry with its tag) is no battle. Any loss counts, not only the printed one, since a person deals a raised ATK by hand:
  so a cost of life points paid by hand in answer takes the arrow away too early; the log still has the attack.
- **A guest has no log**: its arrow is kept beside the table as each one comes (`OpenDeck.attack`, `Net::attack`; `arrow_sent`), so nothing new is sent.
  What follows from that, read by hunt/duel: taking the damage back does not bring a guest's arrow back, and an effect's damage takes it away. One who
  comes back in the middle of a turn is shown none until the next attack.
- **B1076**: `DuelLayout.dropWords` places the words of every drop, not of this one alone: over the spot, whole between the rails, and where the card or
  the hand would cover them the nearest clear place (`ClearOf`, as the opening roll's words).
  Left: "On top of" a monster with a very long name, on a short window at 200 % or a phone lying down, finds no clear place and is read over the card.
- **Pictures**: none of the kept ones moves (`duel_shots`): none has a card carried, nor a battle applied. Eight sizes were drawn with one carried and looked at.
- **For `BUGS.md`** (the rows are on `hunt/duel`): B1076 and B1077 mended in both. Held by `DropWordsTest`, `DuelBattleTest`, `DuelLayoutTest`;
  `duel_corners.rs`, `battle_arrow.rs`; the lanes `duel-log` and `duel-layout`, whose answers were written anew.

# rust-work/r62-book: a power cut inside a batch (B1239)

- **What it is.** `tools/rewrite/power-cut-batch.sh <empty folder in /dev/shm>` (`power_cut_batch.py`, over `fortnight.sh --build`), and `backup` and
  `restore` for both twins of the fortnight's device. A first sync received, a later one and a restore, in either app, under strace; on each disk the
  app is started, looked at, synced again, and then the other device is. `power_cut.py` has new kinds `mixed-n` (any order), and `--after`, `--most`,
  `--mixed`, `--seed`. The old `power-cut.sh` ends as before with it.
- **Run over `rust-work/r67c` (27b351bee1)**, some of the disks taken by chance (seed 7 unless said). "In order" is a disk that keeps the order
  names were given in (ext4, NTFS, APFS); "any order" is one that does not (f2fs, btrfs).

| | Disks | In order | Any order |
| --- | --- | --- | --- |
| Rust, first | 500 of 7,425 | well | well |
| Rust, again | 500 of 4,737 | well | 15 of 349: decks deleted on the other device (1) |
| Rust, restore | 500 of 5,301 | well | well |
| Kotlin, first (seed 4) | 110 of 10,174 | 20 of 37: a guide empty or cut short (2) | 18 of 73 the same; 4 cannot sync again (3) |
| Kotlin, again (seed 6) | 160 of 4,165 | 65 of 93: the same (2) | 3 files deleted on the other device, 12 put back to older ones, of 67 (3) |
| Kotlin, restore | 150 of 8,608 | well, but see (4) | well, but see (4) |

1. **Rust.** SQLite's own waiting stops before the removal of its journal is on the disk (`synchronous` is FULL). `sync/taken.jsonl` then says that the
   decks came; the journal is back after the cut, the decks are rolled back, and the next sync takes them for deleted here. Tried here, in no commit of
   this branch: `connection.pragma_update(None, "synchronous", "EXTRA")?;` beside `fullfsync` in `neue-store/src/lib.rs`, `open`. The same 500 disks of
   seed 3 had 9 of these, and none with it.
2. **Kotlin, on any disk.** `GuideSyncFiles.kt:85`, `apply`: `Files.write(temp, bytes)` and then the move, and nobody waits for the bytes. A cut leaves
   the guide, its notes and its suggestions empty under their own names. The book and the notes come back from the other device at the next sync. The
   suggestions do not: an empty file reads as an empty document, so every one of them is taken for removed here, and is removed on the other device too
   (`again`, a disk of kind `emptied` just after the three moves). `main` has the same line.
3. **Kotlin, any order.** No folder is waited for: `taken.jsonl` or `state.json` says that a file came whose name was lost, and it is taken for deleted
   or for an older edit made here. In the place, this device's list may be there without a blob it names, and then this device cannot sync.
4. **Kotlin.** "Before restoring" is given its name before its bytes are on the disk (`BackupCenter.kt`, `write`, the `.tmp`), so that a cut in the
   restore may leave the way back empty. And `ahead` writes the settings documents of a backup below `prefs/` in the data folder, where nothing puts
   or reads them: a cut leaves them there (`prefs/.neue.ui.json.*.ahead.tmp`).

What is left of Rust's own half-written files in `sync/` (`state.json.writing-*.tmp`) is never taken away: nothing lists that folder. They are small.

# rust-work/r62-book: what a power cut takes away, mended (B1264 to B1267)

- **The same disks after**, 300 of each, seed 11, both apps, all three scenes: 1,800 disks, none lost, stopped, taken or otherwise. Three of Kotlin's
  met a conflict that made nothing: this device's list had not been waited for by its name. It is now: 600 more of
  Kotlin's (seed 12, `again` and `first`) are all well.
- **What it costs**, counted by strace. A deck's save in Rust waits five times for the disk, where it was four: 50 ms and not 40 at 10 ms a wait, 750 and
  not 600 at 150. A sync has one more for each step of the library, and 32 decks are one step: a first sync of 72 files and 25 decks waits 444 times
  in all, some of it four at once, of which at most a dozen are new (0.1 s at 10 ms, under 2 s at 150). A restore has two steps, its
  decks and its settings: 20 ms and 300 ms more. Kotlin's first sync waits for folders 112 times.
- **The rule for a file with nothing in it** (`hollow`, both apps). It asks the engine, not the plan, for of notes it must look into the good copy: one
  with no heading is empty once its last line is taken out, which `sync_apart.rs` plays. Seven new cases of `sync-engine`, four wrong ports.
- **After r67c's reading.** Noughts alone that another device has sent already are looked at as they are fetched (`noughts`): where this device
  has a good one, that goes over them, edited here meanwhile or not; where it has none they are taken as before, for a file may be so on
  purpose. `saveByHand` leaves a line break in a file the person cleared, so that it wins on the other device. Kotlin writes down what came
  after each thing where the place is not a folder here, as Rust does. Held by `HollowFileTest`, `UnreadFileTest` and three tests of
  `sync/tests.rs`; two more cases of `sync-engine` and a fifth wrong port.
- **What it does not catch**: a file cut in its middle that still reads, as notes do. Nothing tells it from one a person shortened. No write of either
  app's leaves one now.
- **Not proved: Android's own library.** The Kotlin app there uses the system's SQLite, whose journal and waiting the system chooses, and it lies in
  another folder than the data. Whether B1264 can be met there needs a device to ask `PRAGMA journal_mode` and `PRAGMA synchronous`.
- **The workflow**: `rust-power-cut.yml` has a job of its own, `batch`. Its starting rules are as they were. It has not run.

# rust-work/r62-book: where it stands at the pause (26 December, 17:55 UTC)

- **Joined already**: B1264 to B1267 (8f9c4fe79). **New here, for the lead to join**: the scene `back`, `--steps`, and the runner's job that plays it
  (b6b08268ae, 4335b86ca3, 904aa39c68). That job is red until B1285's mend is on the same line.
- **B1285 and B1328 played** on r710a's 33c78c59d, whose app code is 884ac20bf's (one test file apart). All well: `back` 700 in Rust, 400 in Kotlin
  (seed 8); `again` 600 on seed 21 and 600 on 34 in each app; `first` 500 in each; `restore` 500 in Rust (seed 21).
  Before the mend, on 574c534ec, `back` lost 73 of 300 in Rust and 24 of 120 in Kotlin.
- **On 5dc23857d (28 December), all four scenes, nothing lost.** They change deck versions and conversations too now. Rust, seed 57: `restore`,
  `back`, `again` and `first` 300 each. Kotlin: `restore` 500 (seed 21); `back`, `again` and `first` 240 each (seed 63).
- **B1328 taken out by hand** (`append_line` back to `append` in `carry_over`, `sync/memory.rs`; `append` back to `takenFile.appendText` in
  `carryOver`, `SyncMemory.kt`), built anew, `--scenes back --seed 8`: Rust `--steps 828-862` loses 17 of 241, Kotlin `--steps 950-985` 15 of
  300. With the mend: Rust 121 of 121 well on the same steps, Kotlin 64 of 64 on `--steps 974-981`, where every one of the 15 fell.
  The steps are those from the library's new mark to the state's new name, and move whenever a scene changes: `states.tsv` of a whole run
  shows them. The classpath of `fortnight.sh --build` names `app/neue/build` itself, so a build kept aside runs whatever Kotlin was built last:
  build again before the control.
- **No scene plays Undo or *Forget everything*.**
- **Not covered, by reading**: a file copied back by hand with its old time before the app is opened again after the cut looks like one not
  deleted yet, and goes.

# rust-work/r62-book: Heavy Swarm on the plan, the decisions and the guide (entry 128), built before the switch

In the Rust app alone, the nine commits after the referee's twenty-two, and the kept answers in one of their own after them. No new field anywhere, a
guide's book among them. The red team's points it answers are B4, B6 and B8.

**What it is.** All in `neue-core/src/ai/swarm/` but the last.

- **What a part is worth** (`rate/worth.rs`): how often it comes up, by the matchup's share, by what a mistake there costs. The last is the misplay
  finder's points, drawn toward an ordinary mistake's 10 as if that many more had been counted, and never under half or over twice.
  What nobody counted weighs nothing either way.
- **What a rating rests on** (`rate/proved.rs`): what a run or the person's own word proves, whole; a named source by half where no run could prove
  it, and all of a plan's sources together never past half of it; nothing otherwise, nor for what a run spoke against. The same line written twice is one. A principle counts by the proven entries it names, each once. Forty of any content rate 0 now, where four rated 100 %.
- **What was counted** (`rate/counted.rs`): the Mapper's openings, the person's decisions judged, their games. Nothing of an exam.
- **What a worker is told** (`brief.rs`): the part, the planner's target and reason, the person's marks and words, what the app counted, what was refused.
  A reason is one line, said to be the planner's, a model's and not the owner's, and gives no permission.
- **A chapter** (`keep/chapter.rs`): an ordinary draft over `guide:<deck>`, one chapter whole. It names the proven entries it teaches, with a print of
  their words; one that changed or fell refuses it, and so does a card that is neither in the deck nor in one of them. The
  campaign writes over its own chapters as it left them (`ai/swarm/gates-<deck>/taught.json`: backed up, deleted with the deck, never synced). A chapter the person or
  another writer made or changed waits for the person, whatever an advisor says; so does one with their open suggestion, note, highlight or tick on it, asked again as it
  lands, and one whose state beforehand does not read. Kept over their own by the person, it is theirs still (`Taught::theirs`). Taken back, what was only planned stands planned again.
- **The units** (`neue-ai/src/swarm/`): seven kinds run, with `study-plan`, `decisions` and `chapter` new. A unit's decisions and rulings are measured by
  `playbook_check` where the person played them, and again at a Keep (`Home::prove`); without a proof they are refused or taken back.
- **The tool** (`neue-pages/src/tools/guide.rs`): under a campaign `reader_guide` reads as before and writes one chapter, into the draft. A worker on chapters
  has it and no playbook writes (`agent_role::chapter_writer`).

**The goal** (127, on its stored form of 3331fb28a0): `brief::aim` tells a unit the deck's goal it serves, by its words, why it matters and what proves it, each
said to be whose. **It is told, and nothing else**: it starts no unit, chooses no part and weighs nothing. Only a goal in the person's words, or Claude's for them, that was
asked for on this device in the words it has now (`Look.asked`'s rule: what came by a sync sets nothing going); the app's own are the parts, which a unit is told already.
How far it is, is `judge::has` alone, so by a measure of a model's own nothing counts that was proven before that was said. A campaign writes nothing into the goal
record: what its units prove is found there by the next night's look.

**Checked.** `swarm_studies.rs` (27), `neue-ai`'s swarm, crews and law tests, `neue-pages`' `ai_swarm`, `tools_learn`, `tools_crews` and laws, the backup's, coverage, clippy.
The lanes `swarm-rate`, `swarm-campaign` and `ai-words` answer otherwise on purpose and were written by the Rust app. No test that reads Kotlin's source
moved. In `coverage.rs` the new names stand as Rust's own.

**Reviewer A's yes**, 30 December, to 896beb4180 up to f7c38e5f14 with abe443e7e5 over them; they want to see the commit that puts the goal in. Their first reading had eleven points, all mended, and the nine faults no test saw have one each. A deck is rare by its share alone,
never by what a mistake there costs; a chapter the person took out of the guide teaches nobody, and is not written again.

**Left out, knowingly.** Rulings have no part of their own, for nothing says how often one comes up. `teach-back`, `series` and `map` units still
do not run. A decision is measured at the person's own replays only: with none kept, the unit has nothing to measure at and is not chosen.

**For the lead's documents when it joins.** `docs/phases/X.md` and `start/areas/crews.md`: a rating counts proofs, never entries; a chapter of the guide is a
draft like any other, and the person's own chapters are theirs; the planner's reason is a model's word and lifts no gate.

**Two mends of one fault.** `cargo xtask parity --write` could not find a case whose name Kotlin wrote with an escaped letter (seventeen lanes). It is
mended here (e0f6d06643) and on `hunt/ai` (fbcb3bd25e): take theirs and drop mine.

# rust-work/r62-book: how the two pieces join after the week (30 December)

**In this order**, on the lead's line; laid here on f3272875cc:

1. 93dc3f81c8 to ba33966a33, the referee's twenty-two, in a row. Then steps 2 to 7 of [referee/](referee/README.md).
2. 896beb4180, 302a2a27dd, f6e7485b9d, 6b2606a9ed, 3ad9879b3d, 4a9e053a77, b27c0adbfc, f7c38e5f14, then abe443e7e5: entry 128.
3. Not e0f6d06643 (take `hunt/ai`'s fbcb3bd25e) and not 99dd4e83ea: the answers of `swarm-rate`, `swarm-campaign` and `ai-words` are made anew at the join, as step 3 of referee/ does its own.
   `ai-words` is moved by the goals' branch too: once, after both are in.

**What others touch too**, by their pushed branches that day:

| File | Who else | What to look at |
| --- | --- | --- |
| `neue-ai/src/swarm/{campaigns,scheduler,tick}.rs`, `neue-ai/tests/swarm.rs` | r68a, hunt/pages (r67c in the test) | r68a's steering, the parts' weights and the briefs lie side by side in these |
| `neue-ai/src/swarm/{mod,study}.rs`; `review.rs` | hunt/pages; r68a | `Home` has two more methods here: `prove` and `counted` |
| `neue-core/src/ai/{deck_learning.rs, crew/agent_role.rs}`, `neue-store/src/backup.rs` | hunt/ai, r67c, r68a | rows at the end of lists |
| `neue-core/src/ai/swarm/rests.rs`, `neue-lanes/src/mutants/swarm.rs` | r68a | |
| `neue-pages/src/tools/{policy,crews}.rs`, `brain_work.rs` | hunt/ai, r67c, r68a | `DRAFTED` and the one-store rule of a unit in `policy.rs` |
| `neue-core/src/duel/matches/ai_match.rs`, `neue-core/tests/ai_vs_ai.rs` | hunt/duel | the referee's mends come first |
| `neue-lanes/tests/coverage.rs` | everybody | rows alone |

**The owner's goal**, 3a80bebb70 and 23e3f2327a, after 127 is in; reviewer A's yes on 30 December. The commit before it, "Take the goal record of another branch", is `hunt/ai`'s work laid here to build on: **leave it out**.

# rust-work/r62-book: where it stands, in ten lines (31 December)

1. **Done, reviewer A's yes** (at d0e8ac7123): the referee's patches, 128 (Heavy Swarm's units), the owner's goal in a unit's brief; IMPROVEMENTS 17, 23, 8, 19 and 22.
2. **After that yes, small**: the sort they asked for in `hand/further.rs`, one word more for a share, and the studio's measures of two answers in a file of their own
   (`neue-pages/tests/answers/`), since a picture written anew keeps whole pixels.
3. **Kept answers**: d0e8ac7123, alone. Words, names, sums and one figure moved in them, no result: `ai-catalogue`, `ai-skills`, `ai-words`, `guide-writer`, `lab-book`,
   `lab/played.json`, three conversations of `fixtures/tools`, and 22 pictures of Ai's panel, each looked at beside the old one.
4. **Why the pictures**: every conversation carries the tools' words, and the made-up ones stood just under 41.5k tokens; two tools now say more, so the panel says ≈42k for ≈41k.
   Whoever adds words to a tool of Ai's moves them too: make them anew once, on the joined tree.
5. **Checked**: whole parity, 407 lanes and none differing; the 87 wrong ports of `guide-writer` and `goal-count` all caught; clippy; the crates touched, the pages whole.
6. **Tests a midnight fell into**, tests alone, no fault of the app's: f43266bf83, e5e4243e76, c6c71ec48c, 63b5877ac5 (reviewer A's yes, in the base); 6f2169cad4 (study), 98c569873b (ai_swarm) and
   612670db45 (Prep asked on purpose as days turn) have reviewer A's yes too. The commit before them, "as 999cf408a9 has them", is for this branch alone.
   **Open**: the lead's sweep saw `shootout` never end, once; not seen here in 75 whole runs, 74 of them with a midnight in them. The lead runs it on the computer that met it.
7. **After the join**: a night on goals (127) is not read back as 8 asks yet: one line in `Crews`, once both are in.
8. **Only kai can settle**: nothing found.
9. **Could hurt the switch**: nothing found in this work. It adds one file a deck, `ai/brain/<deck>/chapters.json`, which the Kotlin app does not know and leaves alone.
10. **To join**: the commits in their order, d0e8ac7123 left out and made anew on the joined tree.

# rust-work/r62-book: IMPROVEMENTS 17, 23, 8, 22 and 19 in the Rust app (31 December)

Laid on the line of 31 December (`a8a117d94b`). Each still held in the Rust app, some of them in part.

- **17, a chapter written again.** *Held already*: a chapter is read in whole blocks with paging, a rewrite names the base its last page gave, one block is replaced and a section added
  alone. *Did not*: the base can come at the end of a read cut in its middle, or be kept while the first pages were cleared from the context. Now what a rewrite would
  take out is asked of what is written (`book_writer::left_out`): each block that is gone is named, and goes only where `drops` names it. And there is a way back: `chapter_past.rs` keeps
  five versions of a chapter Ai wrote over, `ai/brain/<deck>/chapters.json`, and `restore_chapter` lists them and puts one back.
- **23, a refused number.** *Held already*: what the chapter had passes, and an operator's write is judged by its own calls. *Now*: the refusal says where each number was looked for and
  what was found there (`looked_for`), and `facts` lists the web's shares. A share stands behind a line that names its deck, and behind nothing else.
- **8, chapters read back.** `read_back.rs`, by code alone: a sentence or a chapter said before, the same table in two chapters, a chapter of the outline with nothing in it. A swarm that wrote chapters
  and calls its plan done is told it once (`Crews::reads_back`), wrapped as material; it is over with its answer, whatever that is. *Left out*: "minor cards" and
  "lines longer than two cards" are taste, and belong to 132's rules; and a night on goals (127) ends by its goals and is not read back yet: one line there, once both are in.
- **19, names with commas.** Held, in `hand_odds` and in the instruments. `goals::listed`: the longest name first; what is quoted is a name by itself; a passcode is its card.
- **22, a draw and an excavation.** Held. `hand/further.rs`: `draw(X)`, `seen(X)` and `look(X)` in a condition, with `draws` and `look` for how many cards, in one exact count. Held to every deal one by one.

**Found on the way**: `fixtures/lab/played.json` could be written by Kotlin alone, so whoever changed a skill of Ai's after the switch would have had a test red for good. The lab's test writes
it now (0fceac1b97).

**To join**: the commits in their order. 05f8f63417 changes the *questions* of `guide-writer` (sixteen rewrites name what they drop) and is not a kept answer. The last commit is answers alone, to be made anew.
`brain_work::web_of` is word for word `hunt/ai`'s. `DeckLearning.FORGOTTEN` is one longer here and one longer there.

## A chapter put back by a press (LATER 89)

![Earlier versions, at a desk](rust-work-r62-book/earlier-desk.png)

![The same on a phone](rust-work-r62-book/earlier-phone.png)

- *Earlier versions* in the guide's tools, where there are any: each chapter's last few, the one in sight first, and a chapter Ai took out by its title. It works
  with Ai off. *What is different* says which passages come back and which go; *Put it back* puts the whole chapter back.
- What stood there is a version then, so it is taken back by the same press. Not while a campaign on the desk writes the guide.
- On this device alone, as the versions are, and only what Ai wrote over: what the person wrote over by hand is no version.
- Held by `a_person_puts_a_chapter_back_without_ai` (`neue-pages/tests/guide_own_words.rs`) and `a_version_says_what_it_has_that_the_chapter_has_not`
  (`neue-core/tests/guide_rewrite.rs`).
- A paragraph's editor is typed into as it opens, at a desk (critic A). The pictures `editor-text`, `editor-title` and `editor-style` get a caret by it, and
  wait for kept answers.

## Small mistakes in `ai/report/book`

16,758 in 57 files, each tried against sixteen lanes: 12,114 caught, 2,015 got through, 998 never reached, 1,631 do not compile. Of the 3,013, `neue-core`'s own tests
catch 492 more; 182 were not tried there. What came of it: `guide_refused.rs`, and B1805 with it (an outline that names one chapter twice put it
into the guide twice); `guide_told.rs` for what the app says of an older guide, a version's age, a review's sheet and its sign-off; and `guide_aloud.txt`, the whole
made-up guide as it is heard. The code of a person's own words came after that count and was asked by itself, with seven files of the book: of 1,125 mistakes
`neue-core`'s tests noticed 730 and never reached 57. What was worth holding of the rest (words moved to another kind of place, a passage back between its
neighbours, a section begun again) is in `own_words.rs`; it was not counted again. What is left is mostly a default, a look from the other end of a list, a
word of a list or a layout. `neue-pages`' tests were not asked of any of it.

## A hall with no network (B1888), behind r64b's board

![The plan as The day opened it, and as it does](rust-work-r62-book/day-plan-phone.png)

- **From *The day* on a phone** a plan opens as *Out* and *In* alone, both turns under one another, by name and in the largest letters (`siding/glance.rs`). Nothing in it
  can be pressed but *The day* and *Whole siding page*; the phone's own Back goes to the day too. Against somebody with no plan it is the whole page, as before.
- **The Siding page** shows *Out*, *In* and how they side by name while a picture of them is not to be had, and as the person chose once it is here. Their choice is never written over.
  The three small faces beside "vs" are left out meanwhile. On a phone the deck under the plan says why, at a desk the plan does.
- **The guide**: under a board or a hand whose cards are too small to carry a name, "By name: …"; the deck in its groups stands as a line a group. At a desk most cards are large
  enough and stay. A row is measured anew when it changes, so nothing lies over the next one.
- **The days before** (`art_library/ahead.rs`, `neue-core/src/prep/ahead.rs`): the small pictures of the decks of every event from today on, the nearest first, the person's own deck
  before its field, and the cards that the guide of a deck taken there names; 800 at the most. Read 20 seconds after the app opens and every five minutes while somebody is there, off the window's
  thread. One at a time, at a third of the library's pace, behind it; whether the large pictures are wanted or not. Never what is here, never where the system says that the line costs. A failure waits 30
  seconds, and twice as long after each, 16 minutes at the most.
- **Left**: on a desk with no network the deck under a plan (`board.rs`, `fitted`) still stands as squares where its cards are under 80 dp wide. The guide's cover picture stays blank room.
- **1.90.3**, by reading: the plan is pictures there too, with nothing said, and nothing is fetched before an event.

![The guide's deck and a board](rust-work-r62-book/guide-by-name-phone.png)

Looked at on a phone and a desk in Light; not in Dark, and not on a real phone.
