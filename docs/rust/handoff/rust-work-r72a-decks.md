# R7.9a, the guide's reader (`rust-work/r72a-decks`)

**Done.** The reader over the window, custom homes as words and pictures, marks, the editors, Editor Suggestions, Update guide
and the Review Center, other decks' guides, the exports. Code: `rust/crates/neue-pages/src/reader/`, `neue-store/src/guide_art.rs`.
All that the lead and reviewer A sent is mended, each with a test; the last word on it is reviewer A's.

**What to know before touching it**

- `Reader` is a dialog that stands over the whole window. Dialogs over it talk to it through `shelf::Books` (`asked`, `jump`,
  `picked`), and it answers in `settle`, after the next layout.
- Rows are laid out once a `Key`, measured with their pictures left out, and only those in sight are made. Whatever changes a
  row's height must `touch` its block, or the page jumps.
- Every save reads the file again and keeps what it does not know. The person's side of suggestions is written in
  `suggestions.rs` alone.
- Files and pages are made on a thread (`exports.rs`, `work.rs`) from `Goods`, a copy of what they need. What is under way is let
  go of when the reader closes, as Kotlin's scope is. The copy holds the frame 13 to 24 ms with a pool of 13,500 cards (reviewer A).
- A file or page first waits for the pictures it draws (`faces.need`, asked for by `Host::ask_pictures`), and a card nobody has a
  picture of is drawn without. They are the small renders: Kotlin's full originals come with the art library's slice.
- Pictures: 71 shots in `fixtures/ui/reader/shots.json`. The lead drew Kotlin's 68 (`68404a71e`), and `tests/reader_shots.rs`
  lays each beside ours, every word and the whole window. Three stay undrawn (`at-lookup`, `at-term`, `at-checklist`), for
  Kotlin's refusal of a lookup names a printed card there. Set aside: the ground under the note in `cover-material`, by a few
  steps of 255; on a phone, the words of the builder the reader covers (R7.11).
- What the pictures found is mended, a commit each: the glossary's signs were off, so no Summon was marked; the page moved as Edit
  was pressed; a picture's words stood a pixel off; names a screen reader hears; fields' heights; lines of words at their tops.

**Owed to other slices.** Anything that asks a model; Present ("Make a deck profile"); Your site; sync's status and recovered
copies; and on a phone the four saves' question whether the desk is writing the guide (`swarmWritesOnDesk`: the text, the key
line, the home and Mark reviewed), which needs the remote's holder.

**Left as Kotlin has it.** Slides carry a campaign's own chapter (B165); striking out a chapter needs a reason, a block none.
A card set face down shows its front in the reader, for Kotlin measures its back within the cut it is drawn through
(`DrawingView.kt`, `Tile`); the PDF and the page show the back.

**Reviewed: R7.8a, Chessy's logic** (024b462cc, read again to 13a10ad6e). No fault found. Of 9,272 mistakes planted 8,592 were
noticed, 661 were not and 19 were never reached; the ten gaps worth a case went to its builder. Not looked at: the drawing, and
what came after 13a10ad6e.

**In hand: R6.7c from the end of its table** (`docs/rust/handoff/rust-work-r67c.md`), `rust-work/r67c` merged in at 6422589f6.

| Tools | State |
| --- | --- |
| `seminar_search`, `seminar_read` (`AiSeminarTools`) | answered (`tools/seminars.rs`, `tests/tools_learn.rs`); **not yet held to Kotlin** |
| `playbook_search`, `_read`, `_write`, `_gaps`, `course_search`, `course_open`, `replay_library` (`AiLearn`) | answered (`tools/learn.rs`, `tests/tools_learn.rs`); **not yet held to Kotlin**. `playbook_check` waits for the effects' library and the Mapper (R7.5); Heavy Swarm's units for their campaigns, and are refused as Kotlin refuses one with none running |
| `brain_state`, `brain_search`, `brain_read` (`AiBrainTools`), `usage_status` (`AiUsageTools`) | answered (`tools/brained.rs`, `tools/usage.rs`); **not yet held to Kotlin**. `brain_check` and `brain_measure` wait for the effects, the Mapper's page and the duels' records, the insights with them; a crew's budget for the crews (R6.7d) |
| `course_state`, `_chapters`, `_read`, `_notes`, `_replays`, `_cards`, `notes_coverage`, `replay_read`, `replay_notes` (`CourseStudies.tool`) | answered (`tools/studied.rs`); **not yet held to Kotlin**. The browser's, `course_page_save`, `_pictures` and `_frames` wait for the study's browser |
| The rest of the brain, code, sleep, usage, crews, schedules, a word to Claude, videos | not begun |

This session cannot write a fixture (no Android SDK, and nobody's is used until kai has answered on its licence): CI's writes it. In `ToolsFixtureTest.kt`:
`@Test fun theSeminars() = held("seminars") { play(DeckToolScenes.cards, SeminarToolScenes.scenes, whole) }` and
`@Test fun whatADeckIsLearnedWith() = held("learn") { play(DeckToolScenes.cards, LearnToolScenes.scenes, whole) }` and
`@Test fun aDecksBrain() = held("brain") { play(DeckToolScenes.cards, BrainToolScenes.scenes, whole) }` and
`@Test fun aCourseStudied() = held("study") { play(DeckToolScenes.cards, StudyToolScenes.scenes, whole) }`; then hold all four in
`tests/tools.rs` with `held("seminars")`, `held("learn")`, `held("brain")` and `held("study")`. The Kotlin scenes were never compiled here.

**Kept apart from Kotlin on purpose**, at critic A's word: a DuelingBook replay that a course of any deck holds out for its exam is
never read through `course_search` or `course_open`. Kotlin asks only the courses of the deck in view (`AiLearn.heldOut`).
