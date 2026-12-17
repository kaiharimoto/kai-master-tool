# neue-android

Neue (Rust preview) on Android, R5.1 (`docs/rust/R5.md`): the builder the desktop preview draws, hosted by GameActivity
and drawn by Skia on OpenGL ES 3, built on the trial in `rust/trials/android/`. Nothing here is released.

- **The same builder.** The page, its hands and its saving are `neue-host` (moved out of `neue-app`), over `neue-pages`
  and `neue-kit`; the desktop's window and this activity are each a thin shell round it.
- **A finger** follows `DeskTouch` (`neue_pages::fingers`): tap, double-tap counted by surface, hold, a drag across the
  pool or held then moved, a card carried above the finger, two fingers on the deck, two- and three-finger taps. A mouse
  and a keyboard plugged into a tablet keep the desk's idioms.
- **The form** is `FormFactor` with `Posture`: a tablet is `PaneBudget`'s touch page, a phone lying down
  `PaneBudget.phone`, a phone upright `TallBuilder`'s deck over the pool's dock (`neue_pages::phone`).
- **Text** comes from GameTextInput's state, its composing span underlined; Back follows `BackChain`, and Java hands it
  over only while there is something to close.
- **Its data** is the app's own internal folder, held by `neue-profile`'s Android rules (`DataRoot::open_android`), under
  its own application id (`rs.neue.preview`), version codes from 60001 and the Android Gradle plugin's debug key. It asks
  the network for nothing yet and has no permissions.

## Building

The NDK r27d, the pinned toolchain with `aarch64-linux-android` and `x86_64-linux-android`, cargo-ndk 4.1.2, and Gradle
8.14.3 itself (no wrapper):

```bash
ANDROID_HOME=/path/to/sdk gradle -p apk assembleDebug            # apk/build/outputs/apk/debug/neue-android-debug.apk
gradle -p apk assembleDebug -PneueAbis=x86_64                     # the emulator's ABI alone
cargo ndk --platform 26 -t x86_64 clippy --release --locked -p neue-android -- -D warnings
cargo run -p neue-android --example forms -- <folder>             # the three forms drawn on the host, as PNGs
```

Skia comes from its prebuilt archive for each ABI. `SKIA_BINARIES_URL=file:///…/skia-binaries-{key}.tar.gz` points
skia-bindings at archives already downloaded.

## The walk

`walk.sh <apk> <folder>` on a booted emulator or device: install; launch with `--ez neue.seed true`, which copies the
debug APK's made-up scene (`fixtures/ui/builder/`) into the app's files for Rust to put into its store; check the first
frame read back from the GPU; a tap; a double-tap that adds a card; a card held and dragged onto the deck; the search
typed into through the soft keyboard and the pool narrowing; Home and back; a card opened and closed with Back, then
Back to the system; and the app opened afresh on the deck it saved. Every step is judged by the app's own log lines
(`src/log.rs`), and where to touch is read from its `NeueLayout` lines. `workflow.yml` is the CI workflow that lints, builds
and walks it on a tablet and a phone; it is meant to be copied to `.github/workflows/rust-android.yml`.
