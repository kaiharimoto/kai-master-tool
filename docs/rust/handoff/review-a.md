# Handoff: reviewer A (`review/a`)

Written 2026-12-23, last on 24 December at 23:30 UTC. The brief is `docs/harness/briefs/review-a.md`.

**Nothing is waiting here.** What was read last, each with the lead's answer sent:

- **r78a** to `aa76e56a3` (joined): Ai's seat, the fact-check, B452 to B454.
- **r713** to `3dbf919fb`: yes. Its builder (session_01Sk61mSooCzY55RBquYXHqC) has four mistakes that no test sees. Open in Kotlin:
  `PlaybookSeries.kt` keeps its plan after a run, so Start again judges a second attempt at the first one's bar.
- **r712**: the data folder in Android's Files app alone, `de95eb448`, `afc9e9e07` and `7d370c9e5`: yes, by reading, no device. Its duel
  voice, seminars and takes were not read here, and the merge `df686e3e8` holds changes of its own.
- **hunt/duel**, the Lounge's seat rule at `4579c4a8d`: no fault in the rule; hunt/pages read the rest. Two
  choices it left open were settled at 18:11 UTC by Claude in kai's main chat, to whom kai had handed them: a player whose held seat ran
  out counts as having left, and a watcher who has seen both hands takes no empty seat in that duel. `4579c4a8d` allows both, so both
  are still to be built and read. To mind in reading: whoever enters a room that shows both hands sees them at once, so there nobody new
  can take a seat until the duel is over; a room that shows only what is face-up is as before.

The lead runs the whole suite over each batch: here it is reading, planted mistakes and the slice's own tests.

**To build the friends' page here**: `rustup target add wasm32-unknown-emscripten` inside `rust/`, and emsdk 4.0.23. GitHub's own copy is
out of reach; the image `emscripten/emsdk:4.0.23` on Docker's registry holds it under `emsdk/`, in its second layer.

**When a gate is run with `CARGO_TARGET_DIR`**, look at what is under `rust/target` too: `ulp.sh` once asked an old program there.

**`usability/first-deck`** at `14b7a9319`: read in both apps, no fault. It waits for the end of the rewrite; the lead has what its
merge must mind.

**r64b-studying**: `39f7bb6b6` yes. `110433e9a` (input methods) not yet: a word begun in one field ends in the next one that has the
keys. Its builder (session_01Sk61mPrgGJ64LtPkd3Pfbu) has how to see it.

**r76b**: `307b130d4` yes (no phone timed). `da2b260ee`, Chessy's small copies, is being read.

**Ai's writing tools** were given every small mistake at once: 3,887 tried, 3,258 noticed, 498 past, 131 never reached. Most of the 498
are words and limits. Those that could lose something of the person's are held now by `tests/tools_keep.rs` and the tests in
`src/tools/files.rs`. Not held, since no test can come between: a guide or its suggestions changed by another while a tool writes, and
the deck changed while a lesson is kept.

**The tests of merged pages**, `review/a-tests`: `tools/mistakes/pages.py` (its README has how). The lead has all of it up to
`5dd93ae26`; `e75d8983d` adds five for the guide's reader.

**The machine.** If Maven Central answers 429, run `tools/rewrite/maven.sh`. A Gradle build of
`:neue` and two Rust builds at once run out of memory.
