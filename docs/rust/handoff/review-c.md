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
- **`rust-work/r68a`'s B400**, mended at `209fa9abc` and `67013bf66`: read, yes. Two to four devices at random (adds, edits, new titles,
  deletions, 1,500 runs of each way) lose nothing and agree. One rarer piece is asked for after it: an entry that Sleep merged away on one
  device before it ever synced still takes another device's of the same old number. A mend of a few lines was tried and sent.
- **`hunt/duel` at `4efb0cfd9`** (B14, B71, B91, B94, B95, B122, B612, B613): read, yes. The Kotlin of `:table` and `:neue` was compiled and its
  tests run here; the Rust was read, not run.
- **`rust-work/r64b-studying` at `e7e6aab59`** (B174, B36, B129 to B131, B181): read, their tests run in both apps, yes. Its other mends (B626,
  B924, the files of judged hands) were not read here.
- **`hunt/duel` at `3fd358f40`** (B70, B72, B92, B96, parts of B57 and B58): read, not run, yes, with one guard asked for in `spentAtEnd`. B13, B97
  and what is left of B57 and B58 change what the app's own players choose: after the switch, together, so that the ladder is played once.
- **`release-prep/security` at `00da3a6e5`** (B49, B50, B55, B59, B78, B100, B644): read as one difference from `21ca28f2c`, yes. Run here once:
  Kotlin's own tests of them in `:core`; Rust's `shootout`, `odd_values`, `stale` and the pins of Shootout, Ai, takes, the Mapper and the
  Lounge. Not run: `:neue`'s tests, the lanes, the wrong ports. `hunt/duel`'s guard `8dda5c96c` is what was asked for.
- **B400's last piece**, `4cc8ee17f` and `1906802ee`: read, not run, yes.
- **Built here in Kotlin: B682 to B684**, each with a test that failed first; Rust had them right. B121, B123, B124 and B132 were built here
  by mistake and taken out again: `rust-work/r64b-studying` has them, and reviewer A reads that branch.
- **`rust-work/r68a`'s `81abaa9b7` and `5fe86c2da`** (B172, B649, B661, B655, B628, B9): read, their tests run in both apps, yes. Asked for after
  it: deleting the presentation that could not be saved leaves `saveProblem` standing, and a sync stops at it until another save.
- B682 to B684 were read by the lead and are joined.
- **`rust-work/r712`'s `87a31d8b2`** (B9, B24): read, B24's tests run, yes. B9 was taken out again at `137dec171`, and is to be joined from
  `87a31d8b2`. **Its `02d6c5943`, `9d1c36dab`, `1257d97aa` and `e9e906a03`**: the code reads right, not yet: `coverage` fails (nine functions no
  lane asks), and `duel_shots` (eleven pictures to be drawn again, after `rust-work/r64b-studying`'s).
- **`rust-work/r62-book` at `4b19e1de7`**, as one difference from `f1592b332` (B225, B213, B214, B221, B656, B657, B687, B688, B141, B133, B138,
  B125, B76, B164, B180, B860, B881, and B103, B104, B106, B211, B654 before them): read, yes; reviewer A read part of it first. Its tests of
  `:neue` (101) and `:core` pass here, and Rust's. 200,000 webs of cards at random are all laid out. `GuestApp.kt` was read only: the
  libraries of the browser's page are not on this machine. Two lines asked for: the cards' tag as a tunnel weakens it, and `leaves` guarded.
- **`rust-work/r64b-studying` at `501890a52`**, as one difference from `208077cec` (B166, B167, B732, B718, B128, B626): read, its tests run in
  both apps, yes. The browser walk's one fault on a home in the dark is not from it; a guess at its cause was sent to the builder.
- `rust-work/r62-book` is joined.
- **`rust-work/r76b`'s `806e93010` and `bc682ea74`** (Chessy's whole pictures let go of after a minute; the longer soak): read, the first's tests
  run, yes. A takeover played again after that has one frame 65 ms longer here, with no graphics card. The soak was not run.
- `rust-work/r64b-studying` at `501890a52` is joined.
- **`rust-work/r712` at `5046b7f9e`** (B24, B9, the phone's duel, the lanes): read, its tests run in both apps, yes for all of it since
  `87a31d8b2`. A test of a damaged record of what a crew read outside waits in
  `docs/rust/handoff/tests/crew_outside_damaged.rs`, for the end of `neue-ai/tests/crew_outside.rs`. `MainActivity` was read only.
- **`hunt/ai`'s B470 at `39f1a1367`**, its own files as one difference from `f1592b332`: read, its tests and every lane run, yes. The rest of
  that branch was not read here. `docs/rust/handoff/tests/cli_heard.rs` is a test of it for `neue-core/tests/`, to be put there once the
  branch is joined: it needs `cli::answered`, which is not here yet.
- **`rust-work/r712`'s `a89169498`** (B9, B24): read, its tests run, yes. The four commits under it (B998, B328, B213, B214) were not read here.
- **`rust-work/r76b`'s `f5475afa4`** (B1062): read, `neue-store`'s tests run, yes. Asked for: words of its own in the waiting window, a bound
  on the reading so that an update's start stays under 120 seconds, and plain names alone out of `sums.txt`.
- Both tests in `docs/rust/handoff/tests/` pass on the branches they were written for, and go in once those are joined. Here they would fail.
- **`rust-work/r76b`'s `f744d0df8`**, what was asked for of B1062: read, `neue-store`'s tests run, yes. The lead puts the two waiting tests in.
- **`docs/rust/start/` at `fd1f80543`**, tried against `233f49192`: paths, links, tests and names checked by script, `after-the-switch.sh` run
  whole and its tree compiled. Six things sent to `rust-work/r713`: the days between the switch and the end of the way back, the workflows
  that run what the script takes out, eight workflows the pages do not name, and three smaller.
- **`rust-work/r76b`'s `81aa845e0`** (B1062, names held to the data folder's wall): read, yes.
- **`release-prep/security`'s `9169070ea`** (B1064, the Rust half): read, its tests run and one of my own
  (`docs/rust/handoff/tests/names_that_fold.rs`, for the end of `neue-pages/src/sync/tests.rs`), yes. Asked for: a folder whose capitals alone
  changed is listed once for each of its files, 31 seconds for 1,000 in an unoptimised build. Older: a file that takes an emptied folder's name
  stops the other device's sync.
- **`release-prep/security`'s `74cddd43a` and `35cfe3f21`** (B1064's slow listing): read, their tests run and timed, yes. In Rust a link that
  leads out of the data folder, in a folder renamed in its capitals, stops that sync: told to the builder.
- **`rust-work/r710a-sync`'s `1c9e06c3a`** (a field an older app leaves out): read, its plays run and a test of my own
  (`docs/rust/handoff/tests/known_fields.rs`, for the end of `three_versions.rs`), yes. Asked for: a test that no field of the settings, Prep
  or a web is ever left out at its default; and the hole it names mended before the first new setting ships.
- **`release-prep/installs`' `7b882b6ff`** (what each device runs): read, its tests and the engine's lane run, yes. A device put back to the
  Kotlin app reads as the Rust app until something on it changes.
- Fourteen cases for `rust-work/r62-book`'s part of the same were sent before it was built.
- **`release-prep/security`'s `b4fe52a2d`** (read) and **`eb458e118`** (B1081: read, its tests and 600 shaken histories run): yes.
- **`rust-work/r710a-sync`'s `7bd3c4d5d` and `089d2de19`** (a stripped field read from its ancestors): read, played, not yet. 67 of 300 plays lose
  the last word on a new setting, none where no app strips; what both began from is not filled as what came is. The play and a trial that
  leaves 6 are `docs/rust/handoff/tests/shaken_beside.patch`, over `089d2de19`. The wrong ports of `sync-engine` and `sync-plan`: 58 of 58 caught.
- **`rust-work/r710a-sync`'s `15a17478f`** (that mend, joined with `rust-work/r62-book`'s B1088): read and played, nearly. The mend holds. Beside
  every app from 1.2.24 on a chosen setting is never lost, and a cleared one comes back only from an older app that keeps its own. Beside an app
  of before the looks it comes back as before (40 of 300), and one chosen is lost. `coverage` fails for `MAY_BE_EMPTY` and `with_unknown`.
  At `7f3f2128c` alone 31 of 300 are lost beside such an app. The play is `docs/rust/handoff/tests/cleared_beside_older_apps.rs`.
- **`rust-work/r710a-sync`'s `98199758b` and `e00a76c82`** (B1088 in Rust alone, over B117's mend): read, played, its tests, lanes and 63 wrong ports
  run, yes. Beside an app of before the looks a chosen look is still lost in 2 of 300 plays, by that app's own joining.
- **`hunt/duel`'s `beb7c4765`** (B238, B239, the thousand duels anew): read; the thousand played here from Rust's code, as Kotlin's to the line;
  without the Setting the first 160 are the base's again. Of nine faults planted in the engine the judge names seven; a battle left
  unfinished it does not see. Yes, once the judge's tests are moved out of `neue-lanes/src`, where they never run (`stale` fails).
- **`hunt/duel` to its end, `ce2aab37c`**: yes. The judge's tests run in `tests/duel_judge.rs`; 1,000 typed matches and duels 1 to 60 played
  at that hash. The thousand duels' logs compared: the first 400 leave out only a trap whose target is gone when it resolves (508), a Level
  given to a token (523) and four typed moves refused late (481, 485, 757, 846), so `duel-gate --to 400` is enough for `rust.yml`.
- **The base's `coverage`** failed for `not_opened` (B1087): it has its line on the lead's next base (`bdc804506`).
- **`hunt/duel`'s `f181eb1f3`** (a battle half done, B1069 let by in its own shape alone): read; its tests in both apps and 200 duels run, yes.
- **`hunt/duel`'s `fa70d9cc4`**: yes. 400 duels green at that hash; equal ATK destroying the target alone, planted, fails the gate (30 in 40 duels),
  and a Normal Trap at Spell Speed 3 fails the lane `fx-rules` (12 of 21 cases).
- **`rust-work/r712`'s `0fce237c3` to `41c17feed`** (a friend looking into their own Deck; the passcode's field): read for its play, its tests in
  both apps run, yes. The Kotlin page cannot be built here; CI's browser job passed at `f6cf361de`, which has the same `GuestApp.kt`.
- **`rust-work/r62-book`'s `9b63c2766`** (the twelve mends for the day after the switch, `docs/rust/handoff/referee/`): put together with
  `hunt/duel`'s `fa70d9cc4` on a tree of my own, 400 duels by the judge: 0 broken, 0 known, so B1069 and B232 come out of `known`. Not yet, for five
  tests that fail over them (`docs/rust/handoff/tests/referee_mends_missing.patch`, over the twelve): an attack that was answered is never
  fought (8 in the 400); B1069 after an answer; a monster that won its battle can be sent away by the loser; a typed attack on a Set monster
  does not turn it up; and at the person's table the search leaves such an attack behind and goes on with its turn.
- **B1192** (a Field Spell over one's own) has its row in BUGS.md here.
- **`hunt/platform`'s `2561dc386`** (B578, B579, Kotlin): read, its tests run, not yet. No place is left that formats by the system's language, on
  the desk or Android. `LibraryUnopened` is still mirrored, and "2,50" typed as dollars reads as 250 (older, both apps).
- **`rust-work/r67b-apps`' walks at `4f012a284`**: read, `versions.py` run against a made-up `adb`, not yet. What it calls green unseen and what it
  leaves behind went to its builder. The device was never real here.
- **B1195** (a sum of money typed with a comma), built here in both apps: one reader, `core/ai/usage/Dollars.kt` and `ai/usage/dollars.rs`, for the
  swarm's budget and the lab's three sums, which are all the fields there are; lane `typed-dollars`, 16 wrong ports. A new field for a sum keeps
  what is typed (`Dollars.kept`) and reads it with `Dollars.read`. The mark's own ruling: "1,000" is a thousand, and "2.500" is refused.
- **`rust-work/r67b-apps` at `7c3258e67`**: read against `4f012a284`, not yet. The guard is asked once, and `day.py` goes on with another device
  once the emulator has ended (played with a made-up `adb`: 41 commands to a tablet; none with ANDROID_SERIAL set). And B1196's mend counts any
  accessibility service as a listener, which stops zen.
- **Next**: `rust-work/r62-book`'s referee mends when they come back (what changed since `9b63c2766`, and the 400 again), then what the lead gives.
- **Two worktrees and one `CARGO_TARGET_DIR`**: Cargo names a crate by its place in the workspace, so one tree's build is taken for the
  other's where its files are older. Touch the sources after changing trees.
- **B1200**, mine to mend, in Rust alone: a field for a whole number keeps the figures of any script by one function (`parts::figures`)
  and is read by `kotlin::to_int_or_null`. A new field for a number goes through both. Its reader is to be named by the lead.
- **B1195** was read by rel-installs and joined. Two wishes of theirs are open, neither a fault: the harness lab could say what it
  understood while a sum is typed, as the swarm's dialog does, and a refused sum there could say which one still stands.
- **B1153 and B1154** (`08f7b9765`): agreed to. Rust alone; Kotlin's half of B1154 is as it was, as its row says.
- **`rust-work/r67b-apps` to `35ba2573d`**: agreed to by reading, with the walks' tests, the wiring's and the reader's run. Its join of
  bc39cd54b was read by its remerge-diff, and nothing of the base's is lost. Not run by me: any emulator, and Android's clippy.
- **A full disk here** says "could not compile" and nothing of space. `cargo clean -p` for the workspace's own crates gave back 36 GB.
- **B1187 and B1065** (`ee495f466`, `3ff97b4fa` on `rust-work/r72a-decks`): agreed to, both apps, by reading, by the pictures and by
  their tests at `0131b4922`. The 16 pixels in two tablet pictures are none of the plate's: the log's writing line is 48 dp high for a
  finger since `db121d657` (B1052), and those pictures were older. Left open: the deck goes under the dock's paper the moment phone zen
  is left, and glides back cut; a plate's height is its row's, so two rows may differ.
- **B1195's two wishes** wait for after the switch, on the lead's word.
- **B1200** was read by critic A: yes, nothing to change.
- **B1192 for a person's own table** (`de841f7c9` Rust, `b171c7822` Kotlin on `rust-work/r62-book`): agreed to, read and played, a guest's
  drag over the network too. Left with its builder: `m h1 fz` is still told "That zone is taken", in both by reading.
- **`hunt/pages` at `43a0a6a04`**: `16911f51d` (B1112, Kotlin) and `fcdcfa2a8` (B1117) agreed to; `5b5a9ab72` (B1109 to B1113, Rust) not
  yet. One must: on a tablet 600 dp wide Ai's panel has the whole page now, and two fingers on it still take back a move of the duel
  under it ([the test](tests/two_fingers_under_ai.md)). One should, both apps: with a menu open, two fingers close it and undo as well.
- **`033b69c92` on `rust-work/r67b-apps`** (the page told to a screen reader before the reader's road is on the view): agreed to by reading,
  beside accesskit_android 0.10.0's own source. Its run on Android 8, 15 and 16 is the other half.
- **`6abc79308` and `142c215b1` on `hunt/pages`** (Kotlin, B1109 and B1110): not yet, for one thing. *Deep* is still off the end of its row
  on a tablet: 1280 by 800 with text at 130 %, and 800 by 1280 at its own size too. The row that wraps is a phone's alone.
- **The referee's nineteen patches** (`692607819`, on `f4a595bb2` with B1192's four): not yet, three things, all in what counts as a battle
  still owed. Two have a test in [this patch](tests/referee_mends_missing_2.patch), over the nineteen. My five of before are mended.
  The 400 duels: 0 rules broken, print `75457285d93026f7`; 4,705 attacks in their logs, none left unfought and no Set monster left unturned.
- **`f98a81a64` on `rust-work/r67b-apps`** (the first page told before its first frame): agreed to by reading; nothing in it can wait. Said
  beside it: the page over a long first copy is told to no screen reader.
- **B1191 and B1194** (`47e6e778c`, `97262465c` on `rust-work/r72a-decks`): agreed to, both apps. The rule that had no test in B1194 has one
  for Rust, [here](tests/hands_from_their_top.md), for its builder to take; Kotlin's holds by reading.
- **B1078 and B1079** (`78aeae203` Kotlin, `66bf2fa91` Rust, on `hunt/duel`): agreed to. 4,946 made-up lines of one to five moves were kept
  and played again. Written by 1.3.6 and read by it, 3,771 came out as they were; the same read by today's Kotlin, 4,562; written today,
  4,671, the same ones in 1.3.6, today's Kotlin and Rust. None is worse than before, and no hidden card is named. Left: two copies on the
  field at once, the other player's cards, and a card turned over in a pile, which is written as a line nobody reads.

## B1226 and B1238 (rust-work/r67b-apps, 26 December)

- **B1226** (0d92e0386, 17e2035c7): yes. No other words in either app lay a silence to another app. `present_takes` 28 passed and
  lane `take-log` agrees in 183 cases. Kotlin's own tests and Android were not run.
- **B1238** (f0b5347ab): not yet, for one thing. `begin_once` answers `Ok(Began::NotPutBack(..))` where a way back could not be made,
  and `says_over` asks only for `Ok`, so "The data that was kept is back" is said of data that is not back. The end is to be worded
  from what `Began` says, not from `Far`. The same mends an activity made anew in mid-copy, whose own `Watch` is empty and whose
  answer is `AsEver`: it says "The copy of your data is made" even of a way back. The rest holds by reading; the 6 waiting tests passed.
- The generator of the 4,946 combo lines compiles and gives them again: `tests/combo_lines.rs` and `tests/ComboLinesTest.kt`.

## hunt/pages at 68053ef52 (26 December)

- **`1b90676ce`** (Kotlin, B1119) and **`68053ef52`** (Rust, B1118 to B1121): yes. `PhoneDialogsTest` 4 and `NeueUiLawTest` 17 passed;
  `large_letters` 12, and the tests of 24 other files of the pages' passed.
- **Both earlier no's still stand**; nothing in the four commits touches them. `5b5a9ab72`: `under_ai` still asks for a phone alone, and
  [the test](tests/two_fingers_under_ai.md) fails at `68053ef52`. `6abc79308` with `142c215b1`: `BrainPane`'s row wraps only where
  `narrow` says so (a phone, or under 600 dp), so *Deep* is off its row on a tablet, by reading the same lines as before.
- Five picture tests fail there and as much on its own base `1d9e6653f` (`ai_shots` 128, `duel_shots` 81, `present_shots` 105, `ways_shots`
  107, `world_shots` 2,898 places), mostly fields as high as a finger since B1107. The kit's law fails on `sync/tests.rs`'s own thread, which is
  mended on the lead's branch already. Neither is hunt/pages'.
- **B1238 mended** (`4831e0319` on rust-work/r67b-apps): yes. The end is worded from `Began`; the 7 waiting tests passed. `bb80f74d7` (a debug
  build's line on a slow frame): yes, by reading. Neither was compiled for Android here.

## The referee's patches 20 to 22 (r62-book, `6385d4f4e`; the whole set is reviewer B's)

- **20** and **21**: yes. My three findings of before are mended.
- **22**: not yet, for one small thing: on the Duel page the note about a card with no written effect is said before it is asked whether the
  battle is still owed, so a person who has taken a direct attack's damage by hand is asked to apply it again. The match's door asks in
  the right order. [A test and the mend](tests/referee_mends_missing_3.patch): with it `duel_search` passes, and `match_mends` 23 before it.

## Kept combos, once more (hunt/duel, `482f98d1e`, `2716ab2b4`, `e363fe4bf`; B1234, B1235, B1242)

- Yes. Made-up lines kept and played again, the same count in Rust, in Kotlin and in neue-v1.3.6: 4,885 of 4,946; with cards turned over in
  the piles 4,881 of 4,962; kept by the second seat, with life points, 5,101 of 5,170. No line names a hidden card.
- What is left, by the ones read: the face of the other side's Set card moved or flipped with a verb the table does not offer, and a banished
  copy taken that lies the other way up. `tests/combo_lines.rs` plays the second seat now (`SEAT=1`), and is up to B1192's `over`.

## hunt/pages whole, at 36f520625 (26 December)

- Yes, both earlier no's met: `c9569cfbb` (Kotlin) wraps *Deep* on every width, tablets in `PhoneDialogsTest`, and asks what was in sight at
  the first finger; `36f520625` (Rust) has `under_ai` say yes where the panel takes all of the page, the same for a menu, and the bound at 360.
  `254b691aa` (B1122): yes. Passed: the nine test files of the pages' it touches or leans on, and Kotlin's `PhoneDialogsTest`,
  `TwoFingersTest` and `NeueUiLawTest`.

## B1258 (hunt/duel) and B1251 to B1256 (rust-work/r68a), 26 December

- **`dfa33f14f`, `8fa2f54d0`** (B1258): yes. `DuelNetTest`, `duel_windows` 2, `duel_net` 43, lanes `duel-table` and `lounge-table` 128 cases.
- **`21f959b06`** (Kotlin, B1252 to B1255): yes; `AsItStandsTest` 5. `saveExtended` reads and writes in the repository's one turn, and a busy
  library does both again. Two small things, neither holding it: the backup's three flushes run off the window's thread, and each cancels
  the save that waits, so an edit made in that instant waits for the next one or the close to be written; and `saveExtended` takes its time
  before its turn, so its stamp can be older than that of the save it waited for.
- **`81f590e51`** (Rust, B1251, B1256): not yet, for one thing. A copy on the siding board is named by its place in the deck, and the deck is
  now read anew between the press and what is made of it: where another device's deck has another order, another card is sided out than the
  one pressed. [A test and the mend](tests/siding_pressed.patch), with which `siding` passes, 56. The backup half is right; `faults` 18.

## Kotlin's half of the power-cut mends (r62-book, `87bc1b6c9`; B1265 to B1267), 26 December

- Not yet, for three places where the Rust app waits and Kotlin does not. In a restore, nothing waits between a campaign's paused log and
  the rest of the campaign: one with no log runs, and spends. What a sync puts aside (`KeptAside`) is written with no wait at all, for its
  bytes or its name, before the version that replaces it. And `lists.txt` has its bytes and not its name on the disk before the list goes out.
- [Three tests and the mend](tests/power_cut_order.patch): each test fails without it; with it 57 of `:neue`'s and the sync's and files'
  tests of `:core` pass. The rest is right by reading: the backup's bytes, name and folder come before the restore's first file, none of the
  new waits is on the window's thread, and `took` is told after its folders.
- **`d02dd9e55`** over it (noughts already sent take nothing, a file cleared by hand is a line break): yes; `HollowFileTest` and the sync's
  tests of `:core` pass. The three places above are still open at `84030f8b7`, where the patch applies as it is.
- **Kotlin's whole half at `8f9c4fe79`**: yes. `e2f6078ba` is the patch line for line.

## The core of the Kotlin app since 1.3.7, as one difference (`e35784002` to `0357a9490`, `app/core` without its tests), 26 December

- **Yes.** All 102 files read together. `:core:jvmTest` whole passes. No stored document has a new field, the database's schema is as it was,
  and what is new on the wires (`beat`, `look`, `looks`, `unmade`, `deck`) is asked only of a host that says it knows it, or read as none.
- Devices of 1.3.6 and of this app over one store: [15,000 made-up walks](tests/BesideOlderTest.kt), with edits, deletions, clearing and
  syncs cut off. All end alike and at rest, and nothing anybody wrote is gone. A planted fault is seen.
- Known, and lost by nobody: notes a person clears to nothing on a 1.3.6 device come back from a newer one, which takes an empty file for
  one a power cut left (B1265). Cleared on the new app they stay cleared.
- Small, for a row: `duel_moves` does not list a Field Spell over one's own, which `duel_act` makes since B1192; and `SyncEngine.NAME` could
  have the `*+` that `BookProse` and `YgoProDeckPlayers` have, by reading.
- Not read: the tests' sources, and all outside `app/core`.
- **B1301 and B1302** (`hunt/ai` to `17189d7af`; Kotlin `7aff4d10a`, `1e9929602`, `f883cd580`): agreed to, both apps. A plant in each
  part was noticed but one: the profile's rounds given to a run whose budget is spent while its agents still work.
  `tests/cannot_be_cued.patch` is a Kotlin test for a cue that would have gone to another conversation; it falls without the mend.
- **B1297** (`dab098edf`): agreed to.
- **B1331, B1332 and B1316** (`rust-work/r76b` to `ae128bf93`; there the first two are B1314 and B1315): agreed to, both apps.
  `tests/ways_back.patch` adds two Kotlin tests: Redo brings what came as Undo does, and lines taken back out of the guide
  bring those they replaced, with their proofs.
- **B1334 to B1336, joined** (paused 26 December, 18:35 UTC): Kotlin is agreed to at `8e2b388ff`.
  The Rust half was finished by the lead at `99548d92e`: agreed to. Made again here, it differs only where both sides had to be kept.

## 28 December, for 1.3.8

- **Read, and agreed to**: what is forgotten puts no record back (`a8cf9baed`, `2fad84f89`, mended by `27dbc3398` and `a4484e2ca`;
  `crew_outside` passes, Kotlin's `CrewsTest` at the mend is still to run), `7266c59dc`, `97f0f0264`, `8757c0f42`, `889477add`.
- **Kotlin whole on `9f0c2c703`** hung in `PageFixtureTest.aLibraryKept`: its script deleted a deck by `runBlocking` on the window's own
  thread, which `deckGone` asks for since B1304. The app launches it, and is right. `tests/decks_script.patch` mends the script: with it, on
  `096000226`, that class, `LoungeMatchFlowTest`, `BackupRoundTripTest`, `KeptBeforeAnotherTest` and `WaysBackTest` pass (75 tests).
  No other test was found that waits so.
  Whole again on `3209ba2d2`, to its end: `:core` 5,635 tests and `:neue` 1,765, none fell, one of each left out.
- **B1370** (`f97e2e709`, `aa8b11ad9`, `f9a4bdd8c`; then `0529869fa`, `3b359cc5d`, `45b08d43c`) and **B1374** (`d919e7b22`): agreed to, by reading.
- **A swarm that ended by itself**: the whole run on `f9fa6c1fb` found it (`NobodyAnswersTest`), stopped there at 22:30 UTC. Any run's end
  answered no to whatever card was on the screen, another swarm's budget too; so since 1.3.7 at least, in Kotlin alone. Mended in
  `1f5d20ca9`, with two tests; 333 tests round it pass.
- **The release, `d225d744c`**: Kotlin whole passes at `7b06017fb`, whose app is the same: `:neue` 1,802 tests, `:core` 5,636, one of each left
  out; and the two classes that differ since, at `d225d744c` itself.
- `ce4698041` and `5436a424c`, two mends of tests: agreed to. `present_asked` passes three times at `5b2e938ce`; the walk is read alone.

## 29 December: 1.3.9 / 1.5.15 as one difference (`2f2e0164e` to `e486cdc32`, `app/`)

- **Not yet**: three faults, each with a test that falls in `tests/v139.patch`. The phone's *Stop* ends the panel's run on the phone's own
  thread (`RemoteDesk.kt:99`). A draft judged before the cards are read has its siding plan refused for good (`AiLearn.kt:582`). Units that
  wait for a connection that is out hold the lanes, and four of them hold them all (`SwarmCampaigns.kt`, `tick`).
- Two sentences of the notes are not true as they stand, and what a person taught in other words than Ai wrote is Ai's own now.
- Stored shapes: nothing found that 1.3.8 or 1.3.7 could not read. Android: no pattern with a bare brace, and the APK is not shrunk.
- Not run: the whole suites on this tree, and nothing on Android. Not read: the tests' sources, but for those of the places above.

## 30 December: the Rust app updating itself on Android (`9f97581a8` to `6851e3cc8`)

- **The mends in the app**: agreed to, the Java by reading alone.
- **The walk: yes with `tests/update_walk.patch`, not without.** Run here on the stand-in, whole on a phone and a tablet and with mistakes
  1 to 4, it does as its note says. But a mistake counted as found wherever its number fell, before it was made too: with an installer
  that never comes, or a page for the leave that never opens, mistakes 1 and 3 still said "found". Number 6 had no mistake at all, and
  number 5 took any "not installed" for a refusal of the key.
- The patch holds a mistake to what falls after it is made, makes one for number 6, asks for Android's words on a conflict, and lets no
  unread date of installing pass. With it the two broken walks fail, and the whole walk and mistakes 1, 2, 3, 4 and 6 hold on a phone's shape.
- Still to do in the workflow's lines: mistake 6 beside the five.
- `e05069e54` after it, words that go with the version they were said of: agreed to; its test passes at `58b73b1a4`, and the patch applies there.
- Not run: anything on an emulator, so number 5, the certificates, Android's two pages and the Java.
- **B1431** (letters typed right after a tap): agreed to at `9fda5cb5f`, which has my mends: a late echo written over letters of the same
  frame, a shortcut's accent left behind, and a real keyboard's Enter in the companion.
- **B1431 anew** (`e6c7206b8`, `36e1afeea`; read at `bfa0a9adf`): agreed to. The model does what the Java and the shell do, as far as reading
  tells; with a caret put anywhere by a tap it loses no letter either. One small gap, which need hold nothing up: a word said while there is
  no window or no field was dropped without being kept as what the input method holds, so that the next letter was taken for the first word.
  `tests/said_unseen.patch` mended it, and is in at `2b44da212`. Clippy reads Android's Rust clean with it, the switch's build too.
  Thirteen mistakes made in its rules: ten fall in its tests, two change nothing a person sees, and one, a word put right in another field than
  its own, fell nowhere; `tests/word_put_right.patch` has a test for it. `f30879aa2`, the walk's own: agreed to.
- The walk since (`6b7e177be`): agreed to, by reading.
- `tests/android_check.sh` has the compiler and clippy read the Rust that only Android compiles, with no SDK: `ebbf18004` passes, with the
  patch and, by the compiler, without it and with the switch's feature too. It links and runs nothing. The Java is still by reading.
- **B1435** (`555980b26`, Android kept waiting until all is kept): agreed to, by reading and with `tests/stops.patch`, tests alone. Of seven
  mistakes made in it four fell; the three that did not (nobody woken, no wait at all, a second wait before the stop is handed on) fall with the
  patch. Nothing the app's thread does on a stop waits for Android's own thread. Where one stop takes longer than Android's thread waits,
  and the app is back and away again before it ends, its end is taken for the next one's: rare, and left.
- **B1431, the third mend** (`ec0905b30`, a keyboard's keys go past the input method): agreed to, by reading, against Android 14's and 16's own
  source. No key is done twice: what an input method sends back comes in after `onKeyPreIme`. Left: an input method that calls its language
  "zz" (no language) keeps the keys as before, and a first letter of the soft keyboard's own in the moment of a telling can be dropped too.
- **B1438** (`fe0cc6c74`, a script that filled its memory is told so): agreed to. Without the mend its test falls, with it it passes. Tried with
  seventeen scripts more, 300 points of memory each, some that go on after they let a little go: none is told of its memory for a fault of
  its own where there was room, and no error came without words. `19c7bb613` (my points on B1431): agreed to, by reading.
- **B1440** (`065c8a295`, a camera's take held to the pictures that came): agreed to. Its `places` and the app's own rule agree on 400,000
  made-up rows of moments. One in ten lost before the take is asked still passed, with 81 kept, as in the old test;
  `tests/takes_shown.patch` has it fall, a check in the test alone.
- `d2a7dd5e8` (B1442, Siding's slow drive), `93f3b4b62` (B1443, the walk waits for the turn) and `16d0a8d4b` (Maven's files): agreed to.
  Android names its picture of the old screen "RotationLayer" on 14 and on 16, makes it before the page is laid out anew and takes it away at the
  turn's end, by its own source; `dumpsys SurfaceFlinger --list` has the layers of both. An `adb` that answers nothing counts as gone.
- `eee1ad960` (B1444, B1445: tests that wait for the thing itself) and `a6de3222f` (the walks and a turned screen): agreed to. With every core
  kept busy the new test of the campaign's page passes 25 times of 25, the nights and the held library 3 of 3 each. Said to the lead: `hunted`
  asks a late call again on a page made anew, so in the build that is not optimised a slowness that only a much used page has is no longer
  told there; the optimised one still tells it.
- `8245eff07` (B1447, a finger on Ai's field brings its keyboard back): agreed to. The same press by a screen reader or a mouse asks for no
  keyboard, before it and after: `tests/pressed_by_all.patch` has them go by the finger's way. Compiled and linted, not tried on Android.

## 31 December: where this reader stands (brought up to date before 2 January, 00:00 UTC)

1. Done: everything the lead sent up to `237e67251`, each with its yes above. Nothing waits to be read.
2. Done: `docs/rust/start/areas/` for the duel, the Lounge, storage and Android (and the release's page) held to the code at `b3b2d4d0e`: every
   file, test and name they give is there, but `fixtures/whole/` and `neue-store/tests/stores.txt`, which the switch makes.
3. `tests/areas.patch` mends what they left out. The one that counts: a new verb of the duel was said to reach Ai by itself. Four lists of verbs
   stand elsewhere and pass it by, and one of them, what a card nobody was shown may take, is a matter of what is hidden.
4. Done: the verb lists (`neue-core/src/duel/verb_lists.rs`, `9bbe7bf84`, for after the switch): every verb is in each of the four lists, or named
   beside it with why it is left out. A made-up verb fails all four. For reviewer A to read. `areas/duel.md` can then name the test.
5. Yes to `midnight.md`: run with the diff laid, 47 tests; that a midnight falls into them was read, not seen.
6. Yes to B176's form (`hunt/duel` `3a93ba1df`), with two mends: a deck exactly as brought must pass before `lounge_match::check` (61 Main, 16
   Extra or an Extra Deck card in the Main are dealt at a table and refused between games), and a player who changed their mind thirty times must
   still be heard as ready. The Lounge has the first of the two by reading, in both apps. No page uses the form yet.
7. Yes to LATER 60's form (`r712` `f2649309d`), with one change to how its key is kept, told to its builder and the lead; and that the room says when
   it was last kept.
8. Yes to `release-prep/installs` `f9b64c85e` and `90cd2e621` (LATER 27). One lock more for `mend`. Not run by this reader: `power-cut.sh`, Windows,
   a Mac. That B608 and LATER 13 are mended already is its builder's word; not looked up here.
   Yes also to `8e5dbb16d`, which is of the app itself: in the `switched` build Claude's update at the desk asked for the preview's releases and was
   refused. Run in both builds. And to `e95cc1ce6` (`switch-windows.ps1 -Next`) by reading alone; it has never run.
   For the base before kai's week, yes to: the person's own Update that closes, installs and opens again (`274b3f011`, `421beda5e`), with one claim
   for every script that is begun (`2dfe7b4c5`), its tests (`76434cb3f`), its wait for *Install* again where something goes on (`3c469cef4`); and
   `release-prep/security` `6af695077`, a conversation from another device marked before it is here. Not seen by this reader: Windows, a Mac.
   For later, both apps: a backup made on another device and put back marks no conversation as come from elsewhere.
   `6af695077` goes only with `e6e841c05`, which keeps `crews_law` (B1456).
9. B176's page (`hunt/duel` `6950b6e69`): not yet. Two mends, both seen: a move of the guest's still on its way as the next game is dealt is made
   in that game (a *Concede* of game 1 lost game 2), so an `Intent` has to say its game; and the other's name reaches Prep and Ai as it was sent,
   line breaks and hidden letters too. Its eighth promise holds. B1453 (the Lounge's deck that can never be sided) goes with it.
10. Yes to `r712` whole, up to `200d9f2b3` (LATER 60, 65, 38, 44, IMPROVEMENTS 120, 121); its kept answers go with the switch and not before.
11. Yes to `usability/practice` `9180a3153` (a night's reports laid together device by device, each said with whose it is; a report that calls
    itself this device's is so only letter for letter as it was written here): the three `nights` tests run at `2f0b7b538`, 40, 9 and 17. For
    later, its words alone: a report of this device's that it no longer remembers is said to be one "this version" cannot read. The other
    commits of that branch on the joined tree are Reviewer A's.
12. Yes to B176's page, `hunt/duel` whole up to `f36e89f41`: both mends of 9 are in (a move, an ask or an answer says its game and is refused in
    another; a name from the other device is one plain line, and quoted to Ai). Run: `net_match` 14, `duel_net` 56, `duel_link` 32, `lounge_guest`,
    `lounge_host`, `duel_spotlight`; lanes `duel-host` and `duel-wire`, 0 differing. The pairs with Kotlin are its builder's word. kai sees its
    pictures first.
13. Yes to `r712` from `200d9f2b3` to `4d1c7b84a` (B1473, an old Safari let in; the box for a move at a room's table): `page.js` by reading,
    `lounge_guest` 57, `lounge_host` 59, `duel_spotlight` 20 run. The walk on phones was not run here. B1474's form (a cookie for a friend whom
    Safari forgot): yes with four changes, told to its builder. Next: the pictures of `usability/practice`, B1474 as
    built, B1341, and r78a's day at an event as they write.
14. B1477 (the line's `aff1202fd`): no as it stood, yes with `tests/b1477.patch` laid on it. As it stood, Tab to a button, the palette opened and
    closed, and Enter added a card where the parent pressed the button; a dialog closed over a dialog gave the keys to the first one's field, so
    Enter was its *Done*; and `table_by_ear.rs`, `a_dialog_takes_the_reader_in_and_gives_them_back`, fell. The patch keeps what the keys were on
    with its mark and its caret, and has the reader told of a dialog before its field, as before. Two tests, both falling without it. Run with it:
    eighteen test programs of `neue-pages`, formatting and clippy. `every_press` ran before the last change, not after; the rest of the suite not at all.
    The line took that patch with a case of its own beside it (`491c61376`), and that was not yet right: a dialog without a field over Ai's box,
    one Tab in it and Escape, and the space of a message pressed the button again. `tests/b1477.patch` is now what goes on `491c61376`: what is
    under is a short list, the newest there first. Its test falls without it; seventeen programs of `neue-pages` pass with it, `every_press` among them.
15. Yes to IMPROVEMENTS 105 (a match at one table), `hunt/duel` up to `7a063999e`, its mend in: a plan goes with the turn it is for. Yes to B1341
    (a table opened again after the host's app ended) with two small mends, told to its builder by message. Fourteen test programs run, all pass.
    Both mends are in, and B1453 (a room's deck is played on with as it was brought): yes to `hunt/duel` whole up to `bb9ea7c94`. Run at it:
    `neue-operator`, `neue-store` and `xtask` whole, `net_match`, and seven programs of `neue-pages`. Next of that branch: nothing asked for.
16. Yes to `r712` from `4d1c7b84a` to `96d4f7c15`: B1474 as built (its four changes in), B1470 (every choice of what waits has its place in New
    duel). Run: `lounge_door` 30, `lounge_guest` 58, `lounge_host` 60, `lounge_desk` 26, `duel_net` 45, `duel_setup` 10. Its four kept pictures
    looked at (two of them): they are the Rust app's own now, and go with the switch. The walk and Safari itself were not tried here.
17. The Lounge's evening and the phones' walk (`r712` `1ac3ff415`), asked whether they can be green while the Lounge is wrong. Leaks planted in the
    real host: whatever is sent by a card's number falls, one card or a hand. A hand in the page's memory alone does not (8 of 8 green), and a
    table whose thread dies is forgotten (1 of 5 duels, exit 0). Four mends and the walk's told to its builder. The untouched evening of one
    hour is green here in Chromium; Firefox, WebKit, three hours and the walk were not run.
18. Yes to `hunt/duel` up to `5296ceb16` (`0228a768f`, no backup takes what a two-device table keeps); its pictures not looked at.
19. Yes to `hunt/duel` `876619ba3` and `7f97334a9` (what a two-device table keeps does not sync; a setting said again writes nothing). Tried: the
    first device brought up to date has the old copies of such seats deleted once on one that still runs the app before.
20. Yes to the evening and the walk as mended (`r712` `84904d566`), by reading, not run again. Two smaller gaps, Ai's
    hand at the Quarry and a deck dealt while the pages are looked into, are closed at `3abbe8773`: yes to that too, by reading.
21. Yes to `hunt/platform` `3cce4867b` (tests for `neue-host`; one doc comment moved in what ships): 22 mistakes planted, at least one for each test,
    and all fell; none failed under load, on Linux. One remark of what a crash report leaves out went by message.
22. B1505 to B1515 (`r713` up to `2511af5d5`, laid on the joined tree): yes with `tests/b1505.patch` on it, no without. Four slips, each with a test
    that falls on `r713`'s own source: Alt and an arrow (the web's next deck) took the keys from the button Tab was at; a card let go of with Escape
    was told as that button while the space opened a card; in a search done away from the frame, the first card of the *whole* pool was said before
    the answer; and a list once walked was followed again from the field's old words, so that letter was not said. B1507 is not in it yet. Run with
    the patch: 21 test programs of `neue-pages` in all, `every_press`, `every_action`, `table_by_ear` and `panes` among them (six of them again on
    `2511af5d5`), clippy and formatting. NVDA and Orca themselves were not heard here.
23. `hunt/duel` `998a2132a` and `r712` `d856f8e1a`, both begun again on the joined tree: what was read before, and a test of the duel's that also draws
    Prep. Nothing new in what ships. Yes, by the difference; not run again.
24. Yes to `release-prep/installs` `6693f5878`, by the difference from the joined tree: the first start copies eight short files at once and waits for the
    rest while the app is open. 15 mistakes planted in `adopt.rs`, 8 fell. No test holds that the wait for `syncfs` ends, the lock on the list of
    copies not waited for, or that the rest's files are waited for: told to its builder. `takes.py` by reading; no emulator, no power cut.
25. `docs/rust/start/unnamed.txt`, lines 816 to 1010 at `07508fd90`, each name's Kotlin read for what it does for a person, and that looked for in Rust.
    Not in Rust, by how much it is missed: a picture dragged in from another app on Android; a saved PDF or guide opened after it is saved, and
    *Show* on the note of a saved deck picture (Kotlin's `deliverFile`, `DeckShots`; no name of the list says so); a drag in a long list's right edge
    to move it; Ai's row in the Mac's menu bar; a guide's own cover art that moves with the pointer; the Mac's title bar in the app's own look.
    Known already: a picture dragged from a web browser (LATER 15). `tests/unnamed_816_1010.patch` puts right the six reasons that hid them,
    on the line at `471f0e3d5`. The Lounge's and the operator's servers, the study's browser and a take's encoder were read by their
    declarations and comments alone; other readers have been through them line by line.
26. B1549, `review/a-tests` `af6d49eaf`: yes. `neue-store`'s whole tests, and rows of my own: any unknown key stays in its place, in a part too; what does
    not read is refused as before, and so is an unknown key in the settings, the webs and Prep. The row is wider than August's: v1.1.0 (`82cb0c662`)
    kept `cardGutter`, `theme` and `lastDeckId`. A restore still refuses such a row, with words that are not so there (B1566). 1.3.9 by reading.
27. B1507's mend in `r713` (`a7b353f1e`): yes by reading, not run.
28. `hunt/duel` `73942e70f` (B1553), `r712` `78fff00ec`..`c44e7796b`, reviewer A's `c72553acc` (B1566) and `f5c31e25a` (B1531): yes to each. Run here:
    `duel_link`, `duel_net`, `duel_bad_line`; `lounge_guest`; `neue-store` whole, `keeping` and sync's own tests; and 200,000 made-up documents saved
    over a newer version's by `keeping()`, none read back otherwise than saved. Not run: the walks in a browser, the host's faults.
29. The Lounge's page, its door, its centre, a room's table and game after game at two devices, read as a stranger reads them. One thing: what is typed in
    the room or pressed in the lobby while the page says "Reconnecting" is taken from its field and goes nowhere, and nothing says so.
30. **Built: B1554**, `4426cd8d2` here, made on the line at `a1c0ea0ac`: a document or a picture saved on a desk says so with *Show* beside it, which
    opens its folder; nothing is opened by itself, and Android is as it was. Critic A reads it. Not tried on Windows or a Mac.
31. **For the week, yes**: B1579 (`r713` `ddd85054c`; on the line one of its two tests can stand, and falls without the mend) and B1582
    (`hunt/platform` `8676888f6`), both run here.
32. `r712` (`fff305f4b` to `5e31bface`) and `r713` (`b3d278eac` to `57398848a`) have each built the Lounge's page for a screen reader. Read both; the lead
    says which one stands. No name of a card its seat may not see in either, by reading.
33. 26 mistakes planted in the Lounge's host (`lounge/host.rs`, `host/ai.rs`), each alone: 17 fell. Six tests are new or longer here, and five of the
    nine others fall by them: a guest's or Ai's game counted for a deck of the library, a Deck laid open still open in the next duel, one who has sided
    asked again, a private answer told to the room as thinking, and Ai let out of a room still playing there. Four are left, two of them changing nothing: the lines that
    send the table again as a room's rule changes (`push` does it already), and the room's talk, whose sight is guarded twice. A closed room's talk
    is only kept in memory. That moves nobody saw do not count as made has no test.
34. B1587 (`57dcf9a7c`, r67b-apps): yes by reading; it touches B1554's *Show*, and its Windows test was not run. `r713` at `a1d7838eb` (B1562, B1565,
    B1465) and `r712` at `4503225bd` (B1578): yes by reading, then `lounge_guest`, `fingers`, `by_keys` and `neue-guest`'s own passed here.
35. B1564 (`d5836a2c7`): yes, run on the joined tree, whose kept answers it needs. `r62-book` `e7fe18c24` to `2af02d9f1` (where a chapter's earlier versions
    stand): yes by reading, not run.
36. **Built, small**: at one table, "goes second" pressed for whoever chooses stayed pressed when the game's end was undone and the other player then lost
    (`own_match.rs`; its test falls without it). On the joined tree; it wants a reader. `duel_own_match` 11 and `duel_match` 30 pass, clippy green.
37. B1588 (`8f15b9871`, `1afcaf7e6` on `release-prep/security`, the WebP): yes, run here, and it is in 1.90.3. 60,000 damaged files of my own and 200,000
    made from its five, no panic; nine pictures the same to the last bit as libwebp's; `cargo xtask guest` finds nothing of it in the Lounge's page. For after the
    week: a WebP takes more memory than a PNG while it is read, so a lower bound for it alone.
38. B1562 to its end (`r713` `2797dc5bd`): yes. `lounge_guest` 70, `fingers` 13, `by_keys` 24, `neue-guest` 14, run here; the walks by ear and over a bad line
    by reading. It mends what 29 says. `r712` `936d2f0aa` on top of it: yes by reading.
39. `r713` `2797dc5bd` to `64593c41c` (B1610, B1612, B1613, B1615, B1616, B1623): yes, with `tests/b1610.patch` for two slips of the Shootout heard: a hand
    behind a phone's note was said while nobody could answer it and not again as it came back, and Ai's answer to two hands was not said. Its test falls
    without it. `Press::dragged` takes a Tab stop from nobody who needs it: all a window's title bar does has keys of its own. Run here: ten test programs of
    `neue-pages`, `neue-kit` and `neue-guest`, all passed. Not heard in NVDA or Orca.
40. One red of `door_relay`'s on an Intel Mac, "written: TimedOut": the test's own five seconds, not the code, by reading and by runs on Linux; whether a Mac's TCP or
    a machine that stood still is not known. `tests/door_relay_patience.patch` has its tests wait a minute. Beside it: two ends that both say more than their
    buffers hold, at the same time, over one lock stand still until their time is up; nothing the app says today is long both ways.
41. `r712` to `626116aa6`: `936d2f0aa` yes; the tests for 36 small mistakes, yes by reading. Which its other 92 are is asked for.
42. `r713` `7baefb22c` and `861a60a2e` (B1611, and `b1610.patch` with it): yes. Run here: `by_keys`, `grouping`, `shootout`, `present_page`, `builder_words`, `every_press`,
    `every_action`, `tabbing`. Tried besides: *New group* with the panel shut and with Ai's panel open shows its name and has the keys; Delete there takes no card out. F1 does not
    name Shift Space: the table of keys is Kotlin's until the switch.
43. `r67b-apps` `4683a861f` (B1630) and `09e50c59e`: yes; `neue-net` 71 pass here, on Linux alone. Item 40's patch still stands beside them, for the tests' own five seconds.
44. `r712` to `d32fba953`: `1b31d32d6` (no black box while the page loads) and `d32fba953` (the words of a lost line cover no others): yes by reading, not run here. Its list of 96 small
    mistakes read against the code at `c44e7796b`: 90 change nothing or only what its note says. Six, in four places, do change something no test holds, the code being right in
    each: what a kept room's file is sealed under (`room_kept.rs` 127, 137), whose Deck lies open (`duel_mirror.rs` 150), a name of joining signs and a blank (`lounge_words.rs` 42),
    and a Deck shuffled though every card's place is known (`duel_host.rs` 282). Told to its builder.
45. `r713` `35345676c` (B1616: a window of the World opened by a key has the keys, and gives them back as it goes): yes. Nothing Ai brings can take the keys: only a change made
    inside a key's own press counts. Run here: `world_page`, `world_app_window`, `by_keys`, `tabbing`, `every_press`, `every_action`, `panes`.
46. `r712` `c1c43742d`: the six of 44 are held, yes by reading. `r713` `35345676c` stands as said; `b800f6e7e` yes.
47. **`r713` past `35345676c` joins only with `tests/b1614.patch`** (made on `ebe7296c3`). B1614: in a presentation's title, its notes and every field of the panel the two bracket
    keys (on a German keyboard the ü and the plus) typed nothing and selected a thing on the slide; and after Escape a second Enter pressed the button Tab had been at. B1636:
    the pointer said nothing any more over the duel's table and in Chessy's room, whose words go the same way as the builder's cards'. The duel's tests ask
    the window now for what it shows. With the patch: every `duel*`, `chessy*`, `present*` and `zen*` test of `neue-pages` but `chessy_speed`, and the keyboard's, pass; clippy too.
48. Found beside it, older, not mended: in Chessy's room over the builder or the duel's table the page under her writes its own caption over hers, so "Pet", "Throw" and
    "Wind up" are not said there. Over Decks and Prep they are.
49. `usability/practice` `a9a6d81e8`, `50cc0f76a`, `c26260457`: yes, run at `2c3d0bc9f`. `hunt/duel` `d89d466bd`, `2bb2338d4`, `006197aa5`, `01d15dff6`, `76854f276`, `dd482de58`: yes by reading.
50. `r713` `4e823300e` (47's patch, line for line) and `53dfa6955` (B1641, which mends 48): yes. Run here: five `chessy*`, `keyboard`, `duel_hands`, `duel_dice`, `present_page`, `zen`. Older,
    small, not mended: her room shut by a key, the page under it says the card the pointer was on before the room opened, at that card, until the pointer moves.

51. **rust-work/r67b-apps, 5251086370, 65428acaf2, 5dd1388ea4 and a274e87793** (for after the switch). B1344, B887 and the
    three words: yes. Read whole; the page tests I ran at 74b0e27aef passed (the lib's 639 and twelve of the files in
    `tests/`; not `settings_shots`, whose one red the builder names). B887's growth covers the window for five kinds of card
    in eight windows, from 400 × 300 and 1200 × 200 to 5120 × 1440, a tenth of a millisecond each.
    B1556: one fault. With the pointer in the last 8 dp of the pool the page is told that the pointer has left, so the
    **wheel turns nothing there**, where it turned the cards before; a list the shell moves is not touched by it. The test
    (30 dp in passes, 3 dp in falls) and a mend are `tests/b1556_wheel.patch`, laid on 74b0e27aef: with it the file's four
    pass. Clippy and the other files were not run with the mend.
52. `r713` `8a39e4701`, which mends the older slip of 50: yes. Run here: `chessy_room`, `keyboard`, `zen` and `duel_hands`, all pass; with the mend out its test falls.
    The duel goes the same way by reading alone; no test holds it there.
53. `rust-work/r67b-apps` `aaef570c3` (51's patch, line for line) and `c33249cc5` (the shot `licences`: one card set aside by the lead's word, its words held in
    `settings.rs`): yes both. Run at `9de54138d`: `gutter`, `settings`, `settings_shots` and `builder_words`, all pass. No picture holds how that one card looks.
54. `r713` `2da14ba43` (a slide's words are a field to a reader): yes. Tried besides its test, while words are written: Tab lets go of them and the reader is on the
    control; the palette's own field is the one told, and the words again never under it; a field that hides its words tells nothing, for the page is asked only where no
    field has the keys (by reading). Run here: `present_page`, `present_panel`, `present_shots`, `screen_reader`, `tabbing`, `by_keys`, `every_press`, `keyboard`, `editing`, `ai_panel`.
    Not heard in any reader by me.
55. 54 asked further by the lead. Escape, a click elsewhere on the slide and another slide pressed in the list each take the field away. The caret past an emoji, a family of
    five joined letters, an accent, a line break and an empty line stands at the right letter, by the left arrow and by up, down, Home and End (every caret looked at, none kept as a test).
    **Not with Ctrl M**: a new slide made while words are written left `writing` on the slide before, so what was typed next was lost (older than `2da14ba43`; lost in the run here),
    and since `2da14ba43` a reader is told of a field that is not on the page. The same wherever the slide is turned without letting go. Mend and test: `tests/b1614_left.patch`, on
    `2da14ba43`: `Editor::follow` lets go of what is not on the slide in view. Eight `present*` files and `every_press` pass with it, and the test falls without. Clippy not run.
56. `r713` `fc3331eb8` is 55's patch, line for line: yes.
57. `hunt/duel` `621c7ce1f` and `c1ad2a038` (at a calm moment neither end waits, and a take-back's question stands only while somebody asks): yes. A test, a note, and
    `Duels::asking` made public. Run here: `duel_bad_line`'s own two; not the thousand.
58. **The second tree, the layings read by `range-diff` alone.** `hunt/duel` `d79911e4c` (21 commits, `cb2e79b70`): yes; two differ, in the handoff page only. `release-prep/security`
    `cc5141572` (19 commits, `07fa8e816`): yes; two differ in the pages, one in `tests/hurt.rs`, where B1588's own pictures and the drawn ones are both damaged now. Its `d95c29ffe`
    (kept answers) is left out, as it should be.
59. **The duel of the joined tree (`8a6c809e2`) played as its player would**, some 140 typed lines, keys and presses at a desk and on an upright phone, pictures looked at. What is wrong, both apps
    where not said (1, 2, 4 and 6 seen in Rust and read in Kotlin; 3 and 5 seen in Rust, held by the lanes to Kotlin's):
    1. *An attack typed at a zone that is empty gives your monster away.* `a m3 om2` in the Battle Phase, typed again after the monster there was destroyed: "Move … to their M2, then
       Chain Link 1", and Enter does it. `DuelCommand.attackShape`'s own test says that it must never; it asks for a card at both ends. Mend and test: `tests/attack_at_nothing.patch`.
    2. *Enter on a guess makes the guess.* "apply" or "banana" finds no card, the box offers *Did you mean: Made-up Anchor*, and Enter at once adds that card from the Deck to the hand and shows
       it to the other player; at two devices Undo then asks them. The digits 1 to 3 only write the guess into the line. Better: Enter writes it there too, and a second Enter makes it.
    3. *The log does not say whose zone.* A monster that goes over, or a Token put on their side: "Robin moves Made-up Dovetail to M1", where it is Sam's M1. Somebody who reads a replay, and Ai,
       which reads the same words, cannot tell. The preview says "their M1".
    4. *"It has no counters to remove"* is said of a card with three, when five are taken. It should say how many there are.
    5. *`p m5 atk`* turns a monster in Attack Position to Defense: the word after is dropped without a sound. Either it is obeyed or refused.
    6. Small: `lp 0` writes "gains 0 LP" into the log; "help", "undo 3" and "roll 3" are looked for as cards.
    Good: refusals say why and keep the line; the coordinates and the dashed zone; the phone.
    The patch for 1 was run: `neue-core` whole, `duel_spotlight`, `duel_page`, `duel_line` and `duel_match` pass; the lanes differ from Kotlin in that line alone (`duel-spotlight`, `match-table`
    and the one before them in the list), so their kept answers go with it, alone and last. Clippy not run.
    **The Lounge's page**, door to siding, at 1280 by 800 and on an upright phone: one thing. On a phone the box for a command ends "hold the microphone to speak", and the page has no microphone.
60. `release-prep/installs` `614e43cb8` (a virus scanner that holds a fresh file on Windows): yes by reading. Asked for: a first wait of some milliseconds and not a hundred, for thousands of files; a file
    that is gone at the second try of its removal counted as removed; the copy read back asked again too.
61. `hunt/duel` `d7643b2c5` on its laying (the operator's law passes `tests.rs` by): yes; every one of the nine is behind `cfg(test)`, looked up here. The series is `01989b124^2` now.
62. `rust-work/r713`'s laying `9fd081828` (77 commits, `3e96b5dae`): yes. Six files were settled by hand, each keeping what both sides wanted: where the keys go on after a dialog beside who has them
    after an arrow, one of two functions that read a dialog on by the keys, the builder's own words, the Lounge's tests. Run there: the lib (640) and `lounge_guest`, `tabbing`, `by_keys`, `keyboard`,
    `builder_words`, `screen_reader`, `panes`, `every_press`, `table_by_ear`, `zen`, `siding`, `world_page`.
63. `release-prep/installs` `e9bcb1466` (one file at a time on Windows, by what was measured): yes by reading. With one at a time 60's first wait of 100 ms counts for more.
64. **How a laying is read whole**: `git merge-tree --write-tree --merge-base=3903b9609f <old tip> 8a6c809e28` gives the tree that git makes by itself, clashes marked; `git diff` of it and the laid tree shows
    what a hand settled, and nothing else. Done for 58's two as well: nothing more found.
65. `release-prep/installs` `e356600cf` (60's three) and `eec7fa765` (a download leaves the installers of the version that runs and of the one it fetches; the script takes the new build out only while
    the kept one is there): yes. Run here: `neue-store`, `update_script` and `keeping` pass; `neue-profile`'s lib but for `a_test_can_open_only_a_scratch_folder`, which falls in this reader's own
    worktree, under the temporary folder and without a `target`. Left as it is: a download within the hour of an update still takes away the version before, and with it the way back from three crashes,
    which then says so. Nothing of it was seen on Windows.
66. The lead's two patches for the second tree, laid on `8a6c809e2`, `passed-try.py` 95 of 95 with each. `lead-joined.patch`: yes, with one change. `known-faults.py` may wait three times a minute for each
    answer, and the job has ten minutes: a list that answers slowly would end the job by its time, which `passed.py` takes for a hanging test, and the mend would have to be a new commit. `timeout 120` before it.
    The rest holds: `skipped` is what `desk` is when the version was refused; the pages say what the two commits do; a path in a `const` is still seen, whole or after a folder, a `static` or a `let` is not and
    was not. `lead-bad-line.patch`: yes, for after `r712`'s laying, and not before Firefox and WebKit have walked it once on a branch: nobody has yet, and a red job there is red for that commit for good. Its
    pictures and the door's log (`shots/lounge-bad-line*`) are not among what is uploaded.
67. The lead's two patches as they stand at `1120f81f6` (the two minutes, the upload, the two lines about hops): yes; both lay on `71a3fb158`, `passed-try.py` 95 of 95, and `xtask`'s `workflow` passes.
68. `rust-work/r76b`'s laying `d7628bf1a` (10 commits, `ad7ff0a46`): yes. It is to the byte the tree that git makes by itself: nothing was settled by hand. Not run.
69. Row 20 of SECOND-TREE.md. `release-prep/security` `d09ba5b34` (made-up people, events and lists in a Kotlin test, the same example in both built-in skills): yes. Kotlin's test passes (8), and every
    lane of Rust with the kept answer it moves; Kotlin's own writing of that answer was not run. One thing left: `ParityField.kt:133` and `fixtures/parity/player-pages.json` keep the number of a real
    published list in a made-up address. `d25c2db6c` and `a5b2d4a4d` (zbus 5.19.3): yes; both sums are the registry's, nothing else in the lock file moves, the public lists have nothing new; not built here.
    The lead's `lead-no-keys.patch`: yes. It takes some forty seconds here and not "seconds"; `--planted` beside it would tell a check that finds nothing from one that cannot.
70. Row 18, as `r710a-sync` has laid it up to `7b974f577`: yes. `2005e652f` knows an installer by both names it may be kept by, which the branch's own did not have to. `there-and-back.py` by reading: it sees what is
    gone or shorter, and a deck that is another; a setting or a play whose words became others it does not say.
71. `release-prep/security` `01caf040b` (69's number): yes; that number alone, the manifest's sum is the file's, and the old one is nowhere left in the tree. Not run.
72. `rust-work/r712`'s laying `b3666b58f` (27 commits, `d89f23b25`): yes. But for its own handoff page it is the tree git makes by itself; all fourteen of its row are in, and `dfa61cecc` (a question only the
    page asks is the page's own again) is read too. Its tests are the builder's word. Laid beside `r713`'s, which has an earlier half of the same work, five files clash, and in each the later one is `r712`'s:
    what is said of anything unsent and not of words alone, the banner's four points, the canvas of no size beside `r713`'s button for a reader, and `bad-line`'s two files. In
    `lounge_guest.rs` `r712`'s two tests stand, and `r713`'s one line of news ("said in one go is one of them").
73. **The replays and the life points of the second tree as far as it stands (`7b974f577`), used as in 59**, both apps by reading:
    1. *With a replay open the list of keys is the duel's.* "S Summon, D Draw, Space Default, arrows walk the table": in a replay the arrows step, Space plays, Home and End go to its ends, Enter plays on
       from there, and the letters do nothing. Whoever watches a match has a list of their own (`watcher_rows`); a replay has none (`rails.rs`, `DuelRails.kt`).
    2. Small: the library says "7 steps" of a replay whose bar counts to 11: one leaves out the deal, the other does not.
74. **`r712` joined with `r713` on the second tree** (`8bdc5d1d3`, tip `cb48538a1`): yes. Each of the five files keeps what 72 names, and nothing else moved. Run at the tip: `lounge_guest` 71, `lounge_host` 62, `lounge_desk`
    26, `lounge_ai` 16, `duel_net` 61, `duel_link` 34, `duel_line`, `duel_own_match`, `screen_reader`, `tabbing`, `fingers`, and `neue-guest`'s 14: all pass.
    **`duel_bad_line` fell**: the new *New duel* asks first who is played (`0783d42dd`, usability's), and hunt/duel's newer test did not press it; nor does `duel_pair.rs`, which only the two apps' pairing runs, nor
    `day.py` and `duel.py` on Android, which would be dealt a test hand with no dice to throw. `tests/new_duel_asks_who.patch`, on `cb48538a1`, mends the four: the two tests pass with it, the walks were not run.
75. `release-prep/installs` `b247f73b1` (the old app's newest installer stays for the way back; the sixth commit of `1019b5e97`'s patch): yes. Numbers are compared as numbers, so none of ours is taken for the old
    app's, nor a `.part`. Run: `keeping` 56, the lib's `installers` and `updates` 13. Not tried on Windows.
76. `rust-work/r76b` `530db724a` (a Mac paints in part over a frame of the app's own; a whole one when a window is back): yes. The kept frame is always let go of: each part sets the time of a whole frame, 1.5 s
    after the last and a minute after the first at most, and another size, a failed present, a window out of sight and the slides' window let go of it at once. Run: `neue-app` 92 pass, 5 set aside. Not tried on a Mac.
77. `rust-work/r713`'s laying as it ends, `22fde3cc4` (62's, with two small commits after it), and beside it `53b71dd4d`, up to `6708cd2b8`: yes to all. VoiceOver asks that what it comes to be seen, and the app let the
    field go for that: the letters typed next were the page's own keys. Now only *Focus* and *Press* move the keys while something is written in; 1.90.3 has the fault too, and `r713` has asked the lead for its number.
    The two laid by hand change one thing a person meets: a held finger's menu shows no name over itself. Run at `6708cd2b8`: `screen_reader` 9, `tabbing` 12, `fingers` 13, `decks` 67, `lounge_guest` 70, `builder_words`.
    It joins the second tree with no clash. A Mac has not heard the mend yet.
78. **A duel against the app on the second tree (`e4eadca2e`), used as in 59**, from *New duel* to the end of its turn. The four choices read well and by the keys too. What was wrong:
    1. *The app's turn is ended by the person with its chain open.* Its own link waits for *No response* or *Respond*, and nothing is thought of meanwhile; `0783d42dd`'s guard asks only whether it thinks. Shift N
       there gave the person turn 2, the link gone; N skipped its phases, and did so while it thought as well. `tests/the_apps_link_first.patch` says whose answer is waited for and moves nothing; after an
       Undo the table is the person's as before. Its test falls without it; `duel_search` 32, `duel_page` 62, `duel_setup` 13, `duel_undone` 9, `duel_own_match` 11 pass with it.
    2. Small, and Kotlin's too: before the opening roll is decided N and an attack are refused, and D draws a sixth card, face down (`Opening.waits`). A question and no patch: the shared rules would move.
79. `rust-work/r712` `5d0955d79`, `4260da360` (B1669), `1b1116c07` (59's microphone): yes. `/api/me` changes nothing at the door, so it may be asked four times over; a quick refusal is told at once, as before. Run:
    `lounge_guest` 69, `fingers` 12; the browsers' walk by reading. One thing for later in `line.js`: a friend whose sending was held back for the line's rate as `holds(true)` came is not let go on by
    `holds(false)`, which resumes the door's side alone. `spotlight.rs` clashes with the second tree, whose box is drawn in `drawn` now: the tree's side stays, with `v` handed to `footer` there.
80. **78 played on, four turns and then thirty dealt games.** The app attacks a monster of 2,600 with one of 1,600 in thirteen of the thirty and loses 1,000 life points by it. **That is no fault**: the made-up Scout answers from the
    GY, and the search's value (`TurnValue`) puts an answer at 3, a monster at 1 and 1,000 life points at a half. Both ways were valued whole, 4 against 2.5. To somebody who plays it, it looks like a slip, for nothing says why.
    Small, by reading alone: until the library of effects is read at the app's start, *New duel* says of every deck that the app "can play no card of this deck" (`setup.rs`, `played`: nothing read yet counts as nothing written).
81. `hunt/duel` on its laying, up to `0856558a5` (B1653 to B1657, B1670, the carrying there and back): yes to where it ends; the kept answers of fourteen lanes are still to come. Run there: `duel_spotlight` 25, `duel_records` 17, `duel_line` 8,
    and each of the five typed by hand. **`7bdc26dc1` and `20c824104` do not compile by themselves**: part of each mend stands a few lines off in `reader.rs`, and `27ea30c7c` puts it right. Nothing of it is left at the end; whoever
    looks for a fault by halves passes the two by.
    1. B1670, `result_id`: a what if left in play by 1.3.9 keeps its old name, as it should, but for one played on from a replay's very start (`at` 0): had it ended already, it has a second result and a second game on Prep once it is
       opened here. Seldom, and nothing is lost by it.
    2. `duel_there_and_back.rs` says "every result there reads" and counts those that do, without asking that it is all of them.
82. `usability/practice` `9567c03d9` (80's small one: *New duel* says nothing of what the app can play until the effects are read): yes; `duel_setup` 13 pass. Left as it was: *The app* pressed in those first moments still puts the plain
    monsters in the place of the deck last chosen, since nothing is known of that one yet.
83. `rust-work/r712` `6c2f4b6f5` (eight rooms, fifteen friends) and `33a25d8f2`: yes. `rooms.py --hours 1 --faster 10 --seed 7` run here over the app built at the latter: 45 duels, 45 written down, no fault; 28.4 MB after the first ten
    minutes and to the end, 24 threads and 17 files before anybody came and once all had gone. `evening.py` was not run after its start was moved, nor `bad-line.js`. Three small gaps in what it would notice, no stop:
    a host that tells *nobody* what was said passes (a word nobody heard is taken for one never said); none of the counts has a floor, so a look that never happens (no table held beside another, no seat asked for with both hands seen: it was one
    here) is as good as one that found nothing; and `rooms.py` asks for the friends' last line the moment they end, without waiting for the thread that reads it.
84. `hunt/duel` laid anew, `d56910f04` (B1684 `22351db2e`, its sentence "The chain is resolved first."; every result carried is asked to read): yes. By `git range-diff` eight of the ten are as they were, `reader.rs`'s two stand whole by
    themselves now, and nothing else moved. `de6a87f15` and what comes after `d56910f04` were not read.
85. **The seams of the duel and the Lounge on the second tree** (`8f8cc7066` against `8a6c809e2`: `pages/duel`, `lounge`, `neue-guest`, `core/duel`, read as one difference). Found, beside one told by message:
    1. *One thing said in two ways.* `usability` gave the host new words for the tab it closes ("You joined from another window, so this one was closed"); `r712`'s page, which closes itself for the same reason, kept the old. One constant
       for both: `tests/one_word_for_another_tab.patch`, on `8f8cc7066`; `lounge_guest` 72 and `lounge_host` 62 pass with it.
    2. *One test hand, several replays.* A duel that another takes the place of is kept as a replay (B172); *New hand* and *Previous hand* let one come back. A hand gone back to, played on by a move and left by *New hand* is kept again
       each time: two here, of two and of three steps. Nothing is lost by it, but whoever practises fills the library. While the hands are held, the older one of the same duel could go as the longer is kept.
    Looked at and sound: the cover with the first read of the files, with the keys, a reader, the palette and the test hands; the closed tab with the tries; the guest's reader with its table; one message's moves held one after the other, at
    both tables; the time of a window with the page out of sight.
86. `hunt/duel` `1605af3f0` (B1703, a battle whole on the last move of a cue): yes. The battle that follows its attack is counted after and never refused for the count; `match_mends` 24 pass. Games of the ladder and of series may go another way
    than Kotlin's where it happens, which the lanes will say. `de6a87f15` (an evening's tables solved, for two commits): a test that stands aside by itself, read and not run.
87. `rust-work/r713` `bc0601b18` (B1697, a question over a siding plan goes with the plan): yes. Every plan that the page saves by hand passes one place now. `siding_questions`, `siding`, `screen_reader`, `tabbing` pass. Left: *Undo* on
    "Removed …" brings the opponent and its plans back and not Ai's question, which would have to be asked again.
88. `rust-work/r712` `633bb4fb5`, `7c8aacd98` (83's three gaps), `729c4b254`, `f0c6a6d7c`: yes, by reading; the runs are the builder's word. A picture's 503 is no bound of the door's, looked up here: every bound of it is a 429, and a 503 on `/art/`
    comes of a picture that is not there yet alone.
89. `rust-work/r76b` `c0003f6b8` (a glide takes no more steps than the screen shows): yes. `neue-host` and `neue-app`: 424 pass. What else `wakes` is used for: a note's first time, a clock, a die, a page that has not been told the time; each a frame
    late at most. What a thread wakes the window for is not held back. One thing is *work* and no motion: the duel's table reads the written effects four milliseconds a step. 2,000 of them, read here in 31 steps and 137 ms, take half a second now.
    To think of, neither tried on a screen: each step is counted from when the last one was taken and not from when it was due, so its time is a frame and the lateness of the waking, and now and then the screen shows one picture twice; and the
    rate is asked for once, as the window opens, so one moved to a faster screen goes on at the slower one's.
90. `hunt/duel` `9499f6ab9` (B1698, 73's list of keys over a replay) and `ea8ecbe3a` (a test that stands aside): yes. Each key named is pressed by its test and read from the table of keys. `duel_keys` 7, `duel_page` 62 pass.
91. `hunt/duel` `e9f21d9f9` (an ask of before a move was taken back is not put again): yes. Older apps do not know the number and are asked as ever. Nothing of the Lounge moves by it, whose host neither says nor reads the number: the same moment there (the line
    goes as the other allows it, and the friend asks again before the new table has come) still asks for the move before. It is a short one, and `RoomTable` could count as the table of two does.
92. 89 once more, by the lead's four: Android never asks for the pace (`paces` is `neue-app`'s alone); at 144 a step is a 144th; a window out of sight asks for nothing; with no rate, a sixtieth. What glides stands where its time says at each
    step, so every picture is one that was drawn before, and a card under the pointer moves by the hand's own events, which wait for nothing. Yes stands.
93. `improve/a` `4d47ce924` (*Test hand* beside the deck): yes. `4f7b54133` (B1708): **not yet**. `duel_own_match`, `duel_match`, `duel_link`, `duel_records` and `first_hand` pass, and every road is there but one in the tests: *New duel, The app*. `Setup::deal` writes
    who plays into the settings *before* the question. Cancel, and the app is set to play the other seat of the match that was kept; a match against the app whose next duel is *Both sides* loses its player in the same way; and Undo brings back the
    match but not who played it. `tests/a_match_kept_is_played_by_whoever.patch`, on `4f7b54133`, falls on each of the four. To mend: write them with the word given, and let `PutBy` keep and give back who played.
94. `usability/practice` `40eb4538b` (B1704: what is so in a duel against the app stays with that duel) and `ebcf708dc`: yes. Read at every place that asked the two settings: each goes by `hands` and `ai_knows` now, but for `DuelSeats::plays_both` (`scene.rs:70`), which
    still asks the setting. It matters only where the person has told the app to play no more in such a duel: the other seat's open piles answer with their verbs while its hand is shut; no hand is shown by it. Run at `566766125`: `duel_setup`,
    `duel_hot_seat`, `duel_search`, `duel_page`, `duel_eyes`, `tools`. **`the_app_is_somebody_to_play` fell once, and twice in eight runs after**: since `9567c03d9` the dialog says nothing until the effects are read, and the test does not
    wait for that. `tests/the_effects_read_first.patch`: thirty whole runs, none fell.
95. **Shootout, the Mapper with its puzzles and stress, the goldfish, the effects, the search and the ladder, `b670a5dab..781d720f3` read as one.** One fault shown by running, the rest by reading; no numbers taken. The lead's rows stand beside them.
    - **A, B1753.** `duel/record/hand_count.rs`: a seat that types a lawful Tribute Summon ("tribute m1", "tribute m2", "s h1 m3") is counted with too few Tributes: the typed word was written as `how: send`, and the count takes `how: tribute`. hunt/duel mends the
      word and leaves the count strict, which is better than my line in `tests/a_tribute_typed_is_a_tribute.patch`: **do not lay that patch**; its test is the use of it. I had told two sessions that the typed evenings of `neue-lanes` pass with it. They had not run.
    - **B, B1754.** `ai/ladder.rs`, `draw`: with `PAIRING` at 3 no game of a 1.90.3 ladder counts, and the page says "Nothing played yet". The games are kept. "It won under earlier rules" is said only from the first new game on, and `ladder_words::of` gives another reason for the games it leaves out.
    - **C and D, B1755.** Verdicts are asked again, and a version's parent may fall. `in_use` takes the newest that passed, so v5, which beat v2 alone, stays once v2 has lost to v0. What I would have: in use is the newest whose own pass holds **and whose parent's does, down to a
      built-in one**; so v0 there. v5's own question stays as it was answered. Its weights are asked anew as a new version made from the one in use, once, as `canonical_ties` is made when the ladder is run: a verdict is never written over by another question's. The passes of `playbook-series.json` have no
      pairing at all, and go on being offered: absent is 2, as `GateRecord` has it, and a pass of another pairing offers nothing until it is run again.
    - **E, B1756.** A review's months judged by the search of before and of after the mends stand in one chart, both "search-v0". **F, B1757.** Stress numbers and puzzles' answers of cards where the other player chooses between effects (B57) were worked out with the wrong one choosing, and nothing marks them: their print is of
      the effects. **G, B1758.** An app that ends between the last game and its verdict never writes it: `Runs::plays` judges after a game alone. **H, B1759.** A hand judged by the person and by Ai is two "hands", in the new sentence too.
    - **Clean**: the Mapper, its library and training (the switch now pauses a round, and no more); the goldfish; simulated series (one that was stopped is never called, and one of before says so); the nights (a deal cut is not kept, a run ended before its verdict is judged the next time); `neue-prior`; `neue-runs`, which reads
      effects and writes none.
96. **Yes**: `release-prep` nothing new; r712 `9b0dabf88` (the rest of B1669), `5e422e8bf`, `08ca55be6`; hunt/duel `73c130572`, `75ed67f2e` (B1705); `improve/a`'s B1708 whole, up to `a16bc5483`, all four or none. `tests/a_match_kept_is_played_by_whoever.patch` is on that branch now, and
    `tests/a_single_duel_comes_back_with_who_played_it.patch` is one more, which passes. For r712: `who` in `page.js` gives up where its first ask breaks after the five are out, though they may answer; small.
97. hunt/duel `ba1528a10` (B1709): **one line short**. `TurnSearch::finish`, past a soft search's share, values a battle's end "as any open table is", and asks no more whether it is open. Where a battle set off a trigger that still waits, `Main Phase 2` is refused at any larger effort, and the way is none; past the share it is now worth its table as it stands, the
    trigger unseen. Counted over some of the ladder's own games: 86 thousand of 611 thousand such ends, and over nine thousand plans chosen on one. To mend: `if !fx_rules::open(f)` goes on as before.
98. **Prep, Format and Siding, `b670a5dab..781d720f3` read as one.** Shown by running: **(A)** a deck that stands in a web of its own and is taken to an event on another field has its odds by the event's field and its siding by its own web, since `Webs::field_of` asks `web_of` first. Prep says "No plan against" a deck nobody expects there, and
    *Siding plan* for a round against one deck opens the plan against another: one asked for who is not in the web is answered with the first. `tests/an_event_s_own_field_is_sided_against.patch` falls on it at `781d720f3`. **(B)** a deck that Prep knows by its name alone is a real deck with no cards, and simulated matches and the nights play
    it: it loses every game at its first draws (six of six), and counts at its share. By reading: **(C)** with no games logged the page says "too early to say" and `prep_state` gives Ai the percentage all the same; **(D)** *Choose for the field* asks `web_of` alone, so for a deck in no web it finds none where the page shows the event's.
    Nothing found that a 1.90.3 on another device drops or takes for something else. Clean: the odds and the ledger (one reading for every page), the drills, Siding's own steps, `still_asks`, `weak_spot`, `written_day`.
99. hunt/duel `4ff6c89f2` (B1753): yes, by reading.
    The rows: A is B1772, B B1773, C B1774, D B1775.
100. **Yes**: `improve/a` `a16bc5483` as above; r713 `d2b6e8509` (B1736) and `d791fbe19` (LATER 85), with `duel_page`, `by_keys`, `editing`, `lists` and `lounge_guest` at `204086946`, which is right as code and waits for kai. The third reading, the guide with everything that goes out of it, is begun.
101. **The third area: the guide's book, its reader and what goes out of it**, 781d720f37 beside b670a5dabc, around B1707. One made-up book
    with every kind of block (`fixtures/guide-forms/book.json`) through print, slides, the page at three widths, the own-design page and the
    reader: no words lost, no number of the print missing from the page. Four places do differ, and none of them loses anything kept; 1.90.3 has
    the same lines. **A**, run: the page that is up draws the deck and its odds, and is called behind only when the *book* was written since; a deck
    changed after it went up leaves Settings saying all is as it was (`tests/a_page_whose_deck_changed_since.patch`). **B**, run: a PDF or slide PDF
    made while another deck is on the builder leaves out the Extra and the Side Deck, which the page and the reader show
    (`tests/a_print_whichever_deck_is_open.patch`; `exports.rs` `lists(false)`). **C**, by reading: "From an older deck" is said in the reader alone,
    and not on what goes out nor before Publish. **D**, by reading: the own-design page has no "Updated" date. Not done: no file opened in a
    browser or on a phone; `book_writer` and `reader_guide_tool` not read line by line.
    The rows: A is B1780, B B1781, C B1782, D B1783.
102. **Yes**: r76b `b2bc781c5`, `ed4d3ad58` (B1725), `db2bfd4da`, run at `24b7ca089`; usability/practice at `8a867aac2` `e1643bd0c` (B1726), `f439afef4`, `8a867aac2`, `b43dea40a`,
    `c46383e7a` with `9b80bacc3`, `0349837a8`, `4e673482e` with `5c820a6e0`, `7f2046957`. **Not yet**: `90d0059cc`, which works a battle out again when the monster that fell in it is brought back
    face-up after a chain; to ask `on_field(before, uid)` as well mends it, tried (`tests/a_monster_brought_back.patch`).
103. **The fourth area: what a deck is called, holds and may hold**, 781d720f37. **A**, run: `validate_deck` on a deck that is not on the builder goes by today's pool list alone, and get_deck and analyze_deck by the rules
    in force. **B**, run: two artworks of a card are two lines of the text list and of the sheet handed in (`tests/a_deck_is_one_deck_wherever_it_is_asked.patch` for both). By reading: **C** the small pictures' corner marks are the
    TCG's whatever is played, on purpose; **D** the Lounge's editor counts copies by passcode; **E** *Bring a deck* always adds one more of the same name; **F** World's sweep and `ygo.legal`, the lines of `search_cards`, and three
    spellings of a deck with no name.
    The rows: A is B1788, B B1789, C B1790, D B1791, E B1792, F B1793.
104. **Yes**: hunt/duel up to `c47574bb0` (B1709, with `bb04335ff` only; B1754 to B1758; the wrong ports), ai_ladder, duel_review, standing_pass and search_share there; r76b `0fb08fdb2` (B1779). **Not yet**: r76b `f1ddefbac`
    (LATER 94, for kai first): a combo saved while the form stands open is in the run and not on the form (`tests/a_study_s_own_groups_and_combos.patch`, whose first test passes and second falls).
105. **The fifth area: one chance, one number**, a deck of 41 with a card in two artworks, one of them in the group. **A**, run: `hand_odds` with a condition, of a deck that is not on the builder, reads the saved groups by passcode:
    33.0 % where the group by its name, analyze_deck and World say 49.7 (`tests/one_question_of_one_deck.patch`). **B**, run: Siding's line of what a plan does to the deck's questions vanishes as the last copy of a card named goes out
    (`tests/a_plan_that_takes_the_last_copy_out.patch`). **C**, run: `hand_odds` by a condition refuses a card whose last copy `without` cut, and by `cards` says 0 %. By reading: **D** Prep's line on bricks has both causes; **E** the
    Mapper's Starters asks for a card's group by its own passcode alone. Alike everywhere asked: five cards first and six second, and the rounding. Not run: the guide, Present, Shootout.
    The rows: A and C are B1795, B and D B1796, E B1797, all r76b's.
106. r712 at `36303608a`: **yes** to `3ec690c83`, `05ee011b9` (B1722), `8cb840bf2` (B1723). **Not yet** `68916d63a` with `c13e8b1fd` and `8e4cb12ff` (B1721): the door opened to the network by the press is bound to one address, and a computer
    that changes its network meanwhile is shown a new one where nobody answers; and the old listener cannot be woken to end. `24ab38893` and usability's `90d0059cc` mend two things twice; one of the two is to be taken back.
107. The fifth area's rest, run: the guide (its PDF) and Present's odds give the one right number in all three cases, two artworks, the last copy out, a group that holds one printing. **F** Shootout's *Opening patterns* counts going second in the opening
    five, 49.8 % where every other place says 56.7 in six, and from 4,000 dealt hands; neither is said beside the number. Not run: Ai's `facts`, the page in a browser.
108. **The sixth area: one fact about a match**, 781d720f37. The same 2–1, sided for games 2 and 3, by hand (`log_game`), at this screen's table with both seats one person's or Ai at the other, and as the Lounge keeps one; every place asked
    after each (`tests/one_match_each_way.patch`, three tests that fall). Who went first and the score are the same everywhere. **A**, run: a match in the Lounge is three Game 1s, so "Games 2–3" is empty and Prep's Game 1 rate is 67 % of 3
    where by hand it is 100 % of 1 (`matchup_ledger.rs` `from_record`). **B**, run: the Lounge and this screen's table stamp games 2 and 3 with the sided deck's print, and a game by hand or of two devices with the brought one's: Versions then
    calls them "from before versions were kept", and the list of what is weak leaves them out (13 of 15 lost by hand is a line there, the same in the Lounge is none). `a_match_is_played_at_one_table` asks for it so, and whose word that
    was is to be settled first. **C**, run: Present's matchups slide, World's `matchups` and `prep_state`'s Practice count Prep's own document, so games with both seats one's own or against Ai are in (3 games, 57.5 %, where Prep says 0
    and 50 %) and the Lounge's are not (none, where Prep says 3). By reading, Siding's *Choose for the field* leaves the Lounge out too; run, so does the backtest (a round called from 0 games, 15 in the Lounge before it). **D**, run: a duel
    against Ai stands on Prep and among the records, and the list of what is weak counts both (6 of 6 lost, of 3). By reading: Companion writes no game down at all, only its clock is on Prep's day; a game of two devices is against the
    person's name until *Use it on Prep*; a round at an event, a whole match, is one game lost in the same list. A and C are in 1.90.3 by its lines; nothing kept is lost by any. Not run: the Lounge through its door, two devices, a phone.
109. The sixth area's rows: A is B1801, B B1802, C B1803, D B1804, all r64b's, its form read and right with four things added (the ledger folded on the event's field for the backtest; a match by name alone is no "earlier list"; a deck on both
    seats; an event's round no game in the list of what is weak).
    **Yes**: r78a `dfd606fb4` (B1772, B1774, B1775): prep, siding, rounds, shootout, prep_asked, event_day and killed pass; `siding_asked` falls until its kept answers are written, seven scripts at a desk and one on a phone, each where a deck
    outside the web was asked for. Two small things it leaves (`tests/a_deck_that_is_here_at_the_event.patch`, both fall): a round against a deck of the library that is not in the field, or against one's own deck, says "No deck here is
    called …"; and an event given another field meanwhile is still sided in the old one until *Siding plan* is pressed again. **Yes**: r72a-decks' `a-guide-prints-its-whole-deck.patch` at `925ce48d6` (B1781, B1783), laid on `dfd606fb4`: guide_edits,
    guide_forms and reader pass.
110. **Yes**: r712 `68916d63a` with `c13e8b1fd`, `1dee7d464` and the picture `7a111e3e2` (B1721), and `86179045d` (B1723's words). Run at `7a111e3e2`: lounge_door, lounge_desk, lounge_guest, duel_net and settings pass; and with an address of this
    machine's own that was truly taken away under the open door: back again, it answers again; another is taken in a quarter of a millisecond, the port is free there at once, and as the door is shut. Small, by reading: where the computer's address
    becomes another and the door can answer there, `follows_the_network` says nothing changed, so the window may show the old one until something else draws it; *Copy* gives the right one.
111. **Yes** by reading: hunt/duel `0e34feae0` (a Tribute is to the GY or banished; the preview speaks of typed and spoken lines alone).
112. **The seventh area: one rule of the game, everywhere it is stated**, 781d720f37: the deck validator, Siding's `check` and the Lounge's, `policy.rs`, the primer and the `game-rules` skill, `deck_skills`, Test scores' rule questions, the
    duel's table, the simulated series, docs/help. Alike everywhere: 40 to 60, 15, 15, three copies, 8000, five cards and six, no draw and no battle on the first turn, card for card and never before game 1, three minutes, fifty minutes and a
    loss for both, a decklist from Tier 2, the cut. **A**: that a player discards down to six at the end of a turn is said nowhere but in Test scores, which asks Ai for it (`rule-07`): not in the primer, the skill, a match's brief nor
    docs/help; run, a turn ended with eight cards is ended without a word; and neither the engine nor the app's search knows it (in 403 turns of the bench's decks no seat came over six, so it has not told yet). **B**, run
    (`tests/a_drawn_game_of_a_match.patch`): a drawn game makes the next "game 4 of 3", at one table, between two devices and in the Lounge, while the skill says that it does not count; and *Log a game* and `log_game` end at game 3. **C**,
    by reading: after a draw the Lounge tells the player who chooses "You lost the last game"; and the simulated series has the same player go first again where the tables let the one who went second choose. Nothing of ours says what
    the policy has there. **D**, by reading: a simulated match ends after three games and is won 1–0 with two draws, where `policy.rs` has both lose. Not read: Konami's own policy, to which each of these should be held.
113. **Yes** to come by message, each by its hash: r712 `92415d91a`, r76b `5c94a4568`, `6d2dfd9df`, `4c2f80e77`.
114. **A game dealt at one shared screen begins covered, with whoever goes first at the bottom** (B1821). Steps and test are with hunt/duel.
115. **The lobby in the desk's Lounge window does not scroll** (in 1.90.3 as well): `lists_at` (`shell/pointer.rs`) reaches, with a dialog open, only the lists called `scroll:dialog:…`, and the lobby's is `scroll:lobby:desk`
    (`lounge/desk.rs`). Between two games the siding board stands in it, taller than its 480 dp, so the host can come neither to their Side Deck nor to *Ready*. With the list called `scroll:dialog:lobby` a whole best of three is played to its
    end through the window (`tests/a_lounge_match_to_its_end.patch`), and then falls at its last lines: the three games are written as game 1 each (B1801), and with each other print of the deck (B1802).
116. **A list shown alone does not scroll on a phone** (the joined tree's alone): Prep's *Show the list alone*, for 115's reason (`scroll:prep:list`). Run: 1512 pixels of it below, and it stays at the top; called `scroll:dialog:prep-list` it scrolls
    (`tests/a_list_alone_scrolls.patch`). Every file with a dialog looked at: the lobby and this are the two.
117. **Two plans against one deck** (`tests/the_plan_of_the_next_game.patch`): every page sides by the one made last (B23), and the next game of a match at one table lays out the one made first: `net_siding::plans` reads the siding as it is stored
    and not through `DeckSiding::against`. In the same patch: the first of two to side at a shared screen may be done with a deck that cannot be played, and the second is told and cannot come to it.
118. **The joined difference**, d65cebbe03, read on: the matches, the series and the nights, the search, the coach, the typed line, the Lounge's host and lobby, Prep's pages, Shootout's, Siding's, the guest's page, and of the others the Mapper, Format,
    the World, Decks and two of Settings. Found in it: 114 to 117. To remember: `PAIRING` is 3 for every mend of how a game is played that goes out together; if a version with 3 is out before one of them, that one is 4.
119. **Yes** to r712 `92415d91a` (B1791) and `1cccf4346` (B1792); r76b `5c94a4568`, `6d2dfd9df`, `4c2f80e77`, `e3c9ac4bb`; hunt/duel `3e236d67c` (B1808), `ece039942` (B1809), `10e11a6ea` with `d485315f3` (B1810), `9dfa27840` (B1824), `ca3cad91d`
    (B1821), `ec70eb933` (B1811), `b10ead538` (B1819); r64b `0cb5b7a70` (B1801 to B1804, B1818); r713 `fbf75b065`, `22b8872f9` (read). With r64b's and the lobby's list renamed (B1829) the whole match of 115 is games 1, 2 and 3 of the deck that
    was brought. Not run by me: the kept answers of their lanes, `groups_law`, `games_law`.
120. **Yes** to r710a-sync `e62bcf544` (B1878, the fields of Settings over a phone's keyboard), run: Esc keeps its order, a tablet sees every field at three sizes, a topic changed while typing leaves no field held, and each of 66 controls tapped while a field is
    typed in was still under the finger that went down on it. [The tests](tests/typing_in_settings.patch); `rc_taps_land` counts one miss that is none, the box round *On* and *Off* of Ai's horn.
121. **Yes**, run: hunt/duel `65eef3230` (B1821) and `b4108eb57` (B1864), 263 tests in eleven files; r78a `84e0ce035`, `79fc44ba2` (B1759), `a60efa3c4`, where one kept answer of `tools` is to be written (`shootout_results` in "a matchup taught").
    Left of B1864, small: an older plan by name alone and a later one linked to a deck of that name are both offered at a table of two devices, under the same words.
122. **Yes**, read only: r76b `f09eaec4b` with `7c47e9eaa` (B1799); r712's four of B1829; r64b `1dad9b525`; hunt/ai `0fc37d58b` (B1793); improve-a `67f6deb9d` (B1813); release-prep/security `b828b14f8` (B1780), `fe98df209` (B1782), `7c389b9cd`.
123. **Not yet**: r76b `9731ca2cc` (B1879 to B1882). It mends the counts that r64b's `0cb5b7a70` mends, by another road, and the two clash in four files. r64b's stands, since it reads the ledger for any deck; of r76b's are wanted the rest of the room and the
    clock, the sources without an event's rounds, *All*, and `one_number.rs`, run on both together. A count that still takes an event's rounds as games: Ai's patterns (`tools/brains.rs`) and the desk's `desk_measures`.
124. **Three small things** of a friend's evening on a phone, with r712: nothing at the table tells of what is said in the room; "Ctrl Z" is said to a phone; a card's open menu hides who won.
125. **Yes**: r72a-decks' three patches at `e2712c696` (B1789, B1793's name, LATER 95), run on `c7d14e980`, 343 tests; r712 `68e24e1d5` (B1814), `e0bc452b9`, `bfc1f90aa`, `720ea0975` (B1721), `4a0925344`, `ac51eda4a` (B1723, B1747), read; r713 `1ac252199`
    (B1816), read: a flick within 300 ms of a tap, on the same spot, scrolls nothing where the tap put something else there.
126. **A whole best of three** on `4b6a88cdc` with r712's `68e24e1d5`: the host at 1280 by 720, a friend on a phone 360 wide, the friend's line cut in game 2. It holds to its end ([as it was played](tests/two_evenings_in_the_lounge.rs.txt)). Five small things, with r712:
    the bar at the last game's end does not say that the match is won; *Next* and *End turn* still act over a finished game, and ask the other player; the phone's second siding page opens where the first was scrolled to, at *Ready*; the words of a slip
    that can be taken back come back for every earlier game; the host's lobby between two games begins with the address, and the board stands at its foot.
127. **A match at one shared screen is split between its two decks on Prep.** A game without Ai is logged as the deck's of whoever sits at the bottom as it ends (`records.rs`, `log_to_prep`: `map_or(self.bottom, …)`), and at a shared screen the seats turn. Of a match of
    2 to 1 where each who gave up had the screen, Prep has three losses: two of the one deck, one of the other, and no win. [The test](tests/a_match_at_one_screen_is_one_decks.patch), on `b4108eb57`. *New duel* calls the first seat's deck "Your deck": I would log
    every game without Ai as that seat's. One duel by itself goes the same way in 1.90.3.
128. **Two at one screen, as two friends find it.** *New duel* says of *Both sides* "You play both seats on this screen" and offers two people who share one nothing; the way is *Table* › "Only this seat's eyes", which a stranger would not take for it, and a
    table already dealt shows both hands until then. At the dice each throw is the seat's at the bottom, so a tie turns and covers the screen four times before a card is played, with nothing to hide. After that it holds: covers, siding in turn, the choice of who begins,
    "Player 1 won the match 2–1".
129. **A whole match of two devices** on `1a1a73332`, a laptop that hosts and a phone 360 wide ([as it was played](tests/a_match_of_two_devices.rs.txt); [the one at one screen](tests/a_match_at_one_screen.rs.txt)). It holds to its end. With hunt/duel: both devices begin with the name "Player 1", so
    both tables say "Player 1 wins the duel: Player 1's life points are 0."; the phone's *Join their table* has the field for the code out of sight, under the response windows; *Next* and *End turn* stand over a finished game.
130. **Yes**, run: hunt/duel `8eaca7e60` (B1810), `428ca758b` (B1884), `c3c3bbb49` (B1885), `c15df0778` (B1864's rest), at `1a1a73332`, 139 tests. 127 is B1895, the two names of 129 are B1896, and the form for two at one screen (LATER 107) is [here](two-at-one-screen.md); the lead has answered its three
    questions as it advises, and kai sees it before it joins.
131. **The phone as host** of a table of two devices, a desk joining: it holds to the match's end, and goes on waiting with its window closed, the code over the table. *Open the table* stands out of sight under the response windows, as the field for the code does.
132. **A round at an event** on a phone ([as it was walked](tests/a_round_at_an_event.rs.txt)): the clock goes on through the app's end, below nought, and stands beside the round on Prep's day. With r78a, for its form on the day: a round that is logged leaves its clock and its match
    for the next, which three presses begin; on the event's own day Prep opens on *Plan*; "Over time" says nothing of what is to be done. Not played yet: a whole duel by hand on a phone, card by card, and a match with a watcher in the room.
133. **Card by card on a phone**, with a watcher on another phone who came in after the deal ([as it was played](tests/card_by_card_on_a_phone.rs.txt)), at `27e7deb92`: a card is summoned or Set in two taps, the phases and the turn in one, and the watcher sees each move and its log.
    One thing, with hunt/duel: an attack armed and never made stands through the other player's turn at every networked table, in words alone.
134. hunt/ai `2feb7ef7f` (B1877): **yes**, read. `c6abb6271` (B1834): **yes** to the money, **not yet** to the words: "(a plan)" is said of Claude Code and Codex also where a key paid for all, and nothing says that "no key named" is a guess.
135. **kai's week, days 1 to 4 and "If something is wrong", walked by hand** on 1.90.3 (`b670a5dab`, switched), at 1920 by 1080 and partly at 1366 by 768 ([how](tests/walk-by-hand/README.md)). No stop. What the page said otherwise than the screen is mended on the lead's line: a deck in a web is
    not in *Decks* and its own menu has neither *Versions…* nor *Player's guide* (LATER 113), a swarm may be done before its minutes are, and after a restore every deck is changed "just now" in the order turned round (LATER 112). Not walked: anything of Windows, the old app itself, a real Ai,
    days 5 to 7.
136. **Yes**: hunt/duel `61a65e502` (B1895) and `e1537610c` (B1817), read and run; r76b `8fe5b7cd2`, `a534d76e0`, `68fe4d3ae` on r64b's road, read; hunt/ai `9a8425179` (the words of B1834), read.
137. **Yes**, read and run: improve-a `1dbd0d61c` and `33f61fbea` (B1887, B1901), who mends besides that the last Swiss round ended the day of one who makes the cut; r76b's three of 136, run too (one_number 3, prep 93, event_day 2).
138. r78a `fd4da81c2` (*Next match*): **not yet**. Three matches of one evening ([as they were played](tests/three_matches_of_one_evening.rs.txt)): a round written down late puts a match in play away where its clock is stopped or was never begun, and once the app was closed it is gone for good.
    It should go by itself only where its time is up or a player is at nothing, and else be offered.
139. **Yes**, read and run: hunt/duel `e0fac2a8d` (B1896), `ccddcb49a` (an armed attack ends with its phase), `c57dd6780` with `90225fa2b` (the table's press and the code before the response windows), net_match 17 and duel_net 63; hunt/ai `9a8425179`, now run as well (ai_settings and tools_learn, 50).
    Read only: usability's `95fc723bf`, `d05daa67a` (B1773), `f37627135` (B1739).
