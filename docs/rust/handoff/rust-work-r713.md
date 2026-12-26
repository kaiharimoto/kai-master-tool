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
- **This branch's own mends are in the notes**, since the two join together: B109, B173, B187, B606, B620, B622, B623, B689, B705. If the
  branch is not joined before that release, those lines come out of both notes.
- **The notes were cut to what a person reads in a few minutes**, without the numbers of the faults. The long ones, each line with its
  number, are at `96a71a5f9`: go by those to see what a line rests on.
- **B689 after its reading**: a position needs half its hands to decide, as a line does, and shares the lines' minute in one call.
- **B109, B152, B173, B187**: mended after the notes were drafted. The new Kotlin tests fail on the code before. B152 was mended already;
  only its row was behind. Rust's half of B187 is `usability/practice`'s own (`d9f1f16c2`), taken over as it is, so the two join alike.
- **Left on purpose**: B608 wants a device, B668 is kai's to say, B696 has its reason in its row.

# Today's CLAUDE.md, rule by rule, and where each is now

Read from its first line to its last on 25 December 2026 (at `edccdc364`), for the lead. "Lane" is a file of `fixtures/parity/`, asked by
`neue-lanes --test parity`; the pages are `docs/rust/start/`'s. **New** was in no page and is now. A row says that something holds the rule or says
it; the tests were found by name and most were not read again for this.

| Rule | Where it is now |
| --- | --- |
| The Kotlin tree is the reference; separate profile, synthetic fixtures | CLAUDE.md, *What this is*, *The kept answers*, *The repository is public* |
| Logic in the core with tests; never trust a piped exit code | CLAUDE.md, *Where a thing goes*, *How a change is made*. The piped exit code: left out, it was Gradle's |
| A gesture ships with its row for keys, mouse and touch | **New**, CLAUDE.md, *Rules no test holds*; lanes `desk-shortcuts`, `desk-mouse`, `desk-touch`, `command-help`; builder.md, *Add a key* |
| Write down what could be better; kai picks | CLAUDE.md, last rule; that kai picks is **new** there; `neue-operator --test server` holds the operator's instruction |
| The loop under `docs/AUTONOMY.md` | decisions.md, last section |
| Seeing the app without a window | CLAUDE.md, `NEUE_SHOTS_OUT`; the README's pictures: workflows.md, owed |
| Ship every change, two tracks, in order, confirm it | CLAUDE.md, *Ship every change*; one workflow makes both tracks now |
| Numbers shipped are permanent: version code, schema, key, ids, `/releases/latest` | release.md; `cargo test -p xtask`; lane `app-version` |
| The crash screen is free of the theme | `neue-kit --test law`, `the_crash_report_is_theme_free`; lane `crash-status`; the first page's law of the look |
| What the kit may lean on; the Lounge's page builds | CLAUDE.md's table; `neue-lanes --test guest_law`; lounge.md |
| The look: one family, two weights, three sizes, no box, icon, colour; content named file by file | `neue-kit --test law`; kit.md |
| Colour only in the foil and the group markers; the card's back is kai's | the same; decisions.md |
| Cards may move, nothing else may | decisions.md; lane `desk-lean` |
| The mouse's grammar (right-click adds and removes, a hold opens) | lane `desk-mouse`; `neue-pages --test gestures`. `awaitFirstDown`: left out, Compose's |
| The triangle, its captions, a reason where it is off | kit.md, *Use it*; `--test screen_reader`; lane `triangle-cursor` |
| Every pixel of chrome is one off every card; counts in one line; a card never squashed | **New** but for the counts, decisions.md; `neue-pages --test deck_ways`; lane `deck-fit` |
| Three looks, each with High contrast | **New**, decisions.md; `neue-kit --test law` for contrast |
| Groups: pieces, Fitted, Separate, reorder, sets, their order | Lanes `group-pieces`, `group-bands`, `deck-reorder`, `group-sets`, `deck-groups`; the two orders and what an older app reads: **new**, decisions.md |
| The rail and bars come over the page, never push it | **New**, decisions.md; `neue-pages --test immersive` |
| The window's handover into immersive; Compose's full screen | Left out: one window changes its own state now. `neue-host --test window` |
| Zen: cards are the garden, its order never changes, what faded is gone | `neue-pages --test zen`, `--test screen_reader`; lanes `zen`, `zen-cards`; shadows: decisions.md |
| The screenshot's two shapes; a QR of the whole deck, all codes at once | **New**, decisions.md; lane `deck-qr`; `neue-pages --test shot` |
| History in words; Export and Import menus | Lanes `deck-history`, `deck-text`, `ydke`; `neue-pages --test decks` |
| Ai's face; "Ai", never "AI" | decisions.md; lanes `avatar-rig`, `avatar-mood`, `avatar-faces` |
| Chessy: never redrawn, 104 dp, her voice, her lids | decisions.md; `--test ai_presence`; lanes `chessy-*` |
| The takeover's sound is kai's tuning; its flashes are safe | decisions.md; `neue-core --test takeover`, `kais_horn_is_kept`; lane `chessy-takeover` |
| Page order and numbers | `pages/mod.rs`, the one list; `--test frame` |
| Format: a web's file, siding written into the open deck's payload | Lanes `webs`, `deck-web`, `siding`; `--test siding`, `a_plan_kept_while_its_deck_is_on_the_builder_is_in_the_builder_s_payload_too` |
| Prep: our own sheet, never Konami's form; policy by section | decisions.md; lanes `prep-day`, `prep-odds`, `sheet-pages` |
| Artworks are a picture's choice and never a change to the deck; a crop is baked | Lanes `card-art`, `art-crop`; `--test art_library` |
| New facets are empty by default; lists of cards | Lanes `card-filter`, `card-lists` |
| A finger: Back puts away one thing, a phone lying down is a phone, 360 dp | android.md; `--test fingers`, `--test phone`; lane `back-chain` |
| The emulator's walk waits by the clock | Left out: Compose's idling. `walk.sh` is the walk |
| Complete control: a new action or setting reaches Ai or is said internal | builder.md, storage.md; `neue-core --test ai_tools` |
| No cap on what Ai knows; what a prompt reads goes through the budget | decisions.md; the way to do it is **new**, ai.md; lanes `ai-memory`, `ai-prompt` |
| Keys in the secret store, never the database or an export | storage.md; `neue-store --test secrets` |
| Ai off hides every trace | ai.md; **new** as a decision; `--test settings`, `--test frame` |
| A picture's bytes never in a conversation | **New**, ai.md; lane `ai-pictures` |
| Never a new `Part`; who wrote a turn; the person's words | ai.md; the last two **new** there; lane `ai-session`; `neue-ai --test crews`, `a_brief_is_never_the_persons_words` |
| Rules in our own words; no scraping of YouTube | decisions.md; lanes `ai-rules`, `ai-video` |
| Tables are fitted, wrapped or stacked, never scrolled | `--test answers`, `a_table_fits_wraps_or_stands_a_row_at_a_time_and_is_never_past_its_room` |
| Fact check, compaction, retries, queued words | Lanes `fact-check`, `ai-compaction`, `ai-loop`; `--test ai_panel` |
| The guide: one layout, three painters; numbers from the facts; stable ids; new kinds, never new fields | guide.md; lanes `guide-flow`, `guide-facts`, `guide-writer`, `guide-book` |
| Both pages of a guide keep working; notes go where the book goes | **New**, guide.md; lanes `guide-export`, `guide-reading`; `guide-walk.yml` |
| Deck lists' captions, margin art, names, scroll spacing, the designer's visual | `docs/guide/FORMAT.md`, `STYLE.md`, `DESIGNER.md`, now named from guide.md; lanes `guide-names`, `guide-drawings` |
| Suggestions clear only on a change seen; nobody is told of them | guide.md; that nobody is told is **new**, decisions.md; lane `guide-suggestions` |
| Sync: each device its own list, merges, what travels; a save by id under a lock | storage.md, guide.md; `neue-core --test sync`; lanes `sync-*` |
| The phone's layout on a desk | **New**, android.md; `docs/PHONE.md`; `neue-host --test preview` |
| A feature that needs setting up adds a step; a backup before a new version | The step: **new**, CLAUDE.md; lane `start-steps`. The backup: `--test keeping` |
| Duel: the log is the duel, chance stamped, sight, one list of verbs, who made it | duel.md; lanes `duel-*`; `neue-lanes --test hidden_law`, `--test hidden_net` |
| Everything a mouse does has a typed form | duel.md; lane `duel-vocabulary` |
| Two Ais share nothing but the table; the match's law; append-only | **New**, decisions.md; `neue-core --test ai_vs_ai`; lanes `match-law`, `match-prompt` |
| A solved line is never played on the duel in play | **New**, decisions.md; `--test duel_solve`, `its_line_is_a_replay_of_a_fork_and_the_duel_in_play_is_untouched` |
| A search is handed `Seen`; a version replaces another by its gate; no deals added after | duel.md; the last **new**, decisions.md; lanes `search-versions`, `search-ladder` |
| Reviews: what was not judged is not counted; a drill of one's own mistakes | decisions.md; lanes `misplay-review`, `misplay-drills` |
| Simulated games are never the person's; Ai's logged games never score it | **New**, decisions.md; lanes `ledger-records`, `match-series`, `ai-predict` |
| A side deck chosen by evidence alone | Lane `side-chooser` |
| Present: colour in `paint/`, sane sizes, takes stay here, never the bundled OpenH264 | present.md, decisions.md; lanes `present-*`; `neue-takes`' tests |
| Present begins in the app's look; Restyle never touches content | **New**, decisions.md; lane `present-themes`; `--test present_with_ai` |
| World: one door, one reducer, Python the person's; instruments first | world.md; the last **new** there; `neue-script --test shut_in` |
| World: Ai never takes the front; only its face moves | The first **new**, decisions.md; lane `world-focus`; the second there already |
| Shootout: only answers rate; Ai's apart; trust by held-out hands | **New** but for the last, decisions.md; lanes `shootout-*` |
| A course: the person's browser, pace, no typing or buying; its exam kept back | decisions.md; `--test study`; lanes `course-*`; `neue-lanes --test insight_law` |
| The Lounge: only a view leaves; a limit on all; Ai's seat and talk apart | lounge.md; the last **new**, decisions.md; `--test lounge_ai`; lanes `lounge-*` |
| The Mapper never ranks beforehand; a network only orders, by its gate | **New**, decisions.md; `--test training`; lanes `mapper-*`, `train-*` |
| Two decks are compared on the same hands; "unrated", never a number | **New**, decisions.md; lanes `mapper-compare`, `shootout-results` |
| A change Ai chooses is a proposal | **New** as a decision; lane `ai-proposals`; `--test tools_guards` |
| Verified only by a run, on this version; taught by the person's press | **New** as a decision; lanes `ai-line-check`, `ai-playbook` |
| A number carries its proof; a script is no proof | ai.md, world.md (the script **new**); lane `ai-evidence`; `--test recheck` |
| Effects only for cards asked for, cost said | **New**, decisions.md; `--test effects_asks`; lane `fx-library` |
| Count by card; unknown is not illegal; rules in force; Genesys | builder.md; the middle and the last **new**, decisions.md; lanes `card-identity`, `legality`, `deck-rules` |
| Tiers, ceilings, a call judged by every tier, what only the person does | ai.md; `--test tools_law`; lane `ai-tiers` |
| Raw threads; folders out of the diagnostics; a table's words bounded; the door's address | `neue-kit --test law`, `neue-host --test planted`, lanes `duel-host`, `lounge-gate` |
| Crews: the supervisor is code; limits never in a prompt; profiles | crews.md; a profile never looser: **new** there; lanes `crew-engine`, `crew-profile` |
| Claims are all or nothing; a deck, undo and the window never a task's | **New**, crews.md; lane `crew-claims`; `neue-ai --test crews` |
| Taint means Keep, the crew's lead too | crews.md, the last half **new**; `neue-ai --test crew_outside`, `--test crew_reviews` |
| A provider's fields go back to it alone | ai.md; lane `ai-wire` |
| A deck's brain: one list, one way out, merges, Sleep, admitted code, blind work | storage.md, crews.md; blind work **new**, ai.md; `--test tools_guards`, `neue-ai --test sleep`; lanes `ai-brain`, `ai-code` |
| The remote: both sides pinned, signed after the owner's yes | crews.md; `neue-net --test remote`, `neue-ai --test remote` |
| One release at the end for W and O | Left out: it was that autumn's |
| Seminars | **New**, decisions.md; `--test seminars`; lane `seminars` |
| Heavy Swarm: off, drafts apart, gates first, one desk, outside needs two | crews.md, decisions.md (off and one desk **new**); `neue-ai --test swarm`; lanes `swarm-*` |
| The site is the person's click alone; what its page never carries | CLAUDE.md's laws, `neue-lanes --test site_law`; what it carries **new**, decisions.md |
| Claude at the desk: off, keys, doors, lock, envelope, exception | operator.md, decisions.md; `neue-operator --test law`; lanes `operator-*` |
| The 30 days; kai's own taps; look for improvements | The first two **new** as decisions, the third there too; lane `operator-decisions`. The taps had no law here: a row in `--test crews_law` now |
| Text from outside in an envelope | CLAUDE.md, ai.md; lanes `web-guard`, `web-text` |
| Where the holders' code lives; imports by name | Each area's table. Kotlin's class names: left out. Imports: left out, a matter of Kotlin's names |
| One list per fact | **New**, CLAUDE.md; lane `duel-vocabulary` for the duel's letters |
| Faster means the same pixels; nothing asks for frames at rest; work off the window's thread | The first **new**, CLAUDE.md; kit.md, builder.md; `neue-host --test rest`, `neue-lanes --test rest_law` |
| Stored data outlives versions | CLAUDE.md, storage.md; `neue-store --test old_shapes`, `--test kotlin_backups` |
| The Mac's builds unsigned | decisions.md; its menus: lane `desk-menu-bar` |
| Classic; the play stage's rules; its packages | Left out: `docs/classic/` keeps them, and they were for a stage that is gone |
| The 3DS port is retired, its tags read as another app's | release.md; lane `app-version` |
| Names rank above texts; the scope in the query; no index | **New** but for the last, decisions.md; lanes `effect-matching`, `search-query`, `card-index`. "No index": left out, it is how and not what |
| "mt" | **New**, CLAUDE.md |
| Data formats; the payload's unknown keys pass through | `docs/formats/`; lanes `deck-file`, `ydk` |
| Debugging: the log, the crash file, the traces with no word of a conversation | `docs/release/CRASHES.md`; `neue-ai --test talk`, `a_trace_holds_no_word_of_the_conversation` |
| ICU's braces; `return@` out of an inline lambda | Left out: Kotlin's and Java's |

# The night of 26 December: days, pictures and the switch's three scripts

- **Drawing the World's pictures again**: on `library-tablet` and `study-tablet` stands "6 new pages · Open", or it does not. It is the note of
  a page made while the shot was drawn, and neither is a fault. `home-tablet` sorts its boards by the millisecond, so the studio may lay those of
  one millisecond in another order: draw it again until they stand as Rust has them.
- **Another day**: a kept answer may not hold the day it was written, nor the letters a moment has in it (a world's name is its moment in base 36). To
  try one, move the clock and the files' dates together by a small library loaded before the program: a file kept for a week is too old
  otherwise, and that is the trial's fault.
- **Kotlin's words for a place in Settings** are asked for in one way alone, `places::as_the_studio`. A second one, in the test itself, stopped
  `true-words.sh`, which knows that one; it stops at any other now and says where.
