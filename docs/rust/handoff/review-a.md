# Handoff: reviewer A (`review/a`)

Written 2026-12-23, last at 19:45 UTC. The brief is `docs/harness/briefs/review-a.md`. Slices: R7.3, R7.5, R7.7, R7.9 to
R7.11, R7.13, and R7.12 for reviewer B.

**R7.9a, the guide's reader** (`rust-work/r72a-decks`, session_01Sk61mR8rsYnL4DtPZLxGcX), held.

- At `efa156dc6` the first eleven faults and the lead's four are mended, and 44 of 60 planted mistakes are noticed.
- Owed: an export fetches the pictures it has not got, or says how many are missing; tests that what `swarm-` chapters hold
  stays out of the HTML and the PDF; the other tests in the list its builder has.
- **Next**: read those, plant again, merge on the lead's newest commit (`Item::margin` is `Item::alone` there), have Kotlin
  answer again (it touches `app/studio`), floors, gate, `R7.md`, `REMAINING.md`.

**R7.12, hearing and sounding** (`rust-work/r712`, session_01Sk61mQpwNE151UNGq26kpM), read whole up to `af069df14`.

- Three faults with its builder, each shown by a test: half a command written out when a device stalls; a model's download with
  no ceiling; the third of three listeners in a row opens while the first still holds the microphone.
- Mistakes: 40 of 45 by hand in `neue-sound` noticed; 232 of 246 in `ai/voice` by the lanes. None that got through needs a test
  but, perhaps, `Mic::shut`.
- Not run: `neue-devices`, Android, the gate. The gate needs `libasound2-dev`, `clang` and `cmake`: all three are here now.

**R7.5 comes after**, on `rust-work/r62-book` after `b3915b445`: its builder writes when a piece is ready.

**Done**: the hand card's menu (merged by the lead). R7.3d read, no fault; the lead merges it.

**The tests of merged pages**, `review/a-tests` at `83ee11462`: `tools/mistakes/pages.py` (its README has how) and three tests
for mistakes it found. 120 tried: 68 noticed, 47 through, 5 never reached. Not offered yet: no whole gate was run there.

**The machine.** If Maven Central answers 429, run `tools/rewrite/maven.sh`. Android's tools are in `/opt/android`.
