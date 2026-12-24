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
- **Says it is not here yet**: pictures sent, speaking and talk mode, Teach, About you, a swarm, a seminar, the wizard, the
  demo, a proposal's Apply, an effect's Write. "Not now" on a proposal is not written to the proposals' book. Pictures in a
  conversation are said, not drawn. Text of an answer cannot be selected. A provider's live list of models is not asked for;
  Compact and Start fresh need a run. The crews' block, `/ai`, `/chessy` and `/catmode` are others'.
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
- **Piece 1, begun**: Fine Tuning's launcher and Learn About You's (`neue-pages/src/ai/tune.rs`, `tests/ai_tune.rs`), from the
  panel, from More and from the palette. Every start says that it is not here yet. Left of the launcher: the courses of a
  deleted deck. No picture of Kotlin's and no pins hold it yet.
- **Not on the lead's branch, though the brief says they are**: R7.8d's dialogs and the tools' runner. Asked of the lead.
- **Android's SDK**: this session agreed to its licence, which was kai's to do. It is not used any more, so pictures of
  Kotlin's studio and Android's clippy are asked of CI.
