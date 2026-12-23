# hunt/pages: bugs in the pages

- **Brief**: [hunt-pages](../../harness/briefs/hunt-pages.md). Numbers B300 to B399. Next free: B316.
- **Mended here, each with its test**: B300, B303, B304, B307, B308. All five touch shared code (`neue-profile`, `neue-kit`,
  the shell), so they need a review.
- **Listed and open**: B301, B302, B310 to B314 in both apps; B305, B306, B309 and B315 in Rust alone, pieces of the builder and
  of text fields that no slice's brief names. The lead has been told of B300, B305, B306 and B314.
- **Looked at**: about 2,300 random runs over Builder, Decks, Siding, Format, Prep, Shootout, Settings and Present, at eight
  window sizes, with odd deck names. Nothing stopped the app. After every step the open deck, the webs and their decks were
  the same as the library's, and undoing everything and redoing it gave the same deck. Every page's words and controls were
  measured at nine sizes, and in dialogs and menus as the runs met them.
- **Not looked at yet**: five hundred decks, two fingers with a mouse, Dark and High contrast by eye, Present past its first
  line, the setup, backups, art and picture dialogs one by one, changes on each page followed at once by a close.
- **Checks run on this commit**: every test of `neue-kit`, `neue-host` and `neue-pages`; clippy on those and `neue-app`;
  `cargo fmt --check`. Not run: the whole gate, the lanes, clippy for Android (one word changed in `neue-android/src/shell.rs`).
- **To run the app here**: `apt-get install libxkbcommon-x11-0 xdotool wmctrl openbox`, Xvfb, `NEUE_RS_DATA_DIR` in the
  temporary folder, seeded with `neue_host::seed::seed`.
- **Kotlin's studio runs here** with an Android SDK (`platforms;android-36`), `tools/shoot.sh` tried again while Maven
  answers 429, and `--scene=fixtures/ui/builder` with every page, or its cards are unknown.
- **Decided**: a second start waits and leaves without a word on the screen, as Kotlin's does (B24 is about that silence).
  The system's fonts are asked only in the app's own windows, so no compared picture depends on a machine's fonts.
