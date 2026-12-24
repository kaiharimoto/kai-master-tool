# Handoff: reviewer A (`review/a`)

Written 2026-12-23, last on 24 December at 14:40 UTC. The brief is `docs/harness/briefs/review-a.md`.

**Next, in order**

1. **r78a**, Ai's own seat at the table (`rust-work/r78a`, session_01Sk61mTtQ4MgHdkcRg1rL2t): only what its builder pushes after
   `e1e57594d`: hunt/ai's three musts and the tests for the sixteen planted mistakes that got past.
2. **R7.2c**, every card's full-size picture (`rust-work/r72a-decks`, at `7da3ca28e` and never the branch's tip): read, three faults
   found and rightly mended. Its Android half was not compiled by its builder.
3. **The Lounge** is joined at `5108f95ca`. "Combos" on a friend's page is with its builder (session_01Sk61mSGfhQgR9PgMRTFBx3).

The lead runs the whole suite over each batch: here it is reading, planted mistakes and the slice's own tests.

**To build the friends' page here**: `rustup target add wasm32-unknown-emscripten` inside `rust/`, and emsdk 4.0.23. GitHub's own copy is
out of reach; the image `emscripten/emsdk:4.0.23` on Docker's registry holds it under `emsdk/`, in its second layer.

**When a gate is run with `CARGO_TARGET_DIR`**, look at what is under `rust/target` too: `ulp.sh` once asked an old program there.

**`usability/first-deck`** at `14b7a9319`: read in both apps, no fault. It waits for the end of the rewrite; the lead has what its
merge must mind.

**The tests of merged pages**, `review/a-tests`: `tools/mistakes/pages.py` (its README has how). The lead has all of it up to
`5dd93ae26`; `e75d8983d` adds five for the guide's reader.

**The machine.** If Maven Central answers 429, run `tools/rewrite/maven.sh`. A Gradle build of
`:neue` and two Rust builds at once run out of memory.
