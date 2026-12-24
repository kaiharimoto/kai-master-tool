# Handoff: reviewer A (`review/a`)

Written 2026-12-23, last on 24 December at 05:40 UTC. The brief is `docs/harness/briefs/review-a.md`.

**Held and sent to the lead: `05a391a8e`**, with R7.8b, R7.11 and R7.9a's pictures, over R7.13. The records and ticks are in it.

**Next, in the lead's order**

1. **Under way**: `rust-work/r713` at `235bc2478` taken whole (R7.8b, R7.11, R7.8c and the lead's batch to `bab2efbeb`), with my
   records, two checks mended and Ai's message written as other fields are. Its own gate is running; the note's next change says
   how it ended. `0d49349b0` was my own join of the same things: nobody needs it.
2. `eb02740c3` on `rust-work/r710a-sync` (R7.11's tests and a phone's drawer told as a dialog): read, no fault. Merge it.
3. R7.8d at `6b959d665` on the same branch, to be read. R7.8c on `r713` was read by nobody that I know of; small mistakes are
   still to be planted by hand in `neue-app/src/talk.rs`.
4. R7.10c, below.

**R7.5, the Mapper's page**, is reviewer C's now. Its builder has all that I found, to `a68ca31ba`.

**When a gate is run with `CARGO_TARGET_DIR`**, look at what is under `rust/target` too: `ulp.sh` once asked an old program there.

**R7.10c, the Lounge** (`hunt/duel`, session_01Sk61mSGfhQgR9PgMRTFBx3), read again at `43373ac49`: the five faults are rightly
mended. One more is with its builder by message alone, and no release has the Lounge until it is mended. It waits for R6.7c (from
`rust-work/r67c`) and R6.7f to go in first, each by its own reviewer. Then: its hash, mistakes planted, the merge, and
`tools/lounge/walk-rust.sh`, which nobody has run on it.

**`usability/first-deck`** at `14b7a9319`: read in both apps, no fault. It waits for the end of the rewrite; the lead has what its
merge must mind.

**The tests of merged pages**, `review/a-tests`: `tools/mistakes/pages.py` (its README has how). The lead has all of it up to
`5dd93ae26`; `e75d8983d` adds five for the guide's reader.

**The machine.** If Maven Central answers 429, run `tools/rewrite/maven.sh`. A Gradle build of
`:neue` and two Rust builds at once run out of memory.
