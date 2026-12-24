# Handoff: reviewer A (`review/a`)

Written 2026-12-23, last on 24 December at 01:00 UTC. The brief is `docs/harness/briefs/review-a.md`. Slices: R7.3,
R7.5, R7.7, R7.8b, R7.9 to R7.11 and R7.13. R7.12 is reviewer B's since this evening.

The gate held whole for R7.13 (at `da63fde00`) and for R7.9a (at `8afc6e36c`), and the lead has both.

**R7.13, the rest of the builder** (`rust-work/r713`, session_01Sk61mSooCzY55RBquYXHqC): read, mended, merged here at `62ad6a12a`
with its record and its tick. Its branch goes on with R7.8b.

**R7.9a, the guide's reader** (`rust-work/r72a-decks`, session_01Sk61mR8rsYnL4DtPZLxGcX): read, mended, merged here over R7.13 at
`ea90561ce`, with its record and its tick. Seven files met R7.13's; `Dialog::whole` is the reader's (it answers a `Node`), and an
export's `Goods` shares the pool instead of copying it. The lead has Kotlin's pictures of it, and its builder lays them beside
these on top of `ea90561ce`.

**R7.5, the Mapper's page** (`rust-work/r62-book`, session_01Sk61mS3JJ3FNqYVk5dA9Nt), read whole at `6a8442061`; its
builder says when it is whole.

- Read since, to `a68ca31ba`: stress, puzzles, compare, ratios, series, the Effects app, the goldfish, the training.
- With its builder, none mended yet: a damaged `run.json` ends the app (B644); the Starters tab takes 130 ms a layout and more,
  the Library tab 235 ms with 1,500 written; a training round maps on one thread, and one ended by the app's close leaves its
  stop file; an unreadable ladder fails every run of the Mapper; and small ones, all in my two messages of this night.
- **Next**: when it pushes, read the mending, plant mistakes, then merge, gate and record as the others. Its lanes are
  `duel-stores` and `mapper-replay`.

**R7.11, zen and the foil** (`rust-work/r710a-sync`, session_01Sk61mTmyMCEQuyTVfTrVeA), read whole at `f4137606a` but for its
screen reader and the deck's name in the bar, which the usability session reads.

- With its builder: another button pressed during a carry in deep zen leaves the cards held; waking does not close the
  groups' pieces.
- 150 mistakes planted at `f4137606a`: 61 noticed, 77 got through, 12 never reached. Its builder has the list.
- Read since, to `22c900f04` (R7.13 merged in, the groups on their rows): one fault, the panel's New group seeded with the
  chosen card.
- **Next**: it sends a hash with the mending and R7.9a taken in; read that, plant again, merge, gate, record. Both have a
  `tests/reader.rs`, the guide's here and the screen reader's there.

**R7.8b, Ai's panel** (`rust-work/r713`, the builder of R7.13), mine, read whole at `e74497125`: eleven faults with its builder,
seven of them shown by tests. **Next**: its hash with the mending, then my own mistakes.

**R7.10c, the Lounge** (`hunt/duel`, session_01Sk61mSGfhQgR9PgMRTFBx3), read whole at `60865a609`: five faults with its builder. One
is with the builder by message alone until it is mended. 186 mistakes planted: 78 noticed, 91 got through, 17 never reached; its
builder has the lists. **Next**: its hash with the mending. `tools/lounge/walk-rust.sh` and the gate are not run on it.

**`usability/first-deck`** at `14b7a9319`: read in both apps, no fault. It waits for the end of the rewrite; the lead has what its
merge must mind.

**The tests of merged pages**, `review/a-tests`: `tools/mistakes/pages.py` (its README has how). The lead has all of it up to
`5dd93ae26`; `e75d8983d` adds five for the guide's reader.

**The machine.** If Maven Central answers 429, run `tools/rewrite/maven.sh`. Android's tools are in `/opt/android`. A Gradle build of
`:neue` and two Rust builds at once run out of memory.
