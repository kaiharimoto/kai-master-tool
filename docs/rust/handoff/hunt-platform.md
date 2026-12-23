# Hunt: Android, storage and performance (`hunt/platform`)

- **Done**: read `neue-store`, `neue-profile`, `neue-host`, `neue-net`, `neue-app`, `neue-android` and its Java. Rows B500 to
  B527 in [the bug list](../BUGS.md). Those mended have a test beside them (`neue-host/tests/faults.rs`, `neue-profile`,
  `neue-store/src/backup.rs`, `neue-pages/src/faces.rs`, `neue-net`), but for what is Android's alone.
- **Tried in the window** (Xvfb, a folder of its own): a second start leaves and says why; the companion's match is kept; a
  folder that cannot be written says so; 25 photos worn by cards.
- **Tried by program** (not kept in the repository): the app killed 31 times in its writes, nothing written was lost; a full
  disk; 235,000 random fingers, keys, turns and odd words on every page, no panic but for a wheel turned a thousand million
  notches, now held.
- **Measured** (optimised, this machine, 14,752 cards, 500 decks): opens in 0.2 s (0.5 the first time), a page draws in 1 to 9
  ms, 83 MB, level over 300 drawings a page; no work at rest on any page; a duel of 1,000 moves, 5 ms a move and 19 a frame; 300
  replays read in 0.3 s; the pool read again after a fetch holds the window 0.2 s.
- **Not run**: what is Android's alone. It is checked with clippy for `x86_64-linux-android` (NDK 27.3, `cargo ndk`).
- **Shootout and Prep on a finger's screens**: both read beside Kotlin and pressed on phones of 360 and 411 dp, lying down, and a tablet both
  ways up; random hands with turning, Back and odd words, the log and Prep on the disk compared as they went.
- **Decided**: one app on one folder waits twenty seconds, as Kotlin's does (B24). A write that failed is tried again every
  ten seconds and said once. What is typed on a web is written a moment after the last key, as Prep's is.
- **For CI's emulator walk**: a mouse click on a pool card adds nothing (B507); a deck called "A/B" is shared (B505); the wheel over the pool
  and the deck (B508).
- **Open here**: B515 (a search off the window's thread).
- **The Kotlin patch** (B519, B156, B157, B505) is with reviewer B, a commit a mend.
