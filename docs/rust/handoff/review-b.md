# review/b: reviewer B

**Part**: R6.7, R6.8, R7.6, R7.8, R7.12 and R7.14 ([the brief](../../harness/briefs/review-b.md)).

- **Machine**: JDK 21 and Rust 1.97. Android's SDK licence waits for kai: do not install the SDK or accept it. `:core`'s tests
  run without it (`-Pmastertool.android=false`, `ANDROID_HOME` unset); the lead starts CI for `:neue`'s tests. Maven answers
  429 at times: wait a minute or more and run Kotlin again.
- **Desktop 1.3.2 and Android 1.5.8**: built from `0bb9bc0bd` with my word. All of `:core` passed on it (5,217).
- **Next, in the lead's order** (24 December, 03:00 UTC)
  1. `hunt/ai`'s Rust half: read at `f20cfe420` and `3faedafd3`, no fault the app can meet. On a trial merge with this branch:
     333 lanes with 0 differing, `neue-core`'s and `neue-lanes`' tests and clippy pass; of the wrong ports of eleven lanes, the 403 of
     the shared build are caught and 20 built alone were running. Critic A and the lead wait for that last word.
  2. R6.7b whole, on `rust-work/r64b-studying` once its builder sends the hash with `f94d4dcc6` merged. Critic A has read it: run the
     whole gate, `ulp.sh` and the random inputs.
  3. R7.8e, `rust-work/r78a` at `20633e69` (one small line is to come). Read: the face, Chessy's stepping, her copies, her room's
     arbiter and clocks, the takeover's clock and the shell's hooks. Not read: `ink`, `takeover_ink`, `figure`, `mesh`, `pictures`,
     `prints`, `gifts`, `toys`, `room`, `drawer`, `say`, `sounds`. One small point, not sent yet: Kotlin draws her copies and her room only
     while Ai is on and Chessy is the assistant; `chessy/stage.rs` asks neither. To run: its tests, clippy, and the takeover's
     flashes on a tall window and at 60 frames a second, which its own test does not ask.
  4. `hunt/ai`'s Kotlin for B426 to B429, when it comes.
- **For the patch after, passed** (oldest first): `255b103b1`, `e858d328a`; `c94041bb6`, `d99f557dd`, `5bbd0f53e`, `173a977bd`;
  `c4a161be5` (B318); the Kotlin of `52f57b6f7` (B521: CI must compile it). `:neue` whole passed on `173a977bd` (739, its builder's
  run). **Not read yet**: `4a916a78d` only with `4a1f42808`; `4767850be`, `22237b55c`, `cca6c4c32`, `3d7115195`, `f605df4e4` in that order;
  `05087b535`'s Kotlin.
- **Small, still open from R6.7a**: `ai/video` reads three answers with `json::parse`, which takes a key without quotes, where
  Kotlin refuses it (`gemini_video.rs` `read` and `names`, `you_tube.rs` `title_of`).
