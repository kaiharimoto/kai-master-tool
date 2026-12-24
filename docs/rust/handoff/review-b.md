# review/b: reviewer B

**Part**: R6.7, R6.8, R7.6, R7.8, R7.12 and R7.14 ([the brief](../../harness/briefs/review-b.md)).

- **Machine**: JDK 21 and Rust 1.97. Android's SDK licence waits for kai: do not install the SDK or accept it. `:core`'s tests
  run without it (`-Pmastertool.android=false`, `ANDROID_HOME` unset); the lead starts CI for `:neue`'s tests. Maven answers
  429 at times: wait a minute or more and run Kotlin again.
- **The Kotlin patch** (desktop 1.3.2, Android 1.5.8): read, and my word given to the lead on `0bb9bc0bd`, subject to CI. Findings
  went by message.
- **Next, in the lead's order**
  1. B643 on `release-prep/installs`: `c94041bb6` with `19dd7218` was read and sent back; its builder has the list. Read the new
     hash, and ask the lead for `UnreadDocumentsTest` in CI.
  2. `hunt/ai`'s Rust half, and the wrong ports not yet run of the lanes held to the last digit: `harness-lab` (one survivor,
     "a price not known written as null", to be run alone), `ai-trials`, `ai-video`, `field-words`.
  3. R7.8e, then R7.8b, on `rust-work/r78a`.
- **For the patch after**: `4a916a78d` only with `4a1f42808`; then `4767850be`, `22237b55c`, `cca6c4c32`, `3d7115195`, `f605df4e4`
  in that order; `05087b535`; B643 when it holds.
- **Small, still open from R6.7a**: `ai/video` reads three answers with `json::parse`, which takes a key without quotes, where
  Kotlin refuses it (`gemini_video.rs` `read` and `names`, `you_tube.rs` `title_of`).
