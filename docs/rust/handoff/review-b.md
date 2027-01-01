# review/b: reviewer B

**Part**: R6.7, R6.8, R7.6, R7.8, R7.12 and R7.14 ([the brief](../../harness/briefs/review-b.md)).

- **Machine**: JDK 21 and Rust 1.97. Android's SDK is left unused here. `:core`'s tests
  run without it (`-Pmastertool.android=false`, `ANDROID_HOME` unset); the lead starts CI for `:neue`'s tests. Maven answers
  429 at times: wait a minute or more and run Kotlin again.
- **Desktop 1.3.2 and Android 1.5.8**: built from `0bb9bc0bd` with my word. All of `:core` passed on it (5,217).
- **`hunt/ai`'s Rust half**: passed at `f20cfe420` merged with this branch (333 lanes with 0 differing, wrong ports 423 of 423 in
  eleven lanes, tests, clippy, fmt). Its later Kotlin is critic A's.
- **Passed on 24 December** (each read whole; what fails on them is the base's own)
  - R6.7g and the World's conversation, `6a219987b` with `059f3ffc2`: the whole gate, 399 lanes with 0 differing.
  - A package of Ai's code let in only where it answers its own example, `33ae51aa9`: Kotlin and Rust, wrong ports 73 of 73.
  - R7.15, `ea4dcafcd`. `rust-work/r62-book`, Ai's code tools and the sync over the switch, `8888591d1`: the round trip itself
    (`tools/rewrite/stores.sh`) is its builder's run.
  - R7.8f, `b1d17dacf`. Its record is in its builder's note, `usability-practice.md` beside this one, and wants copying to [R7.md](../R7.md).
  - `rust-work/r67c`: `4043369a7` (Present with Ai, a card's effect asked for), `af3a90761` (what a window says that reaches no
    model), `27cf87342` (words picked out by dragging, with `Ctrl C` mended) and `f67060d7a` (its odds and ends, B840 among them).
  - `usability/practice`: `fd637a0df` (the Lounge's passcode in the first setup) and `ca8221a8e` (B756 in Rust).
  - The lead's joins from `f17ad46c3` to `b44d8b3ed`, read by `git show --remerge-diff` and counted line by line: nothing of either
    side is lost.
  - `rust-work/r62-book`, Ai in the Lounge's rooms, `768d173f9`; the Kotlin merged into it is critic A's.
- **`hunt/platform`** is reviewer C's from the hash after `032659dae`.
- **Read, no fault, tests run by others**: R6.8b's operating half at `b3ef1781f`, never run on Windows or a Mac; R7.12 at
  `df686e3e8`, reviewer C's since `7d370c9e5`.
- **To do at the switch** (R8): `sync::take_over` must be called at the first start before anything syncs, or a deck deleted since
  the last sync comes back.
- **On `7e5f5dc36` alone these fail** (24 December, 18:50 UTC): `present_asked` (its kept file is to be written again), `study`
  ("videos that cannot be watched": a picture Kotlin keeps is missing), `settings_remote` (line 501), `ai_panel_pins`,
  `tools_pins`, and `neue-ai`'s `kotlin_pins` (line 309).
- **B720** is mended in both apps and joined (`27012f071`).
- **Passed on 25 December**: `usability/practice` `c6ae72008` (several decks dropped are one question, B871); `rust-work/r67b-apps`
  `32df0f76e` and `292ccb0a5` (a Keystore that is away, on Android 8 to 11), by reading Android's own source and not on a device;
  the lead's joins from `b44d8b3ed` to `bb350779e`, with faults planted where two met. One of those is told by no test: what is half
  written to Ai, kept as the app closes on a desk (`Host::closing`).
- **Passed after that**: `rust-work/r713` `b841abe6d`, read whole and its script run, the tree it leaves not built by me; `hunt/pages`
  `a79278098` (B364 to B367; its later `5eb1da4d4` not read); `rust-work/r710a-sync` `f369eedd5` (B900, B143, B145, B146, B551) in both
  apps, Kotlin's `:neue` half by reading only.
- **Sync's join passed whole**: `rust-work/r710a-sync` `9e48e2717`, both apps (B900, B902, B183, B834, B809, Shootout's hands, B400),
  Kotlin's tests not run by me and B400's twins left to reviewer C. Beside it `f964476e2` of `release-prep/installs` (Kotlin: what came is
  on the disk before it is agreed), by reading, and its join over that hash, `98c45d895`, with `b46795dc6` and `38878317f` (B144), by reading.
- **Passed too**: `rust-work/r67b-apps` `f0ad6c670` and `0ed46d691` (B178, B194, B196, B197); of `hunt/ai` at `c6ac2d0bf` B467 to B469,
  B471 to B474; `rust-work/r78a` `a40a30f9a` and `ddd41f5a1` (B417's two holes, B20, B21, B44, B45, B46, B73, B603, B604, B651, B706);
  `release-prep/security` `00da3a6e5`, nine mends in both apps, and the comments of `122537572`. Kotlin's `:neue` in all of these by reading only.
- **Told, small, still open**: a file sync refuses should also be let go of by `SeenTimes` (`seen.forget`, both apps), or one rewritten with the
  same length and time is refused for good, and in Rust stops the whole sync; `stood` in `NeueSyncLocal` is copied whole for each item; an
  emoji joined of several, or a flag, still gives a part of itself as a group's mark (B45).
- **Sent back**: the soak `27fefe8e2` (since mended and joined; the mends are not read by me); B470 on `hunt/ai` (words queued while Claude Code
  is in the middle of a message are marked as taken when that message ends).
- **B924**: r64b's `4ee1ab22d` and `2474af849` go in, without the clause that goes by the deck's name, and with the test's thread and load of
  `76b2c1c25`.
- **Sync, still open and small** (B901): two values of one setting, where a third device settled only the first, can settle as the first
  (34 of 2,000 plays made to be hard; the old engine lost a setting in 762). `GuideHistory.of` puts a version's own old base before a
  newer one it was joined with. A device not yet updated goes on losing what it lost before.
- **On this branch, over `bb350779e`, for the lead to take**: `84c9983eb` (a closing window keeps what a phone out of sight keeps),
  `733b7daff` (B757), `73464284d` (B758), `847b7da53` (B759), and the row of B923.
- **The merged app as a stranger to it** (`bb350779e`): about 180,000 made-up presses, keys, drags, drops and waits over all the pages, on
  a desk, a tablet and a phone either way up, and 74,000 more on Settings, Decks and the World alone and with Ai's panel open, no model
  behind it. Nothing broke, and nothing at rest was drawn otherwise when laid out again. The same on Duel and on
  the builder alone was cut off by its time and had found nothing. It looks for what breaks and not for what is unlike Kotlin.
- **Passed on `hunt/pages`**: `a68e1fdb7`, `6d31d33fa`, `13fb39d7f`, `093e49054` (B111, B369, B75, B114, B115, B85, B35, B99, B112, B113, B61),
  all but B74: a duplicate's first version is still looked up by its print in `AiDeckTools.kt:334`, `tools/decks.rs:623` and `versions.rs:108`.
  What the branch holds between `a79278098` and these is not read.
- **Passed after those**: `release-prep/installs` `3f87701c7` and `4d6c5279b`; `rust-work/r713`'s code at `5a6e0c781` (B606, B620, B622,
  B623, B689, B705, B109, B152, B173, B187); `rust-work/r67c` at `f7391ae1c` (B842, B843, B844, B845, B165, B168, `walk.js`), without its
  other dialogs, which are critic A's.
- **B901** is out of the release: `r62-book` found plays that go right without it and wrong with it. It is not read further by me.
- **Passed on `hunt/pages`**: `1c4531a55` and `29426b19e` (B74 whole, B959).
- **Thirty rows of `docs/rust/BUGS.md` looked through** at `f1592b332`: of the first 200 rows, 76 say "Mended in both"; thirty drawn with Python's
  `random.seed(20261225)`. All thirty say what the code does. The ten that could lose work or let somebody in were taken out and a test
  failed for each in Rust, and in Kotlin's `:core` for the five that lie there; `:neue`'s five by reading. Kotlin has no test for B81, B531
  and the counts of B205; Rust has. The lead leaves those as they are.
- **The notes of neue-v1.3.7 and v1.5.13** passed at `rust-work/r713` `38781af6a`: every sentence held to the Kotlin by reading. Ten were
  changed. They tell of commits outside that branch too (`r62-book`, `r68a`, `r72a-decks`, `usability/practice`); where one does not join,
  its line goes. Still open: `neue/mapper/MapperTraining.kt:287` writes the deck's name into the log.
- **Passed on `rust-work/r72a-decks`**: `e098972ab` (B934, B935), that commit alone. Its scripts on a phone press by the screen reader's
  action, on a page as tall as all it holds: the bar, the tabs, the dock, Back, scrolling and what a finger reaches are not asked there.
- **Passed for the sync release**: `rust-work/r68a` `70919fef4` and `0cc5239dd` (B649; B1066 is what is left of it); `rust-work/r712`
  `ea0caff21` and `ed9406b62` (B328; its B213 and B214 give way to `r62-book`'s); `rust-work/r713` `40ea582fa` (B1040, Kotlin) and
  `014f140c3` (Rust, but the Rust app on Android still writes a deck's file name into the device's log, and neither law sees
  `entry.name` or `builder.name`).
- **Prep and Shootout read as one** at `233f49192`: yes. B1080 found, and mended in both apps over that base: `e19125d8e` (Kotlin),
  `aca8ec0a2` (Rust) and the commit after them, which writes `fixtures/pages/shootout.json` again: one step of script 2. Kotlin's 14
  Shootout tests and Rust's pass; Rust's new test fails without the mend, and Kotlin's was not tried without it. r72a reads it.
- **Kotlin's `:neue` can be tested here**: `tools/rewrite/neue-tests.sh`, with `ANDROID_HOME` unset; about seven minutes the first time.
- **The release's notes** passed at `rust-work/r713` `c573310d1`, if `usability/practice`'s `f70259776` and `574c10dce` join.
- **Passed on `rust-work/r68a`**: `0f7879487` and `af6cdea04` (B1066), `e803e26ec` (B1063, Kotlin).
- **The release's notes, last**: passed at `rust-work/r713` `ae6ce00f6`, with the lines of B573 (`53dbf2a66`) and B1087 (`736e1ee77`) added by the
  lead, by reading. They hold only with `a94306e4f` (B1064), `1aa7f9c8c` (B1000) and `736e1ee77` in the build. Android's half was not run.
- **B1080**: r72a says yes to all three commits. If `shootout.json` meets another's, Kotlin writes it again on the join.
- **Passed for the next base**: `usability/practice` `7e34e203e` (B947, B949) by reading, with B1031 and B1030; `hunt/pages` `8db92007e` (B950), its
  eleven test files run; `hunt/duel` `20a17bb3c` (B234 to B237), every lane, Kotlin's fixtures and both apps' touched tests run, and on
  `51cdb8c2b` 300 of the gate's thousand duels and all its tables by hand. Its wrong ports and the full thousand duels were not run by me.
- **Passed on `release-prep/security`**: the sample guide (`b7b7642ea`, `2358b0122`) by reading; B416 in Rust (`d1e1ff362`, `c0f91497c`,
  `e59e26f3c`), run.
- **Passed on `rust-work/r713`**, for after the release: which of Kotlin's tests stand aside at the switch (`7f7843ac5`, `2c4fd99a0`), and the two
  scripts of the switch up to `9ba11326d`. Both ran to their end in a throwaway tree; the tree they leave was not built, but for `wiring.rs`.
- **Passed on `rust-work/r67b-apps`**: `da1dca6e8` (B1089 to B1091). What Android keeps by a name was looked through and nothing more is forgotten.
  No APK was built, and `switch-android-keeps.sh` has never run.
- **Passed there too** (B1092): `b9baa6a2c` (Rust), `35525088d` with `f47196341` (Kotlin), run; `f1cfa0e10` by reading. No APK was built by me.
- **Passed on `hunt/platform`**: the Rust half of `b45bde842` (B574), run on Linux. A Mac's way of handing a file over is not covered by it.
- **Passed on `hunt/pages`**: `f887e6ff4` (B961 to B965, Rust, run) and `2ca0e6536` (Kotlin's guest page, by reading: CI's web job says).
  Told: the passcode's fetch wants a time limit, and a test that the second press of *Delete* is on the same deck (reviewer A's finds).
- **Passed**: `e358c9621` (the memory test with twelve crews), run with a leak planted and without. A bound of 6 is advised.
- **Passed on `hunt/ai`** at `d97e9cb24`: B478 and B479 (`c01e8520c`, `f2cdf8392`), run; critic A has B475 and B476. Told, to mend after: in Rust an
  answer in a conversation whose swarm is over is lost at closing, and closing does not wait for the crews' own log.
- **B1080's last two roads** (reviewer A's and critic A's finds): a deck opened before or during Ai's exam is the page's once the exam is over
  and the page is on its setup, in both apps. The first is joined (`8432f05d4`, `761286b3d`); critic A reads the second.
- **Passed on `hunt/ai`**: B478 and B479's mends, B480, and B481 with B482 as three pairs and `ee4dcc752`, run at `281b2c8c7`. B1159 is what is left.
- **B1150** and B1180 mended in both apps, *Is it better?* with them, the last of it `1c99e85ff`; critic A says yes, and they are joined.
- **Passed on `rust-work/r72a-decks`**: `dd22f0db5` (B966), `4ed84d106`, `820b9b56c`, `ee495f466` (B1187), `3ff97b4fa` (B1065), run, with every
  lane at `8a63f80ca`. B614's Rust half too; its Kotlin half left Search waiting after a replay, mended in `203e1d2fc`, on which reviewer A
  gives the word. By reading only, and older: in zen a deck just under the window's height, with very wide gaps, can pass the window.
- **`rust-work/r62-book`'s patches for the referee**: yes to the page and the wrong ports, played through on `15657aa4e` after `switched.sh`; the
  rules are reviewer C's. 245 of 245 planted mistakes of the twelve lanes are caught. The page's base wants looking at again on the day.
- **Passed on `hunt/platform`**: B576, `f2598bbf8` with `6fd94a43c` and `9ef8d729b`, and `0b1f45183`, run.
- **Passed on `rust-work/r67c`**: one maths for every system, `5a1c9b0c7`, swept against Kotlin on 58,000 random inputs with no difference;
  `acd332907` and `eba41b697` by reading. A series' chance in four decimals can read as on the other side of its bar, from a second attempt on.
- **Passed on `rust-work/r76b`**: B752 (`5f54589c8b`), run.
- **Passed on `rust-work/r712`**: `120b19c32`, `5fa95bfa1`, `066ca2bcf`, `d38b98afd`, run; the browser's page is CI's to compile.
- **Passed on `rust-work/r67b-apps`**: B790 in Kotlin, `451ce9a38` with `7c50eb522`.
- **Told, still open** (B950): three sentences send to Settings to download the voice model, in both apps, and the row there only chooses it.
- **On this machine**: `rust/target` filled the disk at 38 GB. Its old test programs in `debug/deps` can go; the libraries stay.
- **Two small mends of mine** are on the lead's base at `758caf0c2`: an em space after a name typed at the duel table, and where
  the crew's lane ends a stopped task. Random inputs 62250 to 62499 found both.
- **For the patch after, passed** (oldest first): `255b103b1`, `e858d328a`; `c94041bb6`, `d99f557dd`, `5bbd0f53e`, `173a977bd`;
  `c4a161be5` (B318); the Kotlin of `52f57b6f7` (B521: CI must compile it). `:neue` whole passed on `173a977bd` (739, its builder's
  run). **By reading only, not run**: `4a916a78d` with `4a1f42808` and `61e9a2288`; `4767850be`, `22237b55c`, `cca6c4c32`,
  `3d7115195`, `f605df4e4`, `05087b535`.
- **Small, still open from R6.7a**: `ai/video` reads three answers with `json::parse`, which takes a key without quotes, where
  Kotlin refuses it (`gemini_video.rs` `read` and `names`, `you_tube.rs` `title_of`).

**28 December, evening, for 1.3.8** (all read in both apps, run where it says so)

- **Uneven tests** of 26 December: every test program but the pages' last ones. `b2435d49e` is for 1.3.7's tree alone, which is without B481's
  mend: the line keeps the strict test (35 of 35 runs beside six busy loops).
- **Passed, run**: Overnight and a campaign's unit that use their whole budget (`172829c41`, `e8b40e712`, `3b889f65f`, `415cc3f69`); r68a's
  B1366 to B1369 (`07f269caf` to `7d1bf6e19`); B1380 (`9a08ab949`, `8b5af6c83`); the guard against going round and B1378 (`700a8b634`, `321c45c4a`,
  `4605240dd`, `1beb4a66a`, `9fc74dfc5`) with its two mends (`f63a5d6fd`, `b4919f5f4`): parts marked *Enough* are not the rest of a campaign, and a
  unit is refused by each connection once at most; the night change's Rust half (`5b6e01bf3`, `59123ac2d`, `6766c63a6`).
- **Small, open**: with every part marked *Enough* the planner is still asked once a cycle. In Rust a sync asks nothing of a save still on its
  way for a conversation that is not on screen (`came_elsewhere`); Kotlin asks (`saves.has`).
- **Planted mistakes, all caught**: banlist-plan 19, duel-notation 6, duel-layout 15, goldfish-combos 20, remote-mail 24, crew-engine 59, swarm-keep 69,
  swarm-campaign 53. swarm-rate let three past; r68a writes their cases. search-ladder 13, zen 20.
- **The pages' 79 test files that wait** for a thread, a door or a process, at `af2d1b85d`, 5 to 60 runs each beside six busy loops: one
  fell, `present_tools`, where a profile was made before the test could do anything meanwhile. The test's own fault: `cae67dcdef`
  tries again up to five times (60 of 60 runs since), and still falls where the person is left no turn or has an edit taken back.

**29 December, for 1.3.8: uneven tests of the other crates**

- **neue-ai**, all 37 test programs, 10 runs alone and 10 beside six busy loops, at `1df114053f`: `swarm.rs` and `remote_attacked.rs` fell. Mine:
  `7766892a01` (a part whose units all fail) and `60b21649ba` (a code seen over a shoulder), each seen failing with the real fault planted. The
  other two of `swarm.rs` are B1404's and r68a's.
- **neue-runs, -host, -operator, -net, -store, -takes, -sound, -script, -app and -lanes**, the same, at `55abca09b6` on Linux: 142 programs,
  2,838 runs, none fell (the lanes' `parity` 8 times beside the loops, for its length). Not run: the 23 tests marked `ignore`, and what only
  Windows, a Mac or Android builds.
- **Read for the lead**: the first four pictures of `art_library.rs`, yes. The save of `present_out.rs`: every tick ends in `follow_rules`, so a
  test's own `settled()` can hear what it means to wait for; the write is begun by `flush` and heard by `follow` alone (50 of 50 runs, where the form
  before fell 1 in 35). No other page test moves the clock for as long as a thread takes and then keeps a redraw. `present_takes.rs`'s
  count of frames, by reading: once a take records, its threads ask for no frame unless the disk has under 150 MB free. Nothing to mend.

**29 December, evening: tests of the pages that hang on the real time, on chance or on made ids**

- **How**: every test of `neue-pages` was run once with what it drew by chance written down, at `960a33878f` on Linux. The 237 that dealt, judged,
  rolled, looked at the real clock for an answer or used Present ran 300 times each, and the 1,139 that made ids 60 times.
- **Four faults of tests, mended**: a press lost as Present's check grows (`1bb130bc3b`), and the World's clock turning a minute between two
  drawings (`be6fbb38c2` in `notch.rs`, `b3328b2a76` in `laid_once.rs`, where the Effects app over the World's desktop fell 1 of 60). In
  `present_out.rs` a test also ended over a thread that was laying words out. A test that draws a World's page twice stops its clock.
- **One fault of the app, B1411**, mended (`980d04c19d`, `f3385cc5d8`): it left by the ordinary exit, which took Skia's store of letters down under
  a thread that was using it. It leaves by `ends::now` now. A test's program still leaves the old way: `exit -11` or `-6` with every test
  `ok` is that, and waiting for the thread's work ends it.
- **Known and older**: `lab`'s recording was stale at that commit; the line has it anew.
- **Not run**: other hours and days than that day's, the tests marked `ignore`, Windows, a Mac and Android.

**30 and 31 December: what was built early, read** (Linux alone; every fault went to its builder by message)

- **126, the question tray and what was read on the web going in without a Keep**, on `rust-work/r67c`: yes whole at `82dff89575`. Its first half took three
  rounds, the way in two more (nine faults, then one: a write proven whole was asked about all the same). Kept answers read at `13ccf2d49e`.
- **127 and 123, goals and an orchestrator beside the panel**, on `hunt/ai`: yes whole at `24e6bfe348`, after fourteen points and four; and all its commits
  up to `e85503423b`, B1441 with them, whose patch for the line has its yes there too.
- **B1439 on the line**: yes at `1cc5097e7c`; its commit before, `b011d5bc5f`, does not build its tests.
- **Where they meet at their join**: `backup.rs` (`with_answers`, `with_goals`), `KEPT_IN_RUN`, and `outside_of` with `outside_here` in `tools/policy.rs`:
  both are wanted. Each wrote its kept answers without the other's, so those are made anew and no side of a clash is taken.
- **126 to its end** on `rust-work/r67c`: yes at `8464c33c72`, the kept answers with it.
- **IMPROVEMENTS 5, 6, 13 and 16** on `rust-work/r64b-studying`: yes at `1dde4fe4be`, after one round on 5, 6 and 13. For later: a count that is disputed
  is not settled by `analyze_deck`, though it prints it.
- **LATER 68** on `rust-work/r67c`: yes at `3669c102b3`. The three answers of `swarm-keep` that differ are its own and are to be written.
- **B1458** on `rust-work/r72a-decks`: yes at `6df38011d1`, its test run with the mend and without. B1459 is reviewer A's.
- **B1460** on `rust-work/r72a-decks`: yes at `3c8cf14c47`, its test run with the mend and without; it rests whatever is opened over it on the way.
- **`rust-work/r67b-apps`**, all of it: yes at `fcd245b03e`. IMPROVEMENTS 107 (as `rust-work/r712` says it: a new install has no name, a stored one stays), B950,
  B1454, LATER 37 and LATER 74. Its lanes and pictures wait to be written. A host whose name has a mark in it was not let into
  their own Lounge; mended in `c3c0b0996f`, yes. What stands after it on the branch (Claude's hand on the settings) is not read by me.
- **LATER 69, chapters read out as a reader reads them, and one question for all that one swarm wrote**, on `rust-work/r67c`: yes at `e9277b66d5`, after
  three rounds. A yes counts for the words shown and for no others; what speaks against a thing stands in the list while it is shut.
- **`hunt/platform`**, run at `8466ba9642`: yes to B1475 (`2137ec4a98`, `f50505dac6`), B1476 (`59e99c2cf4`) and the tests of `neue-net` (`8b3b980eb8`).
  Each mend was taken out and its test fell. The merge of a sync there is reviewer A's.
- **The Android walks' second presses** (`improve/a`): yes to `ee50ba3edb`, `22b9b96edb` and `8bfc780518` with `d326e874c7`, never the third without the
  last. Tried on a made-up `adb` and a made-up installer; nothing on an emulator.
- **A swarm's writes counted apart from Ai's questions**, on `rust-work/r67c`: yes to `0bc77630ed` only with `21fad9e7e2`. Without it a line that finds no
  room in the tray is followed by the engine without end (136 runs in eight seconds; one with it).
- **Takes on Android 16** (the lead's page of that name): the emulator's driver it is, and kai's week need not wait. Its mend made anew (B1503,
  the page at `c95d50ad27`) has a yes; the first had a whole take unjudged for one failure. A take's clock begins after the count-in, some 3.3 s after `startedAt`; laid so, sound stops as the driver
  fails, and the tenths a second or more from any failure can be judged (two takes of 16 can, and hold). Not shown on 16 by any run: sound that comes back after the
  phone's own microphone switch.
- **`hunt/platform` again**: yes to B1502 (`c3a99d4fd4`), the two mends on B1476 (`8ac5e68b70`, `b092dac73d`) and the tests of `neue-runs` (`b31126b7a5`),
  run at the last of them: all of `neue-runs`, the library of `neue-store`, clippy.
- **B1516** (the takes' walk, an app put away): no to `d2b1eaa922`, whose upper end followed the app's own letting go, so that an app recording on
  for five seconds out of sight passed. Yes to `0ad82a169d`, which measures from the moment Android put the app away: on seven kept logs the real
  takes hold, and every planted fault and missing line falls. It counts once run 52981813419 is green on Android 13, 14 and 16.
- **The takes' walk is green** on Android 13, 14 and 16 (run 52981813419): B1503 and B1516 are closed.
- **Ai's harness, read as a stranger** (joined tree, `3903b9609f`): B1519 to B1522, shown to `neue-ai` by scratch tests. Read so far: the loop, a
  conversation's run, its summary, the helpers, the wires, the command-line apps, the tool server, the tiers and what judges a call. The second part
  is below.
- **`start/unnamed.txt`, lines 1011 to 1420**: every name read in Kotlin (625) and its words looked for in Rust; what a person could notice was looked
  up there. Missing: a named card's small picture in the lines of Ai World. Ten reasons were wrong or said nothing, and are mended in that file here.
- **`rust-work/r67b-apps`** to `90df500c94` on the joined tree: yes to LATER 73 and 75 (neue-script, neue-host's `system` tests, clippy).
- **Ai's harness, the second part**: evidence, the playbook's edits, skills and the panel's state read. Three more: a summary put
  off by a Stop is made later in whatever conversation answers next (B1533, mended first); `calculate` of a bare number proves that number (B1534); a
  share written in words or with a comma is not seen as one (B1535). Then the runs beside the panel and the nights: nothing wrong found there but
  that a night goes on when the person is back, or with Ai off, where its words say it is played while nobody uses the app.
- **`rust-work/r67c`** to `6382660745`: yes (the tray by the keys; a stray Enter decides nothing, tried). **`improve/a`** `6a2d56e287`: yes to the
  words Ai is told of siding and plays, each held to its function; its kept answers are still to come.
- **The evening of 31 December**, each read whole and run here on Linux; the hashes are what has my yes:
  - B1518, a course's video listened to: `d3761c2b24`, after two mends (a passing fault cost a chapter its words for good; what was heard before a break
    was thrown away). Open, and Kotlin's too: a recording that breaks off is taken for whole, for FFmpeg ends with 0.
  - B1533, for the week: `5dacfb77eb` and its patch on the line at `7482190b91`. A summary the person pressed for goes with their Stop too now, which
    Kotlin makes at once.
  - B1548 `0e992d27a2` (a night makes way for the person), B1537 `c5f699dca8` (sync sent on to a plain address), B1560 `7e248bea84` (all licences),
    usability's `8a83975eea` (the morning's count), and of r67c `85a6a14ea3` (a list begins with what is spoken against) and `add28074b6`.
  - `improve/a` to `3cf1b0e052`: B1534, B1535 and LATER 79, after three mends (a yes stayed over words Ai changed where the person had said something the
    same day; true sidings that name a graveyard were let past; "win two of three games" was refused as a share nobody computed). A siding plan that is a
    note alone was never written over: that was my mistake (B1547).
  - The courses that behave badly, `rust-work/r64b-studying` to `3011bc4a74`, and `b589b29bec`. `links()` had begun to scroll by the page's own timers, which
    a browser slows once its page is hidden: 3.4 s in view, 56.9 s hidden for five minutes, where 30 s are waited for. The app's clock drives it now, and
    three arguments keep the browser at its pace (B1583, `643a9fcb7f`, for the week).
  - r67c's pick 7, `1a85168123`: before its mend, the person's Undo of what went in by itself made room, and at the next start what had waited for them went
    in with nobody's yes.
  - `hunt/ai`: B1519 to B1522 and the one told by message (`ffe22c4683`, `1f38cdb813`, `43324943ce`, `c11fb31e51`, kept answers `e4efc5f7e7`), `9b7bf75724`, and
    B1594 for the week (`48f969b091`, a dead address of a server). `hunt/duel`'s `7071d22f32`. r67b-apps' `013ea0a861`, `1ada2b10fd`, `47a61cdce1`.
- **The crews' engine**, read (`neue-ai/src/crews`, the engine of `neue-core`, `neue-runs/src/crew_tools.rs`). Three found, each seen by a scratch test
  and the same in Kotlin by reading, all with hunt/ai:
  - A helper or an advisor asked for as a Stop falls is started all the same and works to its end with nobody waiting (B1617).
  - `agent_wait` without ids hands over every report again, oldest first, and the cut at 16,000 letters takes the middle out. Ten scouts in twos with
    reports of 2,000 letters: two reports were never seen by the one who asked, and 56,909 letters were read for 20,000. `until: any` waits for nothing
    once any agent has ended (B1627).
  - An agent started after the swarm's run is over, by words written there later, has no budget: $25 on a run of $10 (B1628).
- **Late on 31 December**: r67c's `5e9b393c6a` with its mends `d8e23f5d7c`, and `cf9468d0b5`: yes. r64b's tests `64b08cef15` and `034beeab8b`: yes, run
  here; `279946781d` (the mistakes tool asked of a few tests): yes, by reading.
- **What is spent past the word a person gave**, looked for on `789b4229e4` in all that asks a model. One found, with hunt/ai: the fact-check of a
  swarm's root is in no budget. It is on by default; a small night of made-up answers asked 17 times and its crew's log counted 8. After the run is
  over the last answer is still checked, and put right. Kotlin the same by reading. Every room that tests a swarm or an evening turns the fact-check
  off first, so a night under the app's own settings is tested nowhere. By reading alone: the critic of Ai's code and a watched video, asked for in a
  swarm, are in no crew's log either; and an advisor or a planner of Heavy Swarm that is stopped in the middle of its answer is not in the campaign's.
  Right: the root's own calls and summaries, agents, helpers, advisors, course studies, a campaign's amount a day, Sleep with Ai.
- **The nights' reports and what runs beside the panel** (`neue-ai/src/nights.rs`, `ai/apart.rs` in both crates): read, nothing wrong found.
  `night/taking.rs` is read to its middle. Nothing waits for me.
- **hunt/platform's tests of `neue-ai`** to `c6f6ed3169`: yes, all of `neue-ai` run (624), and what they ask held against Kotlin.
- **r67c's words over a swarm's question**: yes to `b499f4caad`, `48de9d7a5f` and `20460ba750` together: added, changed and taken out are each told as
  they are.
- **`improve/a`** (B1634): yes to `540cbd2cc7`, `330a6ea8c4`, `410953d65e`, `58f0092e94` with `51f0bf4dc3`, and the kept answers `8575485c71`.
- **hunt/platform's** `c61c7665e6`: yes. **hunt/ai's** `836c1521a3` (B1617): yes.
- **hunt/ai to `84538cad6e`**, the whole of `neue-net`, `neue-ai` and `neue-runs` run: yes to B1627 (`13b56efaa6` with `6b4eeb8e66`), B1631 (`9ba4a02a9e`),
  B1632 (`1624fb6242`, `847ec30c3a`, `becfaf32a4`), B1628 (`7ae1b94f72`), `93a16179cc` and `73d24d94a2`. `b1627-on-the-line.patch` was made before its mend
  is gone. What was left over is mended too, yes to `72bae6c3c9`, `2490d3708d` and `d45678fb88`: a night beside the panel has its last answer looked at,
  the panel says when it only waits for agents, and a video without a known price is said to be unpriced.
- **r67c, to `87cf0896dd`**: yes to B1640 (`32f91efd07` with `87cf0896dd`) and `63f152a6de`. **r64b**: yes to `f9caf6c8d8`, `f9dce22bed`, `12ffebf6a4`.
  **Critic A's** two tests of the study (`critic-a-study/two-tests.patch`): yes.
  The kept answers of `swarm-keep` on `rust-work/r67c` have a yes too, `a4e086dfa3`: three cases, each refused as before with a sharper reason.
- **An hour with Ai as its person, on the first joined tree `8a6c809e28`**, by scripted models through the real window, 1 January. Wrong:
  - Another deck opened while Ai answers is the one that `edit_deck` and the deck's notes then change, and the person is not told (B1649, hunt/ai).
  - **With a window under about 80,000 tokens Ai forgets all but the last message, and asks twice for each.** "hello" from the builder sends 191,808
    letters, about 48,000 tokens: 170,396 of them the 168 tools, 20,962 the instructions. The rule that sums a conversation up past six tenths of the
    window counts them in, and no summary makes them less, so it sums up at every message. Five messages to a model that counts truly, with its window
    unset (32,000 is taken for one on this computer) or 65,536: nine requests, and the last one held the fifth message alone. At 131,072: five requests,
    and all five messages. Nothing is said to the person. Kotlin by reading has the same rule (`AiContext.kt:72`). The conversation on disk is whole.
    To mend it: fewer tools for a small window; or sum up only by what the turns themselves take; and say it where the tools alone pass the window.
  - Small: the card of a proposal does not say which deck it is for, which shows once another is open. By reading: Apply asks `dirty` and not
    `unkept()`, so a new deck emptied again, with nothing to lose, holds it off.

  Right: Apply goes to its own deck, and holds off while another has unsaved changes; Ai's `undo` leaves the person's own step; Ai off, Stop, another
  connection, one forgotten and a new chat, each in the middle of an answer, and the change that answer then asked for was not made; a deck deleted
  under an answer is changed on the builder alone; charts, tables and lists that are broken, 200 deep or 228,000 letters long (28 ms a frame), and
  352,000 letters pasted in the box (50 ms a frame at most, test build). Not tried: pictures, voice, webs and siding, a command-line app, a phone.
- **The layings on `8a6c809e28`**, read by their differences from what was read before; each yes is with r710a-sync too:
  - r68a, `be3e354954`, with `b9b04255ea`: yes. neue-operator and neue-profile whole, settings, reader, duel_net, coverage, stale, the lane operator-tools.
  - hunt/ai, `cb742b360b`: yes. neue-runs (279) and neue-ai whole. One test of it fell once for its owner; here 22 of 240 with twelve at once. It read
    the crew's shown total before the thread that writes it was done; with one line that waits, 240 of 240. The app was right.
  - improve/a, `25ed331a97`, with four new commits of tests: yes. neue-core whole and the laws. Two of the pages' `tools` fall for kept answers that
    want writing after the join (`fixtures/tools`): Ai's tools are described in more words, so 476% reads 479%.
  - r64b, `c15d0b8f46`, with `1782ec46de` on top (a course of sixty chapters, the app ended at forty moments): yes. neue-net and neue-takes whole, study,
    ai_course, lab, the laws, and the sixty chapters by hand: no file different. An app killed is what it tries, not a computer without power.
  - r67c, `2e3c450e7e`, with its two new commits `d228279672` and `2e3c450e7e`: yes. neue-ai whole and the laws. It clashes with the second tree in five
    files, since three commits lie on both sides; r710a-sync has how to resolve each. Merged so with `6c643df3c8` here: clippy, neue-pages' own 656,
    tools_guards, tools_law, crews_law and tray green, neue-runs 284. What falls are kept answers, to be written after the join: `crews_played`, and
    `decks`, `memory_and_the_guide` and `what_the_others_let_by` of the pages' `tools`.
- **r64b's seminar**, `32a478347a`, `24521430a1`, `5331c59315`: yes to the code and to the last. Not yet to the test
  `a_reading_goes_on_wherever_the_app_was_ended`, which falls by a race of its own, and behind it a small real one: an app ended between the last line
  kept and the next tick leaves the recording of a person who keeps none, and no later start takes it away. With r64b.
- By reading, for the hour above: with *Ask me first*, a yes given after another deck was opened is refused (`still_about`).
- **Ai's half of the second tree as one difference**, `b670a5dabc..44ff01bbbd`: the crews, the conversation's run, the nights, Heavy Swarm and the runs
  of the desk read whole; of the operator a quarter, of `neue-core/src/ai` what those lean on. neue-ai and neue-operator whole are green there, neue-runs
  286 with `crews_played` falling for its kept answer. Each series was right by itself; two of them together are not. The first three have tests that
  fall, `review-b/pairs_tests.rs.txt`:
  1. A night whose last answer is looked at is told of up to four times: each call of the look (B1631, `27433a0c0c`) is a later line of the run's log,
     and a report is due whenever the log has one (`taking.rs` `due`, `nights.rs` `at_rest`, `da45937583`). The later ones say the same run again with the
     cost of one call. The look is on by default.
  2. What the person asks in a swarm's conversation after its run is over, and stops, is put in that run's log: 42,822 tokens on a run of 10
     (`root_cut`, `d45a90328c`). Answered whole it is not (`goes_its_own_way`, `27433a0c0c`). By 1 it makes one more report too.
  3. A note of Claude's that found no room beside an agent's long ones counts as read (`Handing::left`, `ee82c0019e`): the root never had it, and Claude
     is not told so as the run ends (`unread_from` in `root_done` and `claudes_note`, `45a04b659d`).
  4. By reading: a mark that Claude put on a part is told to the units as the owner's, "The owner marked it …, and said: Claude (working for the person
     …): …" (`swarm/brief.rs`, `7f594b2b3c`). The planner is told it rightly (`scheduler.rs`, `698b5150a4`).
  5. By reading: what the person is quietly told of a campaign Claude is told too (`tells`, `bd39c6957e`), but for the two that came after: that it
     stopped for the day (`day.rs`, `b8a64de190`) and that it waits for the app's cards (`tick.rs`, `d01372843a`).
  6. Small, by reading: thirty days after a swarm ended its log is cleared, and with it what `run_is_over` goes by: an agent can be started in its
     conversation again without a budget (B1628's rule). And a computer kept awake for a swarm may sleep while its last answer is still looked at.
  The lead has numbered these B1687 to B1693. **The rest of that half** (the operator whole; goals, questions, rules, what goes in by itself, skills'
  versions and the chapters a study writes, of `neue-core/src/ai` and where the window does them) has two more, and one by message:
  7. A no given *One by one* to a write that changed something, while a later write to the same place waits, cannot be carried out then and never is:
     the later one is decided, and what the person said no to stays in the guide. `left` (`tray/mod.rs`) knows a yes that is still to do and the undoing
     of one, and no no; so the tray has nothing to press, and `drops` looks at open questions alone. *No to all* is right: it takes the newest first.
     The test that falls stands last in `review-b/pairs_tests.rs.txt`.
  8. By reading: a chapter that a study drafted is not asked of the deck's rules at its Keep. The playbook's drafts are (`judge.rs`, `ruled`, G14,
     `969eeffc3b`); `chapter_gates` (`chapters.rs`, `fca5ad6c52`, a day's work beside it) has no rules in its context. The rules are asked as the
     chapter is drafted, so it is one made between the draft and the Keep that is missed: a chapter waits where no advisor can be asked.
- **The World and sound of the same difference**: `neue-script`, `neue-sound`, `neue-takes`, `neue-core/src/world` and the pages' `world` and seminars
  read; nothing of two series together found. Of the pages' words for a reader (the `aloud.rs` files) only how they meet the microphone.
- **r67c's ten nights and help page**, `2bd87889c3..ea40bb36b8`: yes. The ten nights ran here with six other seeds (20 to 25), green; clippy and format
  clean. The page was held against the app: its words, its presses, its pictures and what Overnight may do are so. Two things beside it:
  "Where you changed the same words since, it says so" is true of *Undo the 2 proved*, and not of a No: the tray says "You said no. It is not asked
  again." and not that the changed words stay. And the ten nights write only lines that are added; one that changes a line would have met 7.
- **hunt/ai's mends**, `1183ec20ce..749d597eb8`: yes to B1687 (`2890dccbcc`, `2dbd97e748`), and to B1688 and B1689 (`749d597eb8`); my three tests pass
  there. Not yet to B1649 (`9f26fe8332`): where a model makes two calls in one round, `edit_deck` and `memory`, the first is refused and the second goes
  to the deck the person opened, for the refusal marks Ai as told before it has read a word of it. Not yet to B1686 (`bc0db68fce`):
  `a_providers_bad_days` falls with four notices that Kotlin does not give, where a provider refuses within a call. neue-runs whole there: 295 passed,
  that one fell.
  Both mended since, and yes: B1649 with `e8e949efc7` (what Ai is told counts once the results of its round were sent), B1686 with `f2a3b1619e`. Yes
  too to B1685 (`794feef20e`), `0c7dbcc5b6` and the kept answers `f7dc357aa1`. neue-runs whole at `e8e949efc7`: 296, none fell.
- **r64b**, to `49a3d44e5c`: yes to the seminars' mends (`609b200732`, `f38a1fc408`), B1696 (`7912065659`) and B1663 (`14ae82fd71`, `785462aebf`,
  `2c0d1a92b9`). The first of B1663 offered the lines of the app's own soul as learned, where the lesson was the first conversation, and its *Undo all*
  took out a line that a sync had put in the guide during the lesson; the last mends both. **A lesson still open in the same app counts a sync's line as
  its own**, by reading (`changed(before, now)`, and Kotlin's `tuneBefore`): older than this, and without a number.
- **r67c**, `ea40bb36b8..eced9943e1`: yes. *Reached* and *Not yet* in the morning report. Small, for after: Claude at the desk does not hear of either.
- **r67c, on from there**: yes to `1bf9495c03`, `c21053d4ed`, `086a9d4374` (the person's word on a goal stands in its own line, and Claude at the desk
  hears of it), `96db3e7722`, `6e1cbda948` and `274414c13c`. nights 21 and 43, goal 57, goal_seat 16. `16a4199217` (B1695) has my yes only together with
  release-prep/security `64e8542d18`, `f936982d08`, `58546b79a0` and its `noes-with-b1695.patch`; laid together, proving_tests 45, crew_reviews 13,
  operate 64, questions 58: none fell.
- **r64b, on from there**: yes to `5603c44f40` with `3ffa663c8b`, `a0dad2cb53` (a lesson is known by what it wrote itself) and `00c585ae9c` (a sync tells an
  open lesson what it brings), the last by reading.
- **r68a**: yes to B1690 to B1693, to `b4829a0d6c`.
- **hunt/ai, on from there**: yes to `fa786e7ba3`, `a515a57be3`, `6c0403a491` and the prices, `72573935c3` to `cb13de6340`: the arithmetic and the code.
  No price was held against its maker's page by me.
- **release-prep/security**: yes to `73fd1e856f`, `5eec7c989b`, `0c77708ac0`, `c1116210b7`, `09a487c77e`, `a91e239dbf`, `810035ef95`, `925d4dfba0` and
  `4e05c29588`. bare 6, doors, course_named and tools_learn 37 ran here.
- **r713**: yes to `d791fbe19d` (LATER 85). by_keys 27.
- **hunt/ai, what things cost**: yes to `bd7c01d6cb`, `200e59c444` and `aa6da1e6c5` to `a3c3deb0aa`, and by reading to `c486d96633`. `006a4d250d`, a line
  over the box for a model that cannot read all it is told, waits for kai's eye. traced_law, talk 43, sleep 24, helping 15, ai_wire_edges 15 ran.
- **r64b, to `87bc9da82d`**: yes. neue-pages' lib 664, seminars 47, ai_lessons 20.
- **r62-book's B1707**, a person's own words in a guide: yes to `f2d84e2cec` by itself. Not yet to `82b70d9a10` and `e7d14245d3`: what Ai names in `theirs`
  is taken as asked for in any answer to the person. After "Update the guide for the new list." it replaced three passages of theirs, the window said
  nothing, and its own words were noted as the person's.
- **Ai's half of the second tree as one difference, once more**, `b670a5dabc..d65cebbe03`. To `44ff01bbbd` it was read before (above); this time all that
  came after it in that half, and what had not been read as one: the tools' chokepoint (`tools/policy.rs`, `tools/mod.rs`, `opened.rs`), the tools for
  notes, guide, siding, goals, questions and siding's questions, `lint.rs`, the conversations beside the panel, *What is weak*. Each was right by itself.
  The first two have tests that fall, last in `review-b/pairs_tests.rs.txt`:
  1. **The note of a swarm beside the panel, where its deck stands in a web, is written under the name of the deck the person has open, and is held to
     that deck's rules and not to its own.** A swarm keeps to its deck (`caller.about`) in `target`, and so the note goes to the right web; but the name
     put before it (`builder.named()`, `tools/memory.rs` `memory`) and the deck whose rules are asked (`whose_rules`, `builder.deck_id`) are the
     builder's. Ran: "[Glass Bells] Lanterns hang in threes." stands in the web's notes, for a swarm on Paper Lanterns with a rule against those very
     words; with its own deck open the rule refuses it. `memory_report` names the guide of the open deck to it the same way, by reading.
  2. **What Ai opens by one of the app's actions it is told the person opened.** `run_action` leaves `NEW_DECK` and `WEB_NEXT` to be done after the
     answer, and `knows_what_it_opened` (B1649) looks before that. Its next write is refused with "the person opened something else while you were
     answering". Nothing goes to a wrong deck; a round is lost, and Ai may tell the person so.
  3. By reading: **an agent's *Ask me first* is answered without all of it.** The panel's card cuts what is long and has *Show all* (`Asked::Confirm`'s
     `whole`); `put` hands an agent's question on with the cut words alone, to the tray and the phone. That something was left out is said there.
  neue-runs whole at `d65cebbe03`: 307 passed, `crews_played` fell for its kept answer. Nothing was found of a store read in two shapes, of a write
  with two judges, or of what is held back for kai being reached from elsewhere: *What is weak*, the lines in the search and a goal's end were looked at.
  Not read line by line: the tools for the World, the Mapper, the duel and presentations, the panel's drawing, and the tests.
- **After that**, each told to its builder and to the lead. Where a yes is to several together, none of them goes in alone.
  - **r62-book's B1707, whole**: yes to `82b70d9a10`, `e7d14245d3`, `c40ad47ab4`, `5c953d33fa` (B1805, right by itself), `9b0985ccba`, `f4a980dd53` and
    `d5fd6915d2`, together. The last mends what stood against it here: an older wording of the person's own, brought back by Ai, took their newest. Yes
    to LATER 89 (`234882c1c3`) too, where a person puts a chapter back by a press. own_words 14, guide_rewrite 11, guide_own_words 10, the reader 30.
  - **r67c**: yes to `0692497580`, `2f2b674d7b`, `ab1badbc24`, and to `0c75f0cad2`, `e77f9bb52b` and `800d976380` together. What they are about was told
    by message.
  - **release-prep/security**: yes to `ebe6819586`. questions 60, held_questions 7, proven_alone 13.
  - **r68a's B1800**, `1132c34a1d` and `75f6c676fd`: yes. crew_reviews 12, person_law, and the whole of neue-operator.
  - **hunt/platform**: yes to `85254e2b63` (B1762) and `4e5ded01c9`. The gifts, the foil and the faces 50, recognised 10.
  - **hunt/ai**: yes to `061e5a51e2` with `f79af7a280` (B1830), `a6da975f76` (B1831), `1b43f4957a` (B1788) and `b289082bbf` with `2ac375a303`. goals_tests,
    opened_tests and crew_checks 28, rules and ai_more 60 in all.
- **Whose deck a call means when a swarm makes it**, asked of every tool that takes no `deck_id`, at `9d50d4fa3a`. What B1830 left:
  1. Ran (B1890): a yes lands on another deck than its question named. The rule is asked before the person is, and not after. The card said "The deck is
     Paper Lanterns", the person opened Glass Bells and then said yes, and Glass Bells was renamed. The test that falls is last in
     `review-b/pairs_tests.rs.txt`.
  2. Ran: `train_tune` sets the training of the open deck. `run_instrument` and `world_tool` study the open deck where `args` names none, so a number of
     the person's deck can stand as proof for the swarm's.
  3. By reading: `world_new` with the scope "open", `present_edit`'s create without a deck, Shootout's results, what-if and rubric, and `lib/deck/` and
     `ygo.deck()` in a script are the open deck's too.
  4. A refusal leaves no swarm standing: whatever takes a `deck_id` still works. "open_deck it first" sends it in a circle beside the panel, where
     open_deck is refused. The duel's tools mean the seat at the table, which is right.
- **In the evening of the same day**, told to each builder:
  - **hunt/ai's B1890**: `4b897d85cc` holds a yes to the deck its card named, and `87075ad213` gives a swarm's studies, scripts, new worlds and new
    presentations its own deck. Of what was listed above there is left: a campaign's unit, which the rule does not ask of its own deck (`similar_cards`
    with a group, the Shootout's numbers), and `lib/deck/` in `world_read` and the worlds' apps. `2feb7ef7f7` and `c6abb6271f`, what things cost: yes by
    reading, and no price was held against its maker's page by me.
  - **r68a**: yes to `50081d354e` (B1845 to B1848, B1860) and `0b3bc48f69` (B1859), and by reading to `106a365d8f`. two_hands with 300 steps a seed,
    operate 72, law 20, siding 64, tools_law 12. The list of tools that can only work on the open deck stands there and at hunt/ai's: one is enough.
  - **r67c's B1832**, `c1be3a6fa1`: yes. remote 30, remote_attacked 10, remote_desk 16, crew_tools 21, crews 43, ai_crews 18, settings_remote 30,
    tools_crews 60, tray 15.
  - **r64b's B1888**, `73906dbb86`: yes. prep 91, siding 64.
  - **release-prep/security**: yes to `f8de41e645` (B1858); what else was read there is told by message.
  - **r62-book**: yes to `19ddcff4cd`, `f812a7087e` and the merge `41c7f23855`, where what a person adds by hand is theirs too. drafts 13, reader 106.
  - **Read and right, their tests still running as this was written**: hunt/ai's `e1e990ed97`, `750c64a8b0` and `59e2aa32f9` (LATER 99); r67c's `d713716d5b`
    (LATER 93); r64b's `67258add31` and B1900; the patch for B1827; r68a's `83304a441f` and `b1800-alone.patch`, which lacks nothing that B1800 needs.
  - **Not yet**: r68a's `5b4dece915`. Told by message.
- **Not run for any of these by me**: the whole of `neue-pages`, whole parity, Windows, a Mac, Android.
