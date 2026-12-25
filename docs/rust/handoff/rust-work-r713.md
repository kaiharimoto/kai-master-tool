# R7.13: the builder's search pop-out, card lists, sets of groups and the deck that leans

Brief: `docs/harness/briefs/r713.md`. Branch `rust-work/r713`. All seven pieces are in; what is left is the reviewer's.

- **Where it is**: `neue-pages/src/` `sets` (sets of groups), `slides` (groups in numbers), `lists` and `filters` (the pool's
  lists and facets), `finder` (searches off the frame's thread), `studio` (the pop-out), `viewer` and `card_menu` (a card
  read large), `questions`, `lean` (the deck under the pointer), `phone_preview` (the second window's side of the page).
  `neue-host` holds the two windows over one state. `neue-core`: `deck/group_sets`, `deck/group_stats`,
  `settings/card_lists`, `layout/text_first`, `motion/desk_lean`, and what `hand/hand_goal` lacked.
- **Held by**: seven lanes (`group-sets`, `group-stats`, `group-cards`, `hand-goals`, `card-lists`, `text-first`,
  `desk-lean`); `neue-lanes/tests/builder_pins.rs`; 33 studio pictures in `fixtures/ui/building/`; `neue-pages/tests/`
  `sets`, `slides`, `lists`, `studio`, `viewer`, `lean`, `card_menus`, `builder_words`, and `deck_ways`, which holds
  `BuilderDragTest`, `CarryCancelTest`, `DeckAspectTest`, `HoverFrameTest` and `PoolSearchTargetTest`; `neue-host`'s
  `preview`. `BuilderChatGroupsTest` needs Ai's panel in both its tests: nothing of it is here.
- **Decided**:
  - Kotlin can rename a list only in code nothing calls (`NeueState.renameList`), so the page offers no rename.
  - "One more copy, on the same hands" (the Mapper), "Full screen" (R7.11) and a group drawn up or edited say they are not
    here yet.
  - The lean is still where the Material look has its motion off, which is the brief's word; Kotlin has no such switch.
  - A tablet's pool head is drawn at a finger's lines, as `PoolSearchTargetTest` asks. The rest of a tablet's builder is
    still drawn at a mouse's (`pages/builder.rs`, `plain`): no slice has it.
  - The preview takes the whole monitor as its room, since `winit` says nothing of a taskbar.
- **Kotlin's own faults, followed**: beside the last copy of a card that a question names, the question's row vanishes
  (`GoalCount.steps` throws for the cut); a question written now says nothing of the first edit after it; `LeanPose`'s
  comment has the tilt's sign the wrong way round; a list's tip offers a rename that nothing does.
- **Every press answers** (B305, B306): `tests/every_press.rs` presses every target of the builder on a desk, a tablet and
  a phone. A pane put away comes back by its word on the deck's row. Open: a pane the width has no room for comes out over
  the deck in Kotlin (`BuilderPage.kt`, `PaneLayer`); here its word says it is not here yet. A phone's Groups and Details
  tabs are R7.11's.
- **Small mistakes planted**: over the slice's `neue-core` files, 353 of 386 caught by the lanes, and the 33 left change no
  answer that can be reached. Over 25 files of `neue-pages`, a random 600 of 2,938: 424 caught. Of the 176 left, 24 are
  words `builder_words` holds and 6 are the second window's, which `neue-host`'s `preview` holds; the rest were read one by
  one: spacing, a second reading of one thing, or equal in effect, and those that changed an answer or a press have a
  test since. The other 2,338 were tried once before those tests, and what they showed is in them.
- **Found by it**: a click on the pool's search did not give it the keys; a carried card stayed in the air when its page was
  turned; a tablet's pool head was a mouse's; keys reached the deck under a card opened large.

# R7.8b: Ai's panel

Brief: `docs/harness/briefs/r78b.md`, on the same branch after R7.13. Every piece is drawn and pressed over a made-up
provider; what answers is a trait nobody has yet.

- **Where it is**: `neue-pages/src/ai/`: `panel` (docked, a phone's, the head, the box), `talk` (the conversation, only what is
  on show laid out), `rows` (a conversation as its rows), `answer`, `cards` and `chart` (what an answer is drawn as), `queue`,
  `state` (`AiState`), `hands` (every press, `ai:` first, and the keys), `directory` (behind More), `context`, `quick` (with
  the model picker). `neue-kit`'s `fonts` draws a letter the family has not from the system's, where `for_words()` is asked.
- **For R6.7b**: `ai/run.rs` is the one place a run meets the panel (`Run`, `Begin`, `Told`). `Begin.session` has no system
  words and no context yet: putting them together is the run's. `AiState::runs_on` takes it.
- **For R7.8e**: the squares for the face are left empty at 28, 44, 40 and 120 dp, with the marks beside names and the line
  under the face at the box. `tests/common/decks.rs`'s `faces` sets them aside: take that off with them.
- **Held by**: `neue-lanes/tests/ai_panel_pins.rs`; 47 studio pictures in `fixtures/ui/ai/` (`tools/rust/ai_talks.py` writes
  the made-up conversations, `--ai=talk` draws them); `neue-pages/tests/` `answers`, `ai_rows`, `ai_talk`, `ai_more`, `ai_panel` (`AiQueueTest`'s cases by
  their names) and `ai_shots`.
- **Says it is not here yet**: speaking and talk mode, a proposal's Apply, an effect's Write; Compact and Start fresh need a
  run. The crews' block, `/ai`, `/chessy` and `/catmode` are others'.
- **Kotlin's own ways, followed**: a conversation come back to stands at its beginning until something is added to it.
- **The studio's Ai**: the pictures of every page are drawn with Ai off, as Kotlin's are (`common::studio_scene`), but those
  of Ai's own and of a duel the search plays.
- **Small mistakes planted** over the 14 files of `neue-pages/src/ai/`: 3,540 that compile. A first random 900 found what no
  test pressed, and `ai_rows`, `ai_more`, `ai_talk` and `charts-more` came of it. Another 500 at random after them: 389 caught.
  The rest were read one by one: those that changed an answer or a press have a test since; what is left is a shade of ink,
  the first of things there is one of, room for nothing, or needs a picture to be sent or a run that is not here yet.
- **Not held by name**: `AiEndToEndTest`'s cases are of the tools and the server (R6.7c), but its plan, which `ai_panel`
  holds. Of `AiQueueTest`'s, a stop during a summary and a slash command wait for the run and R7.8e.

# R7.8c: Ai's last windows

Brief: `docs/harness/briefs/r78c.md`, on the same branch after R7.8b.

- **The run is joined** (`neue-app/src/talk.rs`, `c9249ff5`): R6.7b's conversation answers in the panel on the desk, for a
  connection that needs no key. A key, a command-line app and the app's tools are refused in words until what keeps and runs
  them is here. That Ai has no tools is said in front of each
  message, never in the instructions, which are kept for good.
- **Every screen is drawn and pressed**, over made-up data, and each start says it is not here yet. `neue-pages/src/ai/`:
  `tune` (Fine Tuning's and Learn About You's launchers, the courses of a deleted deck), `demo`, `eval_pictures`, `ablation`,
  `course/` (`studies`, `strip`, `monitor`, `replays`), `crew/` (`start`, `route`), `swarm/` (`start`, `journal`,
  `campaigns`), `feedback`, `lab/` (`pick`), and `seminar/` (`list`, `start`). In Settings: `pages/settings/{swarm,lab,seminar}.rs`.
- **Held by**: `tests/ai_{tune,demo,course,crew,swarm,ablation,lab,seminar}.rs`, `eval_pictures`, and Kotlin's studio
  pictures in `fixtures/ui/ai/` (`ai_shots`; `StudioTalk.kt`'s `open` and `files`, `tools/rust/ai_talks.py`).
  `SwarmDialogTest` and `StudyMonitorTest` are held in `ai_swarm` and `ai_course`; `EvalPicturesTest` ran in Kotlin and
  the pictures of both were compared by the pixel. `SwarmOnPathTest` and `SwarmOffTest` are of the campaigns that run: R6.7d's.
- **To place, by R7.8d**: Test scores' eleventh section is `ablation::{read, draw, chose}`.
- **To join, by R6.7d and R6.7e** (what each screen needs is in `r78c-wiring.md` on `improve/a-critic`): starting a crew, a
  campaign and a course; undoing and keeping in the journal; adding a replay; sitting an exam; running a trial, opening its
  two books and keeping a chapter of one; recording a seminar (and its bar over every page), writing one out, learning
  from one; an agent's route, whose model is still typed by its id (`crew/route.rs`: `ai::offered` can list them). `Studies` (a course as it goes), `Campaigns`, `Lab` and `Remote` are what they fill.
- **Says at the join**: a conversation begun before the tools were here has "in this version of the app you have no tools"
  in the person's turns for good. Whoever joins R6.7c says in the next message that there are tools now.
- **Other than Kotlin, by choice**: a list of replays, or a trial's picks, that is there and does not read is never written over
  (`ai/stored.rs`); a replay that could not be read says so, where Kotlin reads it for good; the journal shows what is held
  whatever its age and counts what it leaves out; every button of a list is named by what it acts on, never by its
  place. A seminar's sound whose text is gone is not swept here: only the person's press deletes one.
- **Not done**: no small mistakes planted over these files yet; an entry the monitor cuts at 6,000 characters does not say so, as Kotlin's
  does not; a phone's Groups tab beside Ai (`phoneAiGroups`);
  the demo's pictures are not held, since core's scenes name real cards; the faces and Chessy (R7.8e) are not called yet.
- **The lead's batch of `f0505c472` is taken in.** Decided in the merge: Kotlin's answers of the evaluation, the outside and
  Anthropic's wire are the lead's; the app closing no longer saves the builder's deck, as the lead's test has it; a new deck and
  an import go through `unsaved`; a card of an answer is `Slot::Answered`; the window's own caret writes in Ai's fields and
  dialogs too (`hands::edits`, each dialog's `edits`); the desktop of the World has a name a reader says. Android's half
  (`asks.rs`, `NeueActivity.java`: the clipboard's words are number 17) was joined by hand and is not built here.
- **The lead's `bab2efbeb` and `05e6acf8c`, and reviewer A's `4efa99c31`, are taken in.** The phone's view of the desk is the base's (`neue-pages/src/remote/`), whose
  controls are named by the print of what they act on; this branch's own is out, and was last at `43788d7cc`
  (`neue-pages/src/ai/remote/`, `tests/ai_remote.rs`). Its Kotlin pictures stay (`fixtures/ui/ai/desk*`), held by nothing yet:
  they are for `rust-work/r67b-apps` to hold its page to. `Fonts::reaching` is `widened`. Android's folder chooser is ask 18.
  A card's picture and a pasted one have the limit a scanned one has; a backup has the device's. Android's Rust passes clippy with
  no SDK (a compiler that writes empty objects); its Java is read, not built. The World's desktop has a name a screen reader says
  that Kotlin's has not, which `common/compare.rs` allows.
- **Android's SDK**: this session agreed to its licence, which was kai's to do. It is not used any more, so pictures of
  Kotlin's studio and Android's clippy are asked of CI.

# After R7.8c: R7.8d taken in, and what Ai's panel lacked

- **`rust-work/r710a-sync` (R7.8d, at `ad60a6cc6`) is merged here**, so it meets the base with nothing left to settle. One store of
  keys (theirs), one way to find a program (the base's `neue_ai::programs`), one way to ask a provider (`neue-ai`'s `asking`), used
  by the desk and by Android. A program's path with a shell's characters in it opens no terminal.
- **Pictures shown to Ai** (`ai/pictures.rs`; `tests/ai_pictures.rs`): attached, pasted, dropped and, on Android, photographed;
  made the size a model reads on a thread of its own, kept as a file of the conversation by its print before the message goes, drawn in
  the box and in the conversation, opened large. `winit` does not say where something is dropped, so a picture is Ai's while
  its conversation is on show with no dialog over it, and the panel's head says so as it is carried; Kotlin goes by the place.
  A message waits, and says so, while a picture given to it is still being read; Kotlin sends the words without it.
  Not ported: a picture dragged from a browser by its address.
- **Not now on a proposal** is kept in its deck's book, and a proposal stands as its book has it when its conversation comes back
  (`ai/proposed.rs`). A book that is there and does not read is not written over; Kotlin reads a broken one as empty and
  writes over it.
- **A provider's live models** in quick settings and the swarm's orchestrator (`ai/offered.rs`), asked for with the connection's
  key once each time its dialog opens. Other than Kotlin: never over plain HTTP away from home, since opening a dialog asks by itself.
- **Words are chosen and copied** (`neue-kit`'s `choosing`, `shell/choosing.rs`; `tests/ai_words.rs`): the person's, a summary's
  and an answer's. Other than Compose: texts under one another are copied on lines of their own; a finger held still opens
  a menu (Copy, Select all) with no handles to drag; a drag past the edge does not scroll. `choosing::chooses` serves any other
  `SelectionContainer` (the monitor, the replays, the card's text), none of which has it yet.

# Test scores' own work

- **The questions are asked** (`neue-ai/src/exams.rs` over `scores.rs`, a run on a thread of its own; `neue-app/src/scores.rs`, the connection's
  model and the window's tools; `neue-pages/src/ai/exams.rs`, the run on show, kept and stopped; `ai/trust.rs`, its row). A run
  goes on with the dialog closed, and the memory guard waits for it.
- **Held by** `neue-ai/tests/exams.rs` (`EvalOracleTest`'s two, and what a question is offered and refused, a stop, a provider
  that fails), `neue-pages/tests/ai_trust.rs`, `neue-app`'s `scores` (over the wire to a server of its own) and the pins of
  `AiEval.kt`.
- **Other than Kotlin**: why a connection could not be reached is said after Kotlin's words, since it is a key as often as not.
- **The ladder** (`ai/ladder.rs`): its book and the search's versions are Kotlin's own files, read and written both ways; the
  games owed are played on a thread of its own, each kept as it ends, and a candidate is judged once its deals are played.
  The core is `ladder_run`, `ladder_words` and `value_proposal`, held by the lane `ladder-book` with games played whole.
  Everybody who plays with the search in use reads it from the files (`reviews::version_in_use`).
- **`duel_ladder` and `value_propose`** (`tools/ladder.rs`), held by `fixtures/tools/ladder.json` (`LadderToolScenes.kt`).
- **The playbook's series** (`ai/playbook_series.rs`): planned, played by both and judged; its record is Kotlin's file. "Use it at
  the table" is real: the table's search is handed the checked lines (`duel/search_seat.rs`), and the switch comes off
  when the deck changes. Heavy Swarm's gates play theirs through it (`neue-app/src/brains.rs`, `Paired`): exactly the deals
  declared, or none where the deck, its web or its playbook give others by now. Not here: a run on a prior from a package
  of Ai's code (`rust-work/r62-book` has `Library::ran`), which no page of Kotlin's offers.
- **Agents together against one** (`neue-ai/src/crew_trial.rs`): it ends with the dialog, as Kotlin's does, and is kept nowhere.
- **Other than Kotlin**: a series' record that is there and does not read is left as it is and nothing is played over it; a
  plan belongs to the deck it was made for, and is played once, as it was prepared: Kotlin keeps it after its run
  (`PlaybookSeries.kt`, `launchRun`), so that Start again judges a second attempt at the first one's bar. Open in Kotlin.
- **Two ports met** when `claude/lucid-franklin-yc4auk` was merged (24 December): the playbook's series is this one alone, and
  the hunt's `neue-pages/src/playbook_series.rs` is gone, its test of the table's seat kept (`tests/playbook_series.rs`). The
  ladder's file is read by one codec, which tells a book that does not read (`read`) from an empty one (`decode`).
- **One of each in `neue-ai`** since: a question is asked and graded by `scores.rs` (`Asker`, the hunt's), a whole set by
  `exams.rs` on it, and the two trials are `trials.rs`, the crew's begun and its scouts sent all at once by `crew_trial.rs`.
  Kotlin's record (`fixtures/scores`) is played through what the app runs. The page keeps the runs, and why a set cannot be
  asked is `eval::refusal` in the core. The decklists' pictures are `neue-pages/src/ai/eval_pictures.rs` alone, in the system's
  own faces as Kotlin draws them. Nothing in the app begins the advisor's trial, as nothing in Kotlin's does.

# The day after the switch

- **`docs/rust/start/`**: the first page that replaces `CLAUDE.md`, a page for each area, `switch.md` (what goes and what stays) and
  `proof.md` (three small things added by the pages alone, and where they left one guessing).
- **Every kept answer can be written without Kotlin.** `cargo xtask parity --write --lane a,b` for the lanes (`neue-parity/src/rewrite.rs`);
  `--words` keeps the text behind their sums beside the build (`words.rs`), so that a change is told in words; `NEUE_ANSWERS_WRITE=1` with the
  test that holds them for `fixtures/tools` and the pages' pictures (`neue-pages/tests/common/answers.rs`). Each refuses while what writes it
  in Kotlin is in the tree; `NEUE_ANSWERS_INTO=<folder>` tries the last two all the same.
- **A picture the Rust app wrote says so in its first line** (one no words are kept of has a `.written` file beside it), and is held to what it
  was within 4 levels a point, with nothing set aside but a time or a made id that has changed. All 929 were drawn twice alike, and a mark
  of 40 pixels put in each of them was noticed.
- **`NEUE_ANSWERS_INTO` is refused inside the repository**, by whatever way it is named.
- **`fixtures/old/documents.json`**: `OldDataTest`'s documents, heard as its tests run (`OldDataFixtureTest`), read by `neue-store --test old_shapes`.
  A document in the Kotlin test goes through `stored("<what reads it>", …)`. Its real cards' names were made up on the way.
- **`tools/rewrite/after-the-switch.sh`** takes the Kotlin app out, once, and commits nothing. It stops where the tree is not as it was
  written for, so a test that comes to read `app/` by then has to be added to it. `git worktree add` is the way to try it.
- **`docs/rust/start/workflows.md`**: each workflow that goes and what guards its work afterwards, with what nothing guards yet marked
  "Owed"; the two release roads; `CLAUDE.md`'s sentences that become untrue. **`areas/decisions.md`** has the decisions no test holds.
- **`cargo xtask kept <tag>…`** holds what this tree stores to what a release stored. **`cargo xtask update-scripts <folder>`** writes the
  update scripts as Kotlin's exporter did, for their trials on Windows and a Mac.
- **Tried in a worktree of its own, 25 December**: clippy over the workspace, the formatting, the notices, the tests of `xtask`,
  `neue-store`'s `homes` and `old_shapes`, and every test of `neue-pages`. Red there as here, and of the base: `guest_law` (five calls of
  the shell's), and `crews_law` (`neue-runs/src/crews_played_tests.rs` is not on its list). `neue-profile`'s
  `a_test_can_open_only_a_scratch_folder` fails in a worktree beneath `/tmp`, where no folder is outside the temporary one.
  Not run: Android's lint, the rest of the workspace's tests, Windows, a Mac, or any workflow.
- **The three additions of `proof.md`, made in that tree**: ten lanes differed, `--write` told the changes in words and wrote them, and the
  lanes and pictures then passed. Two tests of `neue-pages --test settings` stay red until the new row is put on their lists by hand.

# The notes of 1.3.7 and v1.5.13, and nine open faults (25 December)

- **`docs/releases/neue-v1.3.7.md` and `v1.5.13.md`** are drafted from the Kotlin commits after `cd49bcd36` on the lead's base `f1592b332` and
  sync's join `dc1559641`. What joins later is not in them. B770, B775 to B777 were in 1.3.6's already.
- **If this branch joins before that release**, these lines go in too:
  - A duel you play against the same deck on one screen is no longer logged in Prep as that deck's win or loss. (B705)
  - A playbook ruling that has a position can be checked on the engine. (B689)
  - Chessy asks less of your computer in moods where she doesn't blink. A gift you take out of her chest stays out, however many you hold. (B620, B622, B623)
  - (The desk alone.) What Claude reads of the window keeps each name on its own line. (B606)
  - Two backups made in the same minute are both kept. (B109)
  - At a table of two devices, a guest sees a replay of their own when they open one, and the host hears when the guest changes what waits
    for them. A friend who joins with the code of a game that has ended is told that it is over. (B173, B187)
- **B109, B152, B173, B187**: mended after the notes were drafted. The new Kotlin tests fail on the code before. B152 was mended already;
  only its row was behind. Rust's half of B187 is `usability/practice`'s own (`d9f1f16c2`), taken over as it is, so the two join alike.
- **Left on purpose**: B608 wants a device, B668 is kai's to say, B696 has its reason in its row.
