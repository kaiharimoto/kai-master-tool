# hunt/pages: bugs in the pages

- **Brief**: [hunt-pages](../../harness/briefs/hunt-pages.md). Numbers B300 to B399. Next free: B305.
- **Done**: about 1,570 random runs of 150 presses, keys, drags, wheels, pastes and new window sizes over Builder, Decks,
  Siding, Format, Prep, Shootout, Settings and Present, with odd deck names: nothing stopped the app. Every page laid out at
  nine sizes, from 360 by 640 to 3440 by 1440, read for words cut, covered or out of the window (it gave B301 and B302).
- **Mended here, each with its test**: B300, B303, B304.
- **In hand**: closing at once after a change on each page; the dialogs at small sizes; Kotlin's studio run beside ours.
- **Not looked at yet**: High contrast and Material, text at twice its size, five hundred decks, two fingers with a mouse.
- **Checks run**: the tests of `neue-profile`, and the new ones of `neue-kit`, `neue-host` and `neue-pages`. The whole gate has
  not been run.
- **To run the app here**: `apt-get install libxkbcommon-x11-0 xdotool wmctrl openbox`, Xvfb, `NEUE_RS_DATA_DIR` in the
  temporary folder, seeded with `neue_host::seed::seed`.
- **Decided**: a second start waits and leaves without a word on the screen, as Kotlin's does (B24 is about that silence).
