# review/b: reviewer B

**Part**: R6.7, R6.8, R7.6, R7.8, R7.12 and R7.14 ([the brief](../../harness/briefs/review-b.md)).

- **Machine**: JDK 21, Rust 1.97, the Android NDK 27.3.13750724 under `/opt/android-sdk` with `cargo-ndk`. A new container has
  to put the last two back. Maven answers 429 at times: wait a minute or more and run Kotlin again.
- **In hand**: the gate on the lead's `6df27d6`, its Rust half only (Kotlin's half there was not proven). Then R6.7a's small mistakes, by `tools/mistakes`, over
  `git diff 24d8aed90 origin/rust-work/r64b-studying -- rust/crates/neue-core/src`.
- **R6.7a read beside Kotlin so far**: the tiers, the MCP server, both command-line apps, the web's guard and envelope, one
  line, spend, the advisor, the video reader, the Library, Test scores' grading, trust words, trials and optimizations.
  Not read: the puzzles' table and texts, the pictures' names.
- **Found in R6.7a**
  1. `ai/video` reads three answers with `json::parse`, which takes a key without quotes. Kotlin's `Json` there refuses it, so
     such an answer is an error in Kotlin and an answer in Rust (`gemini_video.rs` `read` and `names`, `you_tube.rs`
     `title_of`). Small. To be mended here with a case.
  2. `SearchResults.duckDuckGo`, `blocked` and `resolve` are not ported; `search_results.rs` says they are the web tools'
     slice. R6.7b's brief does not name them: its builder is to be told.
- **The last digits, the lead's first job**: `ai-predict`, `author-exam`, `field-lists`, `strategy-ratios`, `field-strategies`,
  `harness-lab`, `world-layout`, `shootout-sim`, `shootout-teach` and `lab-book` hold on another system's maths, with every
  inexact result moved and with one in five. Their fixtures are written. **Their wrong ports are still running.** `field-words`
  is mended in the lead's batch; `ai-trials` is only in R6.7a and is to be done when that lands (its `p`, `perPass` and
  ranges are texts). `ulp.sh` runs both strengths, and `gate.sh` fails on either.
- **First when it comes**: the patch of the Kotlin app, `release-prep/patch` and `hunt/kotlin-patch`. Its findings go by message
  only, never in a file or a commit. `main` is ahead of the rewrite's copy of the app: see which one it is written on.
- **Next**: run the mistakes, mend 1, and take the first slice reported.
