# R7.12, hearing and sounding (`rust-work/r712`)

The brief: `docs/harness/briefs/r712.md`. Reviewer B.

**Done**
- `neue-core/src/ai/voice`: the rest of `Voice.kt` (only `Hints` was ported), lane `voice`.
- `neue-sound`: the seam (`lib.rs`), who holds the microphone (`mic.rs`), listening on a desk (`desk.rs`) and on a phone
  (`recognised.rs`), the models (`models.rs`), reading aloud (`aloud.rs`), the speaker (`speaker.rs`). No device in it.
- `neue-devices`: `cpal` and `whisper-rs`. Only the apps bring it in.
- `neue-pages/src/sound.rs`: what a page calls. `neue-net/src/speech.rs`: the one way a model is fetched.
- Android: `Hearing.java`, `neue-android/src/voice.rs`. Kotlin's lines are pinned in `neue-lanes/tests/sound_pins.rs`.

**Left out**: every page that listens, speaks or plays (R7.3's *Speaking a command*, R7.8b, R7.8c); a seminar's own recording.

**CI needs** (`.github/` is the lead's)
- Linux: `libasound2-dev`, `clang`, `cmake`. Windows: LLVM's `libclang`, or whisper.cpp's bindings do not compile. Macs: Xcode's.
- `rust-android.yml` is to be `neue-android/workflow.yml` again: a third permission, `RECORD_AUDIO`.
- `rust.yml` watches `app/neue/src/*Main/kotlin/com/kaiharimoto/neue/platform/{Voice,Mic,Speaker}*.kt`.

**Decided**
- A microphone pulled out mid-word: a message keeps its words, a command is refused. One that gives nothing for eight seconds is
  given up on. On a phone nobody listens once the app is out of sight. Kotlin has none of the three.
- What only the app's thread may ask Java waits for it (`voice.rs`): the activity's pointer is that thread's.
- whisper.cpp is never built for the machine that builds it (`rust/.cargo/config.toml`); an x86 without AVX2 and a Mac before
  13.3 are told so instead of ending.
- *Any language* wrote nothing in either app (B195). Mended in both, in one commit: the language is `auto`, and detection, which
  stops after naming it, is never asked for. Tried by hand on 23 December with `ggml-tiny.bin` and a synthesised German
  sentence: Kotlin's `transcribe` and `segments`, and Rust's two, all wrote it out.

**By hand**: `neue-devices/tests/by_hand.rs`. Tried here with a synthesised voice and a pretend sound card, never a real one.

**Checked on the merged tree**: clippy (workspace; Android x86-64), the tests of every crate touched but `neue-pages`' own test
files, `deps`, `stale`, `coverage`, lanes `voice` and `duel-speech`. Before the last merge: every lane, 30 of 30 wrong ports,
3,510 random cases, `ulp.sh`, both phone libraries linked, the sound crates' types for Windows and an Apple Mac. **Not run**:
Kotlin's whole `:core:jvmTest`, the pages' picture tests to their end, the APK packed (its verifier is in a GitHub repository
this session may not read) or walked, anything on a real Windows, Mac or phone.
