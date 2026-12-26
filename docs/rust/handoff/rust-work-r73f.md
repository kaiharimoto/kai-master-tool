# R7.3f: Ai at the duel's table, and Ai against Ai

On `rust-work/r78a`, the one branch this session may push to. The brief is `docs/harness/briefs/r73f.md`; the pieces are taken in
the lead's order: first what needs no tool of Ai's, then the seat, its cues, its watches and its moves once R6.7c is in.

- **Ai against Ai is played, watched and kept.** `neue-pages/src/pages/duel/matches.rs` is the match: a thread of its own, the
  clock that ends a cue whatever its model waits for, the record of kind `ai-vs-ai`, the replay. `match_dialog.rs` starts it,
  `match_bar.rs` is what stands where the command line does, `brain_pairs.rs` plays a deal both ways by itself. The app's own
  search plays either seat today, with no key.
- **A model plays a seat over a real connection.** `matches::Connect` is the seam (`neue-pages` may not depend on `neue-ai`), and
  `neue-app/src/seats.rs` fills it: a server that needs no key, its conversation kept and its cues traced. A provider with a
  key reads it from the one store of keys.
- **Proof so far:** `tests/duel_match.rs`: `AiVsAiTest`'s three by what they hold, and Stop, a model that hangs, says nothing or
  plays what is not allowed, another page on show, the pairs, a phone, and every key and press of a player refused.
- **The series between two versions of a deck is R7.5's**: `rust-work/r62-book` has it whole (`mapper/series.rs` and "Compare
  with…"), so the one written here went out again (54993ca6f).
- **Over the wire:** `neue-app/src/seats.rs`, its tests: two made-up servers on 127.0.0.1 play a match to its end through the window's
  own host, neither sent a name of the other's cards; and one that never answers is let go of when its time is up.
- **Pictures:** seven of the studio's (`--duel-match=dialog|live|over`, `StudioMatch.kt` naming no real model over the made-up
  scene), drawn by `tools/rust/page_shots.py duel`, each looked at. The same match is played by both, so the logs, the dice and
  the spending are Kotlin's; `tests/common/matched.rs` is the studio's script. All seven are within the bounds of every shot.
- **Held to the Kotlin source:** 95 lines of `DuelMatches`, `LiveMatch`, `BrainPairsRunner` and `AiVsAi` (`duel_pins.rs`).
- **The lead's 32d569900 is merged** (R7.8e joined there). At 0c99fe215 every test of `neue-kit` and `neue-pages` passed (1,555),
  with `neue-host`'s and `neue-app`'s and Chessy's 12 lanes; on the merge after it, clippy over the workspace, Android's over
  `neue-core`, `xtask deps` and `xtask stores`. The first
  review (improve-a) asked for two things, mended at 784629d20: the wait before a model is asked again, and tests for a match's
  laws; 19 planted mistakes of 19 caught. The dialog's and the pairs' own are being run.
- **Ai at the person's own table is in** (4a32b41ee and after): `pages/duel/at_table.rs` is the cue (what it is told, through its own
  seat's eyes, its deck's learned guide once a conversation), `answering.rs` its watches, Don't wait and the held phase, `log.rs` its
  words, its question and its badge in the log. What is asked of Ai while `Duels` is in hand is a `Want`, done by `at_table::mind`
  at the end of each input. A cue under way is waited for; one more is queued. Seats of Ai against Ai have keys and their guides.
- **The panel's run with the app's tools** is `neue-pages/src/tools/` and `neue-app/src/talk.rs`; Stop closes a run's calls at the
  press (`Calls::ends`), so a tool or a "yes" that lands after it does nothing. Its proof is `neue-app`'s `tools_tests` and
  `table_tests`, a real host over a made-up server on 127.0.0.1, and `neue-lanes`' `table_ai_pins` (138 lines held to Kotlin).
- **Another duel ends what was Ai's of the last** (B447 to B450, Kotlin's in `hunt/ai` cb88eb380, merged here): `Duels::other_duel`
  for a new duel, a "what if" and a backup; a line of Ai's stops with its duel; across the table neither a cue nor words typed there
  name the builder's deck, the list dealt to them is never guessed from, and `duel_combo` is its own seat's deck's.
- **Left out on purpose:** `recheckGuide` (`AiTuning.kt:164`), which reruns the goldfish and Ai's code proofs: a stale number stays
  marked stale and is never read as checked (`tools/told.rs`).
- **For whichever of this and r712 joins second:** `on_the_page` owes `situation`'s line for Present ("Presentation open: …").
- **The dialogs "Ai and combos" and "Ai vs Ai" stand on the page** (`Stands::Page`), as Kotlin's do; the duel's other four still
  stand over the window, and `tests/common/decks.rs` allows for it.
- **An answer is looked at once it landed** (`AiState::checks_the_last`, `Run::check` in `neue-app/src/talk.rs`, the check itself
  `neue_ai::helper`): in a chat, and at the table for the person's own words alone. A wrong claim has the model say so once, in a run
  of `Work::Correction`; that is not checked, and at the table it moves nothing. Proof: `neue-app/src/checks_tests.rs`.
- **`LATER.md`'s rows 14, 15, 17, 20 and 21** (on 5c349adf5). 14: a history's names are asked of the pool once a list and kept while
  the lists and the pool are the same (`Reached`), with a count of what is asked in `neue-core/tests/banlist_history.rs`; sixty
  lists of 150 names went from 13.8 ms a look to 0.23 ms, unoptimised. 17: `Hands::counts` and `tapped_together` serve deep zen as
  they do the window. 20: `present/scrub.rs`, for the panel's amounts and the presenter's text size. 21 was done already
  (6f47bd336, `net.rs` `is_the_guest`). 15 cannot be done on winit 0.30, which hands a window files alone on Windows, the Mac
  and X11; it is said where a drop is read (`neue-app/src/main.rs`).
- **Ai's mark and its face in the World** (on 275df182c): the mark in the lines to ask on, by a reply, on a window's bar and asleep
  at home; the living face (`ai::face`'s `At::World`) out on the desktop, or at home while it is kept there, wearing its work's
  expression (`world::wears`). A mouse over it pets it, with no
  button down. On a phone the bar's face is away while Ai is down in the app on screen
  (`phone::face_home`). For Chessy her emoticon, cut to a spot of 28 dp as Kotlin's is. Shootout's question has the mark too, and its
  picture `exam` is judged whole.
- **Decided:** a match begun in the millisecond of the last takes the next id, so no record is written over (Kotlin's would be).
- **What a move at the duel's table costs** (asked by the lead after 7.7 ms was read where 4 had been). The joins did not do it: the
  same program, 240 moves in turn on one machine, reads the same at 3cd925f5a and 50cd9b009, and one unchanged program read 7.7 and
  11.5 ms two hours apart. By instructions, which the machine's load does not move, they add 9 %, 5.5 of it the living face (drawn,
  and looked for five times in the page). A move laid the whole page out twice, since the log went on to its new line only once it
  had been laid out without it. A reader at its end is laid out at the new end now (`log::Kept::end`), and the faces are found in
  one walk (`Placed::wholes`): 26 % fewer instructions, 12.4 ms to 9.3. `duel_page.rs` `a_move_lays_the_page_out_once_and_as_afresh`
  holds it, pixel for pixel. What is left of a move is the duel's file written whole (LATER's row 7).
- **The pointer over the deck at 4K** is the foil of the few cards that lean (93 %), so it goes by how large a card is drawn:
  `foil_speed` draws at twice the size, `large` at one and a half.
- **How often a page is laid out** (asked by the lead). Each of the five was laid out twice after many inputs, now once, but for
  what is said below. What did it: the words by the pointer had the page laid out again, though they are drawn over it (now they
  only have it painted); and what a page takes over from what the app holds was asked once it had been laid out (`Page::prepare` and
  `Dialog::prepare` ask it before, and `settle` again after). The World's Terminal and editor go to where they are to be before they
  are laid out (`goes_ahead`, `FollowEnd::ahead`), and Settings brings a result into view from where it stood.
  Millions of instructions for one, before and after (`tests/laid_once.rs` holds the count and the pixels, and says how to measure):

  | | A press | A notch | A letter |
  | --- | --- | --- | --- |
  | Prep | 23.1, 23.1 | 11.4, 11.4 | 11.3, 11.3 |
  | Shootout | 13.0, 10.4 | 76.5, 39.3 | 5.4, 5.4 |
  | World | 17.0, 9.1 | 6.8, 6.9 | 11.8, 11.8 |
  | The reader | 51.5, 32.6 | 42.1, 22.1 | 21.5, 21.5 |
  | Settings | 4.1, 4.1 | 3.6, 3.6 | 3.0, 3.1 |

  Twice still, where the first tells what the second needs: a caret that leaves the sight of a field of many lines, a list of the
  World's Library gone to in a document just opened, a window just opened in the World, and a topic of Settings brought to its row.

- **The pages left, a card carried and a window resized**, on 25 December, counted the same way. Everything lays its page out once;
  of these, three cost more than 40 million, and two were mended. Millions of instructions for one:

  | | A press | A notch | A letter | A resize |
  | --- | --- | --- | --- | --- |
  | Builder, a pool of 14,000 | 34.0 (Groups) | 1.4 | 19.1 | 17.0 |
  | Decks, 300 of them | 0.3 | 10.8 | 14.2 | 8.0 |
  | Siding | 10.6 | 10.8 | 12.5 | 9.6 |
  | Format | 50.2 (Event, the first time) | 3.5 | 3.6 | 3.1 |
  | Mapper | 21.0 | 10.2 | 9.0 | 21.0 |
  | Effects | 9.7 | 9.6 | 9.6 | 8.8 |
  | Duel, a log of 1,000 lines | 11.2 | 11.7 | 10.8 | 157.7, now 9.9 |
  | Ai's panel, 400 messages | 26.2 | 21.3 | 21.4 | 19.3 |
  | Settings' search | 0.1 | 3.7 | 2.3 | 3.4 |
  | Prep, Shootout, World, Settings | | | | 10.6, 36.3, 6.5, 3.2 |
  | The reader | | | | 113.9, now 48.0 |

  A card carried lays the page out once a move: 23.8 on the Builder, 10.9 at the table. The duel's log keeps the widths a line is
  as tall at. The reader keeps its numbers, its references and its deck's bands, which no width changes; what is left is the
  guide's words broken again. Format's Event works out the match win's range, once, and keeps it. Nothing of the painting is counted.

- **A drag and a resize are held now**, painting and all, and a wheel over the World: five rows in `rust/budgets.json`, new ones, no old row raised.
  `neue-host/examples/slow.rs` carries a card in forty moves and makes the window smaller and larger again in forty steps of 24,
  each with a drawing. One slow core, 1920 by 1080, the time 19 in 20 are under, the least of three runs on 25 December:

  | | Measured | Budget |
  | --- | --- | --- |
  | A card carried over the deck, a move | 11 ms | 35 |
  | A card carried over the duel's table, a move | 7 ms | 20 |
  | The builder's window resized, a step | 60 ms | 180 |
  | The duel's window resized, a step | 11 ms | 35 |
  | A turn of the wheel over a script of 2,000 lines, three windows open in the World | 11 ms | 35 |

  The builder's step is the dear one, about 17 a second on such a core: every card there has a new size, so each is drawn
  again. The builder's laying out is a small part of it (17.0 million instructions, above).
  The World's row adds some 35 MB to the most memory held in the run (221 to 258, of 300): the words set lately, which are kept
  up to a number. Turned through 2,400 times more, the script took no more after the first 400.

- **How long a change takes to prove**, 25 December, on four cores with CI's settings (level 1, no debug information, nothing
  incremental). CI's Linux job (run 51769543936) tested for 60 minutes: 26 building, 34 running.

  | | Before, at b5721386f | With the two changes |
  | --- | --- | --- |
  | Everything built after a line changed in neue-core | 1,820 s | 1,055 s, on 233f49192 |
  | The same in neue-pages | 1,106 s | 798 s |
  | Of that, neue-pages' test programs, all added up | 2,449 to 2,678 s | 708 to 914 s |
  | Every test run | 2,647 s | 2,739 s, more tests |

  **Linking is not it**: 531 links take 275 s of 6,900 s of work, 0.6 s each, by the lld that Rust brings. It is less than was thought
  because nothing has debug information; at level 0 a program is 228 MB and takes 2 s, and all of them do not fit in 49 GB.

  What was dear was `neue-pages/tests/common`, compiled as a part of each of 196 programs: it is a crate now, `neue-pages-common`,
  over the same files. And the parity lanes were built a second time for one unit test, which is in `tests/stale.rs` now. Every test of
  before is there after, by name (`--list`, both sorted): only that one moved, and the three tests in `common`, which ran 196 times,
  run once.

  What is left, by size: `parity.rs`, 13 of the 44 minutes of running, on one core for most of it (`a_changed_answer_is_noticed_every_time`,
  810 s; two others answer all lanes twice over, about 200 s each); neue-pages and its 411 unit tests, each a build of its own of five
  minutes; and 441 programs run one after another, which keep the four cores busy 42 % of the time.

  **Level 0 for neue-pages and its tests** (CI builds at level 1): its library 124 s of work for 454 and its unit tests 106 for 344, its
  210 programs 1,814 s to run for 1,343, and 13 GB more of disk. So a whole run gains nothing by it, and one file of tests after a
  small change gains: that is what `cargo test -p neue-pages --test <name>` does by itself, for level 0 is Cargo's own.

  `cargo build --release --workspace` takes in neue-profile's `testing`, by which a data folder outside the temporary one is refused.
  neue-app and neue-android refuse to be built so for a release; `-p neue-app`, as every workflow builds it, is as it was.

  **The lanes are answered four at once** (`neue_lanes::shared`), and the two tests that ask for all of them read one answer. `parity.rs`:
  868 s before and 380 s after, on four cores, the processor's work 1,329 and 1,467 s, the most memory held 259 and 457 MB. The same
  404 lanes, 68,229 cases, 1,210 folders and 2,294,914 changed answers. A lane made to panic on 8 of its cases failed alone, by name.

- **Tests that failed now and then**, 25 December, each made to fail on purpose first:

  | Test | Why | Mended in |
  | --- | --- | --- |
  | Kotlin's `WindowHandoverTest` | The app: the last frame's picture was taken of a layer nothing had been drawn into. 29 of 22,000 under load; 0 of 24,000 after | `WindowHandover.kt` |
  | `two_lines_opened_at_once_leave_one_that_works` | The desk answers no more than two of one address that it has not read yet, and lines let go of were among them. 8 of 1,500; 0 of 3,000 | the test |
  | `a_stop_ends_every_task_within_a_second_…`, and three beside it | The wall's clock went on while the machine ran nothing. The program stopped for 1.2 s: 7 of 60; 0 of 60 | the test |
  | `cards::wikitext`'s, and four like it in neue-core | The same, for work. 8 s of the wall for 0.45 s of work | the tests, `own_time.rs`; on Windows still the wall's |
  | `panics`' frame | Asked for a name that a stripped program has not | the test |
  | neue-host's `the_ground_moves_while_somebody_is_there_…` | A wake 330 ms late took every frame out of its 400 ms. With 500 ms put into each sleep it failed, `fcaddb26b`'s form too; now 10 to 500 pass | the test |

  `LabFixtureTest` is improve-a's (B1142): the same two causes were found here, 3 of 116 runs under load.

  Mended before, and steady now: `the_ring_is_a_square_…` (`7b794fca9`; 0 of 890 beside 48 others) and the sync's "what a thread says
  wakes the window" (`502ac3c65`, by reading alone). **Left**: `PageWidthTest`. Nothing in it can come in another order: about 150
  runs beside seven others passed, and it failed only when so starved that a test of two seconds took its whole minute.

### Late threads (26 December)

A thread that begins late is what a slow Windows or Intel Mac has. **Every thread begun 250 ms late, with no source touched:** a
library of twenty lines put before the C library's (`LD_PRELOAD`), whose `pthread_create` sleeps `NEUE_LATE` ms before the thread's
own work. 323 programs were run so: neue-host, neue-ai, neue-net, neue-app, neue-operator, neue-takes, neue-pages, neue-sound.
Not run so: neue-runs, neue-guest, neue-store, neue-kit, the lanes.

- **The tests that fell** are mended in `d2877dbe7`, `c36c38dc7`, `a5fa3dd6a`, `f56d3a4ae` and `b9109bcb9`. **Left:** neue-sound's
  `one_that_never_shuts_is_waited_for_once`, whose quarter of a second is what it promises.
- **Two faults of the app** came of it: B1216 (Kotlin's too) and B1218.
- **Other dates:** `faketime` with `FAKETIME_DONT_FAKE_MONOTONIC=1`. It cannot move a file's own date, so a test that holds "now"
  against one falls for nothing (`duel_replays`, `keeping`, `tools`).
- **Not done:** `cargo xtask mutants --lane ai-cli` after B1216.
