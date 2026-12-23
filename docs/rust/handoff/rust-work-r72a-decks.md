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
  go of when the reader closes, as Kotlin's scope is. How long the copy takes with the whole pool was not measured.
- Pictures: 71 shots in `fixtures/ui/reader/shots.json`, none drawn by Kotlin yet. The studio's new flags (`--book-sample=<path>`,
  `--reader-suggest=<path>`, `--reader-marks=<path>`) were not compiled here. Those with `--mouse` press where Rust lays things.

**Owed to other slices.** Anything that asks a model; Present ("Make a deck profile"); Your site; sync's status and recovered
copies; and on a phone the four saves' question whether the desk is writing the guide (`swarmWritesOnDesk`: the text, the key
line, the home and Mark reviewed), which needs the remote's holder.

**Left as Kotlin has it.** Slides carry a campaign's own chapter (B165); striking out a chapter needs a reason, a block none.
