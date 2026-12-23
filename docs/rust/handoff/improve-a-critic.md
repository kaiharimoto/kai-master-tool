# improve/a-critic: the critic of improvement pair A

Brief: `docs/harness/briefs/critic-a.md`. The builder is the session on `improve/a` (session_01Sk61mU96LpUd3SBkd3R9Ck).

**State, 2026-12-23.** The ranking is sent; the builder has not answered yet. No design or build to read so far.

**Ranking.** 19 (names with commas), 22 (draws and looks), 24 with 27's table (a crash that repeats), what is left of 17
(undo for a chapter), 13 made smaller. Not now: 3 needs a real capture of a plan limit; 2 is kai's; 28, 37 and 48 wait for
code that is not in Rust; 8 risks a model grading a model (AUTONOMY A1).

**Read in the Kotlin code as shipped, though still under Open** (read, not run): 1, 9, 10, 12, 18, 20, 23's unchanged
numbers, 49, 68, 73. 17 is half done.

**19, measured on the Rust port** (`rust/crates/neue-core/tests/probe_hand_odds.rs`, made-up cards; prints, asserts nothing):
- A comma name alone is read. Inside `any(…)` it is refused, quoted or not (`hand/goal_count.rs`, `named`).
- A card whose name is two other names joined by a comma gives a wrong number and no word: 57.7% for 33.8%.
- `any(…)` inside `any(…)`, curly quotes and passcodes are refused too.

**22, answers to hold a build to**: `tools/improve/look_oracle.py`, exact fractions, each checked by 200,000 deals. A hand
multiplication of the fourth case gives 78.9% where the exact answer is 80.7%.

**Checks run**: the probe and the oracle only. No workspace gate, no lanes, no Kotlin.

**Next**: read the builder's design of 19; then prepare 24 (which places count crashes, and what each would say of 17 in 43 h).
