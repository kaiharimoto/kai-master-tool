# review/c: reviewer C

Reviews slices as [the brief](../../harness/briefs/review-a.md) says, on `review/c`.

- **R7.3e's later commits** (`rust-work/r62-book` to `b3915b445`, and the test mended in `4e0c5ca4`): read beside Kotlin and
  merged. The ten new pictures laid beside ours say the same words, all of them made up. 34 mistakes planted, five not
  noticed: three have a test now, two change nothing. The record is in [R7](../R7.md).
- **`release-prep/installs` to `950e7730f`**, with `5afa0b6e1` picked by itself: merged, and the whole gate passed at
  `d73c6a836`; it holds at `25abfb1d5`. Mended here: an installer's part file opened to append, which Windows does not let be cut; the Android trial,
  which took the real app off any device; nine new names in `stores.txt`. Open with its builder: `adopt.rs` keeps no second
  copy for somebody who went back to the Kotlin app and comes forward again. 37 mistakes planted, 13 not
  noticed. Eight have a test now, the door before the Kotlin app's own folder first of all. The other five are guarded twice,
  fail on the safe side, or change nothing I could find a way to show.
- **R7.10b** (`release-prep/installs` to `8f74f7993`): read, its six findings mended, merged. Mended here: a link in a synced
  folder was told as deleted. The record is in [R7](../R7.md). The Kotlin mends of B643 come with it, `c94041bb` and `d99f557d`
  on top of it: reviewer B read the second, and I passed the first wrongly. CI has still to run `:neue` and compile `Places.java`.
  The whole gate passed at `81454f901`, and the lead has it.
- **Whoever joins the Mapper, the effects and the goldfish (R7.5) to sync**: `neue-pages/src/kept_pages.rs` has to tell their
  holders what a sync or a restore brought, as `SyncCenter.kt:321-329` does. Present's page and the ladder the same.
- **No Android SDK here**: its licence waits for kai, so my gates say that Android's clippy did not run.
- **The Android key**: `07a8340e7` on `release-prep/security` agreed to, for `release-yml.patch` and `sign-rotated.sh` alone.
- **R7.6b** (`rust-work/r76b` to `be42bf4d`, and its builder's mends picked out of `869c36c55`, `c50ddbb9a` and `76e206b52`,
  which hold half of R7.6c as well): merged onto `1804a222c`. The record is in [R7](../R7.md). The whole gate passed at
  `97560e2b7`.
- **How the mistakes were planted fast**: `neue-pages` alone at `opt-level=0` and 256 units
  (`--config profile.dev.package.neue-pages.opt-level=0`), half a minute each where it was two and a half. Run `--lib` too:
  the slice's own unit tests caught two that its test programs did not.
- **R7.5** (`rust-work/r62-book` at `37e2d77f3`): merged on `review/c` with my eight mends and their tests (`a82c01431`,
  `d6f5e65c2`), its builder told. The record is in [R7](../R7.md). 52 mistakes planted, the count in the record. The whole gate runs on it. Its
  builder's second piece is to come: reviewer A's nine and twelve tests of mine.
- **R7.5's second piece** (`rust-work/r62-book` to `9b78cb3f7`), **R7.10d** (`rust-work/r67b-apps` to `f91b315a1`, picked without
  the Lounge) and **the Mapper's tools** (`cd5b41215` and `950078e20` of `rust-work/r67c`), joined on the lead's `fe9810249`. The
  records are in [R7](../R7.md).
- **R6.7c** (`rust-work/r67c`): `tools/policy.rs` read at `e761fd917` beside `AiHost.kt` and `ToolTiers.kt`, nothing to send. What
  is left of it for whoever joins next: `3f2e8a86f` (the training's tools), `ce56d1117` and `9f7e2b18b` (the effects'), `8ba59af47`
  and `aafb79a15`. A preset not written is mended here already, as `9f7e2b18b` does it.
- **Joined on the lead's base of 11:20 UTC** (`fe032db40`), with sound, takes, Present and the crews. Present is in sync now: its
  last edit is written before a sync or a backup begins, what came is read again, and *On another device* says what sync knows.
- **R7.15, the last doors**, mine to build and reviewer B's to read: `9820831bf`, then an agent of Ai's own code and a key for a seat of
  Ai vs Ai, which security reads too. The record is in [R7](../R7.md).
- **The lead's base `7e5f5dc36`** merged under it. Its seat for Ai, with a key and what was learned, was `rust-work/r78a`'s, and was kept.
- **R7.15 and `rust-work/r712`** are joined.
- **Whole crews played by both languages** (row 10 of `LATER.md` on `hunt/ai`): done on the lead's `5c349adf5`. The record is in
  [R6](../R6.md), under R6.7d. Both sides again:
  `tools/rewrite/neue-tests.sh '*CrewFixtureTest'` and `cargo test -p neue-runs --lib crews_played_tests`.
- **B751 and B752** are in [the list of faults](../BUGS.md). The second is decided: Rust alone, after the switch.
- **`rust-work/r712` at `a7d8cf092`** (the Lounge page's size): read, yes.
- **`hunt/platform` at `4fc1f2c04`** (a socket's end in a file of its own, and B563): read, yes, with one comment to move.
- **`rust-work/r712` at `fd630d6eb` and `5e5bab1b9`** (the Lounge page's other doors, and `cargo xtask guest`): read, yes. The second was
  tried with a door opened on purpose, and named the road.
- **`rust-work/r67b-apps` at `f2d8caadc`, then `7160e66a5`** (Android's own life): read, its tests asked for and mended, yes. 17 of 21
  mistakes noticed at first; the four are held now. The walk of it on an emulator is still to be seen.
- **`rust-work/r78a` at `e5362179a`** (Ai's mark and face in the World, and a move at the table laid out once): read, mended, yes. Joined.
- **`rust-work/r712` at `ac5e93121`** (the Lounge's page on a friend's phone): read, mended, yes.
- **`improve/a`'s two in Kotlin and two in Rust** (`063af8e0a`, `548615589`; `c69e8ef5f`, `8e34654d6`): read, mended, yes. They mask the
  weekday in the crews' recording, so `fixtures/crews/played.json` is to be written again over `a4488218d`, never merged by hand.
- **The soak** (`rust-work/r710a-sync` at `5a511f38a`, mended at `27fefe8e2`): read, yes. A leak that comes only from use is told from
  13 MB an hour, a steady one from 12; with no leak, rounds that differ by chance fail about one night in eight.
- **`hunt/duel`'s duel over a bad line** (`1c4a151e5`, `65b0aa3cf`, `3cc32b97b`): read, mended (`6cb178b80`, `bcbff3318`), yes; and
  `c5eee3c9c` with `07bbab1ae`. Joined.
- **`usability/practice`'s `08c880ba7`, `b0fe91b27`, `aad5a262b`** (B870 to B873): read, yes.
- **`release-prep/security`'s Rust half** at `65e82cf1b`, as one difference from `b44d8b3ed`: read, mended, yes. Its later `bbb185b0e`,
  `9b8d41082` (a whole lane takes 1.2 s at most here, where one question may take 20) and the join with `bb350779e`: yes, at `bc348e9e2`.
- **`improve/a`'s `0f598be35` with `17da28981`, and `453721d72` with `23fb8d5a6`** (a conversation that is deleted): read, mended, yes.
- **`hunt/duel`'s `e54e09f79` and `bec204774`** (a hidden card's name), mended in `92eeb7886` and `95aabd239`: yes.
- **`rust-work/r67c` at `1ddd82be8`**: its Rust side reads sound, and `tools/guide/walk.js` passes in Chromium here (7000 things asked, 18 of
  18 spoilt pages noticed). It was joined before this was told. The walk does not notice, tried one by one: words cut or past the edge in
  what is held in its place while the page scrolls; `[[…]]` in a label only a screen reader says; a name cut short whose title is another;
  and a home whose way into the contents is hidden, since the contents are then not asked at all.
- **`release-prep/security`'s `217170099`, `b24964b94` and `ca7c7aa60`**: read, mended, yes.
- **`release-prep/security`'s `192f8ad0a`, `a59350c55`, `7414d683a` and `cd079c11d`**: read, yes.
- **`hunt/duel`'s `649e06a3f` and `c0354a00f`** (B4, B119, B120, B206): read, yes. The piece asked for after it, `9489efc83` and `dcda4ca40`: read,
  not run, yes.
- **`rust-work/r713` at `ad39b7829`**: read, yes to what is built now. Its two musts hold: a way into the repository was refused, and a mark of
  36 points, 8 levels off, was noticed on the app's own pictures. `after-the-switch.sh` was run in a worktree of its own: with
  `neue-android/tests/wiring.rs` set aside the workspace compiles; that test still reads Kotlin's manifest (line 106), and the script has to
  mend it before its day.
  Its later `b841abe6d`: yes; the script is tried again on the last tree.
- **`rust-work/r68a`'s B400 at `3d77434b9`** (two devices that each learn about a deck): read, **not yet**. Adds alone lose nothing. An entry
  deleted, or merged by Sleep, on one device after another's merge gave it a new id takes the other device's entry with it; so, rarely, does
  one edited on both. A source and a pin can be left behind. The cases went to its builder. The Rust half is read, not run.
- **The lead's push `56fc9b34a` as one difference from `bb350779e`**: the hand-made part of each of its 22 joins read. Nothing was lost.
  One join left a function that Windows' lint refuses (`names_on_the_way` in `neue-store/src/adopt.rs`); told.
- **`rust-work/r712` at `6292bb730`** (B912 in both apps, Kotlin's B215, B220, B222, B914): read, yes, with one small mend asked. A page let go of
  for being too far behind is told as it reads on. Its change to `neue-net/src/ws.rs`: read, yes. Nine of Kotlin's lines it
  changed are still pinned as they were in `lounge_pins.rs`, which is red until its builder pins them anew; Rust does the same already.
- **Built here, for critic A to read: B986**, Kotlin alone: the Lounge closes without holding the window. Its test failed first. Android's half
  is one word and was not compiled.
- **Built here, read by critic A, yes: B16, B18 and B19**, in both apps, on `56fc9b34a`. B17 is met by nobody and is left. The Kotlin tests
  failed first. Run: Kotlin's search tests and the parity fixtures (three lanes move), 17 of the app's own tests; in Rust the lanes, coverage,
  stale, drift, the tools' and builder's pins, `viewer`, `lists`, `rules`, Clippy of three crates, and the three lanes' 18 wrong ports. Not
  run: the whole gate, Android, a browser.
- **Next**: B400's mend, read alone, with the random test again (devices that add, edit, delete and sync to one cloud); the campaign's pause
  when `rust-work/r68a` sends it; what `hunt/duel` sends (B14, B71, B95, B122, B612, B613).
- **Two worktrees and one `CARGO_TARGET_DIR`**: Cargo names a crate by its place in the workspace, so one tree's build is taken for the
  other's where its files are older. Touch the sources after changing trees.
