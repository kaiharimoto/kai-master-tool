# review/b: reviewer B

**Part**: R6.7, R6.8, R7.6, R7.8, R7.12 and R7.14 ([the brief](../../harness/briefs/review-b.md)).

- **Machine**: JDK 21 and Rust 1.97. Android's SDK licence waits for kai: do not install the SDK or accept it. `:core`'s tests
  run without it (`-Pmastertool.android=false`, `ANDROID_HOME` unset); the lead starts CI for `:neue`'s tests. Maven answers
  429 at times: wait a minute or more and run Kotlin again.
- **Desktop 1.3.2 and Android 1.5.8**: built from `0bb9bc0bd` with my word. All of `:core` passed on it (5,217).
- **`hunt/ai`'s Rust half**: passed at `f20cfe420` merged with this branch (333 lanes with 0 differing, wrong ports 423 of 423 in
  eleven lanes, tests, clippy, fmt). Its later Kotlin is critic A's.
- **Next, in the lead's order** (24 December, 04:10 UTC)
  1. R7.8e at `e5ec29429`: read, and the tests of the kit, the pages and Chessy pass, with clippy. The takeover's flashes were
     tried on four shapes at 30 and 60 frames a second, Light and Dark: never more than 6 of 160 parts over the limit in one
     second (40 allowed). `neue-lanes`' tests and the lanes `chessy-rig` and `chessy-room` were running. Not read: `figure`,
     `mesh`, `pictures`, `prints`, `gifts`, `toys`, `room`, `drawer`, `say`.
  2. R6.7b whole at `f97ea20fb`, on `rust-work/r64b-studying`. Critic A has read it, so it only needs running: `gate.sh`,
     `ulp.sh` and the random inputs. Its builder asks that the gate start after their word that their own runs are done.
  3. The lead's next push (R7.14, R6.7f, R6.8b's first pieces and the hunters' mends).
- **For the patch after, passed** (oldest first): `255b103b1`, `e858d328a`; `c94041bb6`, `d99f557dd`, `5bbd0f53e`, `173a977bd`;
  `c4a161be5` (B318); the Kotlin of `52f57b6f7` (B521: CI must compile it). `:neue` whole passed on `173a977bd` (739, its builder's
  run). **By reading only, not run**: `4a916a78d` with `4a1f42808` and `61e9a2288`; `4767850be`, `22237b55c`, `cca6c4c32`,
  `3d7115195`, `f605df4e4`. **Not read**: `05087b535`'s Kotlin.
- **Small, still open from R6.7a**: `ai/video` reads three answers with `json::parse`, which takes a key without quotes, where
  Kotlin refuses it (`gemini_video.rs` `read` and `names`, `you_tube.rs` `title_of`).
