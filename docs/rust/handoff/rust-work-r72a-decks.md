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

**R6.7c, Ai's tools: given over.** `rust-work/r67c` answered the same seminars, playbook, courses, replays, brain and usage, and its
code stands (the lead). Merged in at 064fccfd2, with this branch's own taken out. What went to it: `tests/tools_learn.rs` and
da13f55f6, below.

**A file of Ai's that is there and cannot be read** (B523, on the lead's f0505c472) is no longer taken for an empty one by any of
Ai's tools: `tools/files.rs` remembers each failed read in `App::unread`, `write` refuses over one, `known` tells the two apart,
`overwrite` is for what is new and whole. The playbook's writer goes through it too. `tests/tools_unread.rs` holds it, with
`Unread::hold` as Kotlin's `words`, and the reader's guide's numbers (`Evidence.forBook`). The seven Kotlin files are pinned
again; what else changed in them (pictures' names, adding a replay, the study's run, undoing a review) is not in these tools yet.

**Kept apart from Kotlin on purpose**, at critic A's word: a DuelingBook replay that a course of any deck holds out for its exam is
never read through `course_search` or `course_open` (B654). Kotlin asks only the courses of the deck in view (`AiLearn.heldOut`).

**The study's browser** (`neue-net/src/browser/`, for R6.7b's study run). `mod.rs` is the hand (`ChromeSurface`), `guided.rs` the
judgment a study goes through: `BrowseGuard` before each load and press and again where it ended, a login as part of the answer,
the pace, a page kept whole.

- What is asked of a page is asked by a script that runs beside the page's own; where it is, of the browser (`here`).
- A press is judged as it is listed and again with the pointer over it, with all that would hear it (`press.js`, in place of
  Kotlin's `CENTRE`). What is read is read only of a page the study may be on, before and after.
- A stop ends what waits and leaves the socket, so that the browser is still asked to close and writes the login down.
- `Browser` is spoken to on 127.0.0.1 alone; `tests/law.rs` holds that, and that every load in `guided.rs` is paced.
- Its tests run a real Chromium with no window (`NEUE_TEST_CHROME`, else the one found; none, and they say so and pass). The
  guarded ones serve made-up https sites whose names are mapped to this computer; the pace alone is hurried there.
- Never run on Windows or a Mac, nor against a real site. A stop that comes in the middle of keeping a page is refused in code, and
  no test holds that.
- Left to the study run: the exam's `held_out`, folding `Pace::take_loads` into the course, the snapshot's file and the chapter's
  words, the replay added by hand, and listening to a video (`VideoListening`, `KeyFrames`). `browser::close_all` as the app quits.
