# Hunt: Android, storage and performance (`hunt/platform`)

- **Done**: read `neue-store`, `neue-profile`, `neue-host`, `neue-net`, `neue-app`, `neue-android` and its Java. Rows B500 to
  B513 in [the bug list](../BUGS.md). Those mended have a test in `neue-host/tests/faults.rs`, `neue-profile/src/tests.rs` or
  `neue-android/src/buttons.rs`.
- **Tried in the window** (Xvfb, a folder of its own): a second start leaves and says why; the companion's match is kept.
- **Not run**: what is Android's alone. It passes clippy for `x86_64-linux-android` (NDK 27.3, `cargo ndk`).
- **Decided**: one app on one folder waits three seconds, not Kotlin's twenty (B24). A write that failed is tried again every
  ten seconds and said once.
- **For CI's emulator walk**: a mouse click on a pool card adds nothing (B507); a deck called "A/B" is shared (B505).
- **Next**: end the program at each write, Kotlin's data and back, a pool of 14,000 with 500 decks measured, hours at rest,
  the network slow and cut.
