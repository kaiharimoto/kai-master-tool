# Handoff: reviewer A (`review/a`)

Written 2026-12-23, last on 25 December at 04:10 UTC. The brief is `docs/harness/briefs/review-a.md`.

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

- **r64b-studying** `5d65b08bf`: not yet. Ctrl F, Ctrl I, Ctrl F, then typing: the words go to Ai's message (`set_open` lets no field go).
- **r72a-decks** `c7227a3e2`: not yet (Siding's Back leaves Format on another web). `3313f3ba1`, Prep in Kotlin: yes.
- **release-prep/installs** `901cd7614` and `5c0a32309`: yes for the desk; Android by reading.
- **bb350779e fails a test alone**: `lounge_guest` `a_friend_comes_in_…`: M on a friend's page speaks of a microphone since the duel's came in.
- **A player cut off for over three minutes** may sit down again (`4fd81f53a`): the lead's decision of 25 December, against the pick told at 18:11;
  kai is to be told of it.
- **Next**: r72a's Siding when it comes back; `usability/practice` B921 and B922; `r67b-apps` B10, B11 and B5.
- Two tests here hold what no test saw: a closed window keeps what was half written, and who is told that their Lounge seat went.

The lead runs the whole suite over each batch: here it is reading, planted mistakes and the slice's own tests.

**To build the friends' page here**: `rustup target add wasm32-unknown-emscripten` inside `rust/`, and emsdk 4.0.23. GitHub's own copy is
out of reach; the image `emscripten/emsdk:4.0.23` on Docker's registry holds it under `emsdk/`, in its second layer.

**When a gate is run with `CARGO_TARGET_DIR`**, look at what is under `rust/target` too: `ulp.sh` once asked an old program there.

**`usability/first-deck`** at `14b7a9319`: read in both apps, no fault. It waits for the end of the rewrite; the lead has what its
merge must mind.

**r64b-studying** to `8f6e47360`: yes. **r76b** to `0d796f8c6`: yes; its picture tests pass with AVX-512, with AVX2 alone and with neither
(`SkOpts::Init_skx` and `Init_hsw` made to return at once in the built programs). **release-prep/installs** at `ef6e9bedb`: yes, nothing of it run
on Android.

**Ai's writing tools** were given every small mistake at once: 3,887 tried, 3,258 noticed, 498 past, 131 never reached. Most of the 498
are words and limits. Those that could lose something of the person's are held now by `tests/tools_keep.rs` and the tests in
`src/tools/files.rs`. Not held, since no test can come between: a guide or its suggestions changed by another while a tool writes, and
the deck changed while a lesson is kept.

**The tests of merged pages**, `review/a-tests`: `tools/mistakes/pages.py` (its README has how). The lead has all of it up to
`5dd93ae26`; `e75d8983d` adds five for the guide's reader.

**The machine.** If Maven Central answers 429, run `tools/rewrite/maven.sh`. A Gradle build of
`:neue` and two Rust builds at once run out of memory.
