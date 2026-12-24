# review/b: reviewer B

**Part**: R6.7, R6.8, R7.6, R7.8, R7.12 and R7.14 ([the brief](../../harness/briefs/review-b.md)).

- **Machine**: JDK 21 and Rust 1.97. Android's SDK licence waits for kai: do not install the SDK or accept it. `:core`'s tests
  run without it (`-Pmastertool.android=false`, `ANDROID_HOME` unset); the lead starts CI for `:neue`'s tests. Maven answers
  429 at times: wait a minute or more and run Kotlin again.
- **Desktop 1.3.2 and Android 1.5.8**: built from `0bb9bc0bd` with my word. All of `:core` passed on it (5,217).
- **`hunt/ai`'s Rust half**: passed at `f20cfe420` merged with this branch (333 lanes with 0 differing, wrong ports 423 of 423 in
  eleven lanes, tests, clippy, fmt). Its later Kotlin is critic A's.
- **Next, in the lead's order** (24 December, 05:55 UTC)
  1. R7.8e passed at `e5ec29429` and is joined; its record is in [R7.md](../R7.md#r78e-ais-face-chessy-and-the-takeover-drawn).
  2. R6.7b whole, now at `4472d03b1` on `rust-work/r64b-studying` (critic A has read it: it only needs running). Its builder
     asks that the gate wait for their word. At `f97ea20fb`, before it: Kotlin's answers, clippy, fmt, stale, coverage, deps,
     the builder's picture, and 385 lanes with 0 differing, with `ulp.sh` too. One test of `neue-net` failed for a race of
     its own, mended since. Random inputs 61250 to 61499: 133,263 cases, 0 differing. 61000 to 61249 are refused before they
     are compared: a shaken Terminal line holds `/home/`, which the check for private folders takes for a real one.
  3. B669 to B672 passed in Kotlin at `a5d084e74`. The Rust half is read; its tests need a run once it is merged.
  4. R7.14, R6.7f and R6.8b's first pieces, as the lead sends them.
- **For the patch after, passed** (oldest first): `255b103b1`, `e858d328a`; `c94041bb6`, `d99f557dd`, `5bbd0f53e`, `173a977bd`;
  `c4a161be5` (B318); the Kotlin of `52f57b6f7` (B521: CI must compile it). `:neue` whole passed on `173a977bd` (739, its builder's
  run). **By reading only, not run**: `4a916a78d` with `4a1f42808` and `61e9a2288`; `4767850be`, `22237b55c`, `cca6c4c32`,
  `3d7115195`, `f605df4e4`, `05087b535`.
- **Small, still open from R6.7a**: `ai/video` reads three answers with `json::parse`, which takes a key without quotes, where
  Kotlin refuses it (`gemini_video.rs` `read` and `names`, `you_tube.rs` `title_of`).
