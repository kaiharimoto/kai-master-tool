# Handoff: reviewer A (`review/a`)

Written 2026-12-23. The brief is `docs/harness/briefs/review-a.md`. Slices: R7.3, R7.5, R7.7, R7.9 to R7.11, R7.13.

**In hand: R7.9a**, the guide's reader, `rust-work/r72a-decks`, by session_01Sk61mR8rsYnL4DtPZLxGcX.

- Read whole beside Kotlin at `4e0fedf13`. Ten faults and 38 of 49 planted mistakes that no test noticed were sent to the
  builder in two messages; the four the lead found before are open too. Confirmed by running: the overflow on the largest
  `updatedAt`, the reminder judged once, teaching notes not read again, one name twice in a ZIP.
- **Next**: when the builder sends the mended commit, read the mending, plant again, then merge on the lead's newest commit.
  `Item::margin` is `Item::alone` there, and `shell/mod.rs` conflicts. The slice touches `app/studio`, so Kotlin answers again.

**The tests of merged pages**, on `review/a-tests`: `tools/mistakes/pages.py` tries small mistakes in the pages against
their own tests, as `run.py` does for `neue-core` against the lanes.

**The machine.** If Maven Central answers 429, run `tools/rewrite/maven.sh` (the lead's, Google's mirror, allowed by kai). Here Gradle got
its libraries with `--max-workers=1` and patience. Android's tools are in `/opt/android`.

**The gate**

On the lead's branch at `6df27d667`, and nothing under `app/`, `rust/` or `fixtures/` moved since up to `b54196dce`:

- Kotlin's answers are the committed fixtures. fmt, clippy and Android's clippy are clean. Tests: 111 groups ok.
- Parity: 319 lanes, 48640 cases, 0 differing. Every negative control was noticed. Dependencies and the builder's page pass.
- On another system's maths: 10 lanes differ, the ones `gate.sh` now names as known: ai-predict, author-exam, field-words,
  world-layout, field-lists, strategy-ratios, field-strategies, harness-lab, shootout-sim, shootout-teach.
- The gate was not one run: Kotlin ran beside the Rust half, which stopped at the maths step as `gate.sh` then did. The
  last two steps were run by hand.
