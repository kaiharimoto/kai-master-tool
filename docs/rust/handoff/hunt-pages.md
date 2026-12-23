# hunt/pages: bugs in the pages

- **Brief**: [hunt-pages](../../harness/briefs/hunt-pages.md). Numbers B300 to B399. Next free: B318.
- **Mended here, each with its test**: B303, B304, B307, B308, B316, for reviewer A. B300's lock is out again: B500 on
  `hunt/platform` is kept. B162 (B314) is one commit of its own, Kotlin and Rust, for reviewer B and the Kotlin patch.
- **Next, by the lead's word**: review `hunt/platform`; B309 with R7.11's builder; B315; the menus of choices as wide as the
  window (`NuKit.kt:324`) looked at in Rust.
- **Listed and open**: B301, B302, B310 to B314 and B317 in both apps; B305, B306, B309 and B315 in Rust alone, pieces of the builder and
  of text fields that no slice's brief names. The lead has been told of B300, B305, B306 and B314.
- **Looked at**: about 4,100 random runs of 80 to 150 steps over Builder, Decks, Siding, Format, Prep, Shootout, Settings and Present, at eight
  window sizes, with odd deck names. Nothing stopped the app. In the last 2,400 of them, after every step, the open deck, the webs and their decks were
  the same as the library's, and undoing everything and redoing it gave the same deck. Every page's words and controls were
  measured at nine sizes, and in dialogs and menus as the runs met them.
- **Also looked at, and sound**: five hundred decks (a page is laid out in 8 ms), two thousand (33 ms); Prep's new event and the
  interface's scale kept when the window is closed at once; a key that changes the deck while a card is in the air.
- **Finished**: the last pass (1,630 runs, a finger and a mouse together, the setup and the art dialog, Material and Dark with High
  contrast by eye) found nothing new that matters.
- **Not looked at**: Present past its first line, which is not ported yet; what backups and the picture dialogs write; Android on
  a device; the Mac and Windows. The random runs and the scripted camera were tests of this session's own and are not kept.
- **Checks run on this commit**: every test of `neue-kit`, `neue-host` and `neue-pages`; clippy on those and `neue-app`;
  `cargo fmt --check`. Not run: the whole gate, the lanes, clippy for Android (one word changed in `neue-android/src/shell.rs`).
- **To run the app here**: `apt-get install libxkbcommon-x11-0 xdotool wmctrl openbox`, Xvfb, `NEUE_RS_DATA_DIR` in the
  temporary folder, seeded with `neue_host::seed::seed`.
- **Kotlin's studio runs here** with an Android SDK (`platforms;android-36`), `tools/shoot.sh` tried again while Maven
  answers 429, and `--scene=fixtures/ui/builder` with every page, or its cards are unknown.
- **Decided**: the system's fonts are asked only in the app's own windows, so no compared picture depends on a machine's fonts.
