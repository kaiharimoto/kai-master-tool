# R7.12, hearing and sounding (`rust-work/r712`)

The brief: `docs/harness/briefs/r712.md`. Reviewer B.

**Done**
- The rest of `core/ai/voice/Voice.kt` (it was not ported: only `Hints` was), in `neue-core/src/ai/voice`, with lane `voice`.
- `rust/crates/neue-sound`: the seam (`lib.rs`), who holds the microphone (`mic.rs`), listening (`desk.rs`), the models
  (`models.rs`), reading aloud (`aloud.rs`), the speaker (`speaker.rs`), all tried on made-up devices. Behind features: `devices`
  (`cpal`) and `whisper` (`whisper-rs`), which `neue-app` turns on.
- `neue-pages/src/sound.rs`: the pages' way in. `neue-net/src/speech.rs`: the model's download.

**In hand**: the checks of the above; then Android (its recogniser, its voice, the speaker), the Kotlin pins, and mistakes planted.

**Decided**
- `neue-pages` depends on `neue-sound` with no feature, so pages build without `cpal` or whisper.cpp.
- A microphone pulled out mid-word: a message keeps its words, a command is refused. Kotlin reads nothing for ever there.
- whisper.cpp is never built for the machine that builds it (`rust/.cargo/config.toml`).
