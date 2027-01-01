# Handoff: reviewer A (`review/a`)

Written 2026-12-23, last on 31 December in the evening. The brief is `docs/harness/briefs/review-a.md`.

**Planted mistakes in what was joined since 1.3.7** (28 and 29 December; `tools/mistakes/pages.py`, whose README says how). The tests are on
`review/a-tests`, each seen to fail with its mistake; no fault in the app but B1386, found by a test that wavered.

- Asked of the pages' tests and neue-host's: library, brought. Of the pages' nearest 60: builder, webs, prep. Of all the pages' tests: backups.
- Of the 12 nearest alone: tools, present, ai, most of sync, the end of Shootout. What got past was read, and asked of every test only where it keeps,
  deletes, undoes or spends. The rest of those lists is unproved, and says nothing against the code: mostly sizes on phones and words.
- neue-ai, 1,039, of its 25 nearest tests; about 220 of what got past asked of neue-runs' too. New tests: a campaign's stop, its advisor's
  backlog, a sleep's Keep, the two limits on an agent's provider. No test holds the minutes of a Sleep with Ai or Deep: left at the lead's word.
- The Lounge, 791, of the 60 nearest: of its host all that got past was read; of the browser's page, sizes alone. New tests: whom a full
  Lounge lets go of, and that a table is sent to its own room alone. The rules in neue-core (`duel/lounge`, `duel/net`, 372) were asked of the
  Lounge's tests, then of `hidden_net` and Kotlin's answers: 18 got past, read, and none gives a card away.
- Held twice over, so that one planted mistake shows nothing: Ai turned off, a file changed during a sync, a hand's own answer kept from its judge.
- Not tried: neue-runs, neue-host, neue-net and what else changed outside these. A mistake said to have "no end" was slow, and says nothing.

**Rust's suites at `5dc23857d`** (28 December), all green: neue-core 606, neue-store 176, neue-profile 73, neue-net 220, neue-app 64, neue-operator
168, neue-script 91, neue-sound 55, neue-takes 62.

**Built here, at the lead's word: a backup put back**, both apps, each fault with a test that failed first.

- B1000 and B1003: joined and in the release after 1.3.6.
- B1001, B1002, B1004 and B1070, and the one last put back kept over a restart (`backups/last-restored.txt`): `738addf83`, rel-installs' yes, for
  the lead to join. One file that cannot be written is left out and named and the rest goes on; a full disk stops it at once, the settings
  left as they were. The words are `Restores` in Kotlin's core, and `backups.rs` in Rust. A test makes the disk full by `BackupCenter.writes`
  in Kotlin and by `System.puts` in Rust, since no system here can be made to refuse in earnest.
- A campaign whose log is not put back is left out whole, since with no pause in its log it would run and spend.
- Left for later: letting backups go by the moment in their manifest, those dated ahead first.
- Left as it was at the lead's word: one damaged entry refuses the whole backup (IMPROVEMENTS 113).

## What to try by hand before Kotlin's next release

Said to the lead on 25 December, after `ead288a3a..3102bb16e` was read as one difference. After each, who could play it without a hand.

1. Android, over the version people have: Auto save off, a deck changed and a note half typed, *Install* pressed, updated, opened: both are there.
   An emulator (r67b-apps).
2. Windows with two screens, one at 150 %: closed on the second and opened; with that screen unplugged; on a laptop at 200 %, with the Setup's
   *Next* in sight. A runner has one screen, whose size can be set (r76b's rig); two screens are a person's.
3. Windows: a backup put back while a world, a duel and a presentation are open; then with one of its files held open by another program. A
   Windows runner: a test can hold the file.
4. A small disk filled: a restore stops, says so, and the app opens again whole. Linux with a small disk made for it (r76b did so for the first
   start). Not tried by me: my tests make the disk full by a word.
5. A phone lying down, the largest letters: a card's name declared with the keyboard up, and the way back pressed. An emulator
   (`QuestionWalkTest` walks a part of it).
6. A phone at a Lounge table: Respond, Pass, Allow and Leave each pressed. An emulator and a door on one machine; the browser's page in Chromium.
7. A take of a minute on a Mac and on a phone: lips and voice together at its end. A person's: no runner has a camera.

**The base `c5d547556`**: neue-pages whole, 3,728 passed and 2 failed, both explained and mended by the lead (a day written the old way in
`settings_remote`; the World's graph laid out by another cosine than Kotlin's, `world_shots`). The wrong ports of its 16 joined lanes: 766 of 766
caught. **B1244** (`4adaf71c4`): yes, its test run.

**r67c's staged flushes** (B1239), the store, the shelf and the restore: yes at `cec101794`; r710a has the sync's half.

**B907** (`rust-work/r710a-sync`): yes at `84af3f52ec` (Rust) and `7a985ca519` (Kotlin). Not held by a test: the deletion of an item that waits unread on
the shelf. Joined with r67c's, a deletion's line must still be written before the file goes.

**r78a's B1269 to B1271**: yes, with what was left of them (`cb9fd4783`, `704a61fbf`).

**B907 joined over the staged flushes** (the lead's, `0357a9490`): yes. Thin by reading, for a power cut alone: `carryOver` and `carry_over` do not wait
for the bytes of the lines they add. The lead has it.

**B1286 and B1287** (`release-prep/installs`, `bdc4a15eae`): yes, both apps; the walk by reading alone.

**B1285 with B1328** (`rust-work/r710a-sync`, `884ac20bf`): yes, for 1.3.8. No test holds that Kotlin's `SyncCenter.began` calls `memory.began`.
`BackupRoundTripTest.aDocumentThatDoesNotRead...` wavers by itself: it takes the first backup of a folder that other tests write in.

**B909** (`cc856c7539`, `f6bfe9a18a`, on the same branch): yes, both apps, read whole and told to the lead and r710a. Stopped at the pause before they
ended: `sync_pins` and `coverage` at `f6bfe9a18a`, Rust's plant (the line in `place_decks` taken out), and two of B1285's four plants in Rust. Run those
first.

**Paused on 26 December, by the lead's word, until the lead writes after Monday 28 December, 18:00 UTC.** Nothing else waits here.

A test that plants or reruns wants an empty `rust/target`, or `a_test_can_open_only_a_scratch_folder` fails.

- **rust-work/r68a** at `c6c952b2b`, B1189 with B1181 and B576's Rust half, the close whole: yes. Four faults were mended on the way: the app ended itself
  before what lies in files was kept, with a library another program held (twice: with nothing under way, and with a write under way); a new deck saved
  twice; a refused copy left unsaid. Only a device can show Windows, a Mac's logout and a phone's slow storage.
- **Kotlin's close** at `f77eeedbf7` (`6fd94a43c`, `4b7993526`, the merge `9ef8d729b`): yes; 3 planted, 3 caught.
- **hunt/platform** `f1aec05c6` (B1181, Kotlin): yes; its tests pass. No Mac or Windows was tried.
- **rust-work/r710a-sync** B1190 (`ad9c059e12`, `1f4d76bdf9`): yes in both apps. 4 planted, 3 caught; a test was asked for that the desk checks the seal of
  what stands there. Two desks with paired phones on one place write the same feed and never come to rest (read, not tried; as before).
- **rust-work/r710a-sync** `851d26913..a1b260351` (a crew's progress calls no sync, the feed's seal, B1163, B1166): yes in both apps. 4 planted, 2 caught;
  two lines of `sync/centre.rs` want a test (`phone_took`, and the second `tell_phones(true)`).
- **rust-work/r72a-decks** B614 at `dae913ba51`: yes in both apps, after two faults mended. The rest of that branch is reviewer B's.
- **release-prep/installs** `a08d0da35` (the walk alone): yes by reading.

Read on 25 December, each with the lead's answer sent:

- **rust-work/r67c** to `ed97f6d23` (Shootout lying down, B23) and `b811de391` (its exp, ln, pow and cos the same on every system): yes. Open: with a phone's
  letters at 200 % the hands are 0 to 15 dp high at 360 dp, in both apps. The 24 exact bits, and four million values, are the same on x86-64 and in WebAssembly.
- **rust-work/r67b-apps** at `1166ea7fd`, Back on Android in both apps (B1158, B1182): yes by reading, on a green emulator run. Mended on the way:
  the last Back ended the Rust app's activity, and Android 16's Back keys were all spent. Kotlin never had B1182, so its change was
  taken back whole (`a1cb0775f`). `de4042734`, the screen reader on Android 8 and 9: yes by reading, on its runs.
- **release-prep/installs** at `c08e5255a`, the crash copy (B996) in both apps: yes, after one fault was mended (a deck Auto save had just
  written was copied by the next crash, in Rust). A second crash takes the first copy's place in the offer; both files stay.
- **r76b** `a66bfcf98`, `e8a210603`: yes. The note as the app opens cannot come to somebody with nothing newer: 1,129 stored texts and every
  key the settings, webs and Prep ever had were tried. **improve/a** `2001c520f`, `ed73c50bc`, B1142 (`9e3e65c41`, `516a9655f`): yes.
- **hunt/pages** as one at `4e3ad50c8` (B956 in both apps, B960, B962, and in Rust B969, B1104 to B1106): yes. 21 mistakes planted in Rust:
  15 caught, 2 made harmless by the code itself, 4 missed (told to them). Not run: Kotlin's guest page, a real phone or tablet.
- **improve/a** `453d6b04d` (the test the sync release waited for) and `e53a5d50a` (B1099): yes. Older than B1099's mend and open, no deck lost:
  the open deck asked for while another is read does not count, and a late save with Auto save off goes on to save the deck that came since.
- **r76b** `46af2a4e0`, `54533ca49` (B1087): yes. **hunt/platform** B54, B569 to `dc02a6929`: yes. **hunt/pages** B960, B968 and B967: yes.
- **r67b-apps** `2504bb09f` to `2cd2e86e0` (B993, B999): yes; nine planted mistakes all caught.
- **r62-book** `77d1e8e11` (B206, B211), `0b2699499` and `bd86196f1` (B103, B104, B106, B654): yes. `1a6ff5d62` went to reviewer C with notes.
- **r67c** to `e12393719` (B12, B22, B158, B159, B893, B894), both apps: yes.
- **r72a** to `f8d713b62` (Format, Decks, Shootout): yes. Three tests are still to add for Shootout: a surprise asked at most once in five, what
  Trust's switch changes in a session under way, and a lean turned off that comes on when it is stepped.
- **r64b** to `208077cec`, both apps: yes; eleven of twelve planted mistakes caught.
- **hunt/duel's runner of seeded duels**: it tells that two apps differ, never that a duel was played right. Six mistakes put in the engine all show
  against Kotlin's lines; by its own rules alone one does. In the twelve kept duels no Trap is used and nothing is negated. What to ask of the
  log itself, before the players are changed, is with the lead. B104, B149 and B174 were mended twice, there and elsewhere.
- M on a friend's Lounge page passes at `cd49bcd36`.

Before that:

- **r78a** to `aa76e56a3` (joined): Ai's seat, the fact-check, B452 to B454.
- **r713** to `3dbf919fb`: yes. Its builder (session_01Sk61mSooCzY55RBquYXHqC) has four mistakes that no test sees. Open in Kotlin:
  `PlaybookSeries.kt` keeps its plan after a run, so Start again judges a second attempt at the first one's bar.
- **r712**: the data folder in Android's Files app alone, `de95eb448`, `afc9e9e07` and `7d370c9e5`: yes, by reading, no device. Its duel
  voice, seminars and takes were not read here, and the merge `df686e3e8` holds changes of its own.
- **hunt/duel**, the Lounge's seat rule at `4579c4a8d`: no fault in the rule; hunt/pages read the rest. Two
  choices it left open were settled at 18:11 UTC by Claude in kai's main chat, to whom kai had handed them: a player whose held seat ran
  out counts as having left, and a watcher who has seen both hands takes no empty seat in that duel. `4579c4a8d` allows both, so both
  are still to be built and read. To mind in reading: whoever enters a room that shows both hands sees them at once, so there nobody new
  can take a seat until the duel is over; a room that shows only what is face-up is as before.

- **r64b-studying** to `38fece448`: yes. **release-prep/installs** to `081c20d7c`, with B183 in both apps: yes (Android by reading).
- **r67b-apps** to `6482253da`, B10, B11, B135 and B136 in both apps: yes, by reading.
- **r72a-decks** to `3b85d4195` (Siding, Prep, Format, B89): yes. Its builder still mends three small card pictures without a mark.
- **r62-book** `536570ef9` (B6, B7, B8, B103, B104, B106, B654): yes; its B135 and B136 are r67b's too, so one pair is to be dropped.
- **hunt/pages** `1149910cd` and `0ade6c7ea` (B601, B602, B15): yes; r72a's builder fixtures are to be written again after the join.
- **The ring round the card a finger left** was a square of 11 pixels at its corner (`builder.rs` `ringed`). Mended here in one line, with a test that sees it;
  r72a's builder mends it too, so one of the two is to be left out.
- **A player cut off for over three minutes** may sit down again (`4fd81f53a`): the lead's decision, against the pick told at 18:11, to be put before kai.
- **Tests added here**: a closed window keeps what was half written; who is told that their Lounge seat went; an unknown card's number in its place;
  the ring; what guides are known is said while others are counted; a hand on Ai's face on its desktop.
- **Two worktrees must not share a build folder**: cargo takes the one's library for the other's, and a planted mistake reads as past.

The lead runs the whole suite over each batch: here it is reading, planted mistakes and the slice's own tests.

**To build the friends' page here**: `rustup target add wasm32-unknown-emscripten` inside `rust/`, and emsdk 4.0.23. GitHub's own copy is
out of reach; the image `emscripten/emsdk:4.0.23` on Docker's registry holds it under `emsdk/`, in its second layer.

**When a gate is run with `CARGO_TARGET_DIR`**, look at what is under `rust/target` too: `ulp.sh` once asked an old program there.

**`usability/first-deck`** at `14b7a9319`: read in both apps, no fault. It waits for the end of the rewrite; the lead has what its
merge must mind.

**r64b-studying** to `8f6e47360`: yes. **r76b** to `0d796f8c6`: yes; its picture tests pass with AVX-512, with AVX2 alone and with neither
(`SkOpts::Init_skx` and `Init_hsw` made to return at once in the built programs). **release-prep/installs** at `ef6e9bedb`: yes, nothing of it run
on Android.

**Ai's writing tools** were given every small mistake at once: 3,887 tried, 3,258 noticed, 498 past, 131 never reached. Most of the 498
are words and limits. Those that could lose something of the person's are held now by `tests/tools_keep.rs` and the tests in
`src/tools/files.rs`. Not held, since no test can come between: a guide or its suggestions changed by another while a tool writes, and
the deck changed while a lesson is kept.

**The tests of merged pages**, `review/a-tests`: `tools/mistakes/pages.py` (its README has how). The lead has all of it up to
`5dd93ae26`; `e75d8983d` adds five for the guide's reader.

**The machine.** If Maven Central answers 429, run `tools/rewrite/maven.sh`. A Gradle build of
`:neue` and two Rust builds at once run out of memory.

## Where this stands, 31 December, in the evening

1. **On the line for 1.90.3, mine**: B1549 and B1566 (a key of August's in `deckbuilder.ui`), B1529 (joining a server others sync with), B1530 (a sync's cost).
2. **Waits for the version after 2.0.0**: B1531, `f5c31e25ae` in `review/a-tests`, on the joined tree. Reviewer C's yes, with 200,000 made-up documents. Joining it with
   B1566 needs a hand in `replace_classic_ui`: take B1531's form, which does all that the other does.
3. **stores.sh** on the line at `b2bd578249`: passed, both ways; the Rust half once more with `cardBack` put into its row by hand.
4. **hunt/platform's merge of a sync**: Kotlin 1.3.9's own engine has been played as one of the devices (`015dc91aae`), so nothing holds my yes back. It joins last.
5. **hunt/pages**: `75a57c9dd6`, `76e380901c`, `931604678e` and B1495 (`9eb564a894`) read, no fault found; no mistakes planted in them.
6. **r72a-decks**: B1501 (`58f0ad6f59`): yes; `duel_net` 61 green, five mistakes planted, all caught.
7. **Settled about old settings**: at all 525 release tags every stored class was compared with 1.3.9's: the only keys ever dropped are
   `UiPreferences`' `cardBack` (v1.2.12 to v1.2.42) and v1.1.0's `cardGutter`, `theme` and `lastDeckId`. All four are B1549's.
8. **Small, seen and left**: the weekly backup is made only as the app opens, though Settings says "once a week" (both apps); a picture of a guide cut short on a WebDAV
   server is never sent again, since `sync/art.rs` goes by its name alone; `sync/shelf.json` stays behind on a way back to Kotlin (by reading).
   **B1555** (`20f9e5f8ac`, hunt/platform): yes, for 1.90.3. **r62-book**'s three forms of a guide, `a9457d5c4d..b552dbb024`: yes but for a long word in a table,
   which may stand up to four points over its neighbour (told, with a table that shows it). **r72a-decks**' B1490 and B1489 (`8ba9e4b4ea`, `8413a0a895`): yes as one
   commit, since the first does not build for Android alone, and with another number than 42, which B1555 has. **usability** `e45c59a03d` to `0c8b85eeb4`: read, no fault, not run.
9. **After that**: B477 (`e6434f7d33`, r710a-sync): yes, four tests still to add. usability's ten (16, 18, 19, 20, 24, a deck pasted, an event on one page, another test hand,
   a guide by hand, Ai's setup): read, and yes by reading but for 19, whose cover lets a card carried under it be played by the next player's click.
   **Two tests of neue-runs waver under load** (three whole runs at once on four cores), each for a small fault of the app; neither is mended, since each needs more than a small change.
   - **B1621**, `queued_stopped_and_queued_again…`, either plan's app: "it was never told Lantern …", or "told again though it was at work on it". What the program says reaches the app late,
     and the app then does not know what the program had read when Stop was pressed. A longer `CROSSING_MS` is no cure: with every line held back by hand for 60 or 130 ms the test
     fell 3 times of 6 as it is and 2 of 6 with no end to the crossing (none of 3 with nothing held back). A cure needs two things: the program's own word for each message it took
     in, and its last lines read after a Stop before anything is counted as unread. Whether Claude Code's `--replay-user-messages` is that word is not tried. Kotlin has the same rule.
   - **B1622**, `a_swarm_on_a_plan_whose_budget_is_spent…`, seen on codex: the refused calls are counted at the app's server at once, the rounds from the program's lines, which come later. A late
     line makes calls of one round look like two, and the answer is ended a round early, before the root has written up. By reading, Claude Code's can be too. A cure sets each refused call beside
     the line that asked for it, for both programs; a call refused before the budget is looked at is not counted today.
   - **A red run with one of these words, and no other, is this.** Any other words are not.
   Both are mended on hunt/ai (22aa2041af, 37534186ed), read and yes: see below.
   **usability's ten, with mistakes planted** (at 9d5a3eabd8): three of seven caught. Not caught, told to usability: a hand heard under the cover, undo from under it, a deck whose cards were all taken
   out, a pasted list with too many cards. `a_round_is_logged_as_it_ended_and_the_next_is_the_one_after_it` falls there with nothing planted: it still asks for "Brier".
   **neue-store and neue-profile read as a stranger reads them**, but for `check.rs`, `ends.rs`, `lexical.rs`, `names.rs` and parts of `folder_place.rs` and `halves.rs`: one fault, mended in `5ee2b3a50c` on `review/a-tests` (from the
   line's 3ac652dd9b, no number yet). Classic settings that do not read went into a backup as the defaults, and a restore put those over good ones; Kotlin's go in as stored (B514).
   Its test falls without the mend; neue-store whole, neue-pages' `backups` and clippy of neue-store green. Rare, and only the format and the effect search are at stake: it can wait.
   **Read in the late evening, all yes**: the lead's 37016a7056 (the Mac's menu bar; by reading); hunt/platform's 49badce110 (B1586) and a64008bb24, which mends the two things I asked for with it, both with the sync merge;
   usability's c18435f61b (the cover): a card held right through Tab and Enter, the pointer not moving, was still played: mended in c5ab6e6757, yes, with
   the tests of 35123d13c1;
   r72a-decks' 8dde354278, together with 8ba9e4b4ea and 8413a0a895; hunt/ai's 836c1521a3 (B1617), 22aa2041af (B1621) and 37534186ed (B1622), with ac70b58d7d and ffe92e59db: the two evening tests 16 times under load,
   none fell, and ten planted mistakes, all caught.
   **In the night to 1 January, all yes**: the reader thrown back (B1639), 3d8efe57d9, which is 9956156237 on the line, and 2c9e72d38d, which I asked to have taken with it: with the rows' mend alone a chapter called
   "Cover" or "Glossary", or two terms told apart by a mark alone, still threw the reader back, and with both none does (442f06e25f with it: `--test reader` and the library's `reader::` green). For later: a chapter called
   "Sources" in a guide that has sources shows their list where its heading should be (by reading). hunt/pages' 56eb3b06cf, 861fe6b8f0, db3dbaf3ed, c60a36fd5a, 31315bbb7c, 84dce3afd2 and cef5e76700: six of seven planted
   mistakes caught; a heading's card with no picture is asked for by no test.
   **Storage, sync and backups used as their person would, on the joined tree `8a6c809e28`** (1 January; made-up decks, two and three windows of the real app over one folder; the script is not kept). **Nothing was lost.**
   - Tried: a backup restored on one device after the other had changed, deleted and made decks; an edit made meanwhile on the device that was away; one deck changed on both, deleted on one and changed on the other; the folder
     gone, empty, back again, and its blobs thrown away; sync off and on again; one device moved to another folder before the other; a deck open in the builder with an edit as another came, with and without *Auto save*; a deck deleted
     elsewhere while open; **a data folder copied to a second PC and both used**; a month-old backup restored on a new PC before sync is turned on, and after.
   - A month-old backup, then sync: this month's decks win, the old ones are kept as copies. Sync, then the backup: the old ones win on every device, as the dialog says, and the newer are in *Before restoring*.
   - How long, unoptimised: 4,000 replays and 200 decks went in 4.6 s, came to a second device in 13 s, and were looked at again in 1.4 s; twice as many take about twice as long.
   - **Small, each a person's to see, so for a form and not for a commit**: a deck kept twice is told only where it is the one open in the builder; otherwise by "1 kept as copies" in the status until the next look, some seconds later.
     What sync and a backup say they hold (decks, webs, Prep, settings, Ai's notes, pictures) leaves out duels and replays, presentations and worlds, which are in both. *Restore…* beside a backup restores at once, though its
     three points say that something is asked first. "Choose it again in Settings › Data & offline › Device sync" is said on that very page too.
   **The layings on `8a6c809e28`, by `git range-diff`, all yes** (told to each owner and to r710a-sync): hunt/pages b47a8fe4f8, r78a 5452d1e134, hunt/platform a2b32ab17b, r67b-apps ff41c249d3, r72a-decks 8faaa1adf7 (its
   page of 50c61a93ff too, but not `the-pages-after-the-switch.patch`, which has two things for the lead to weigh). After them: hunt/platform's b8a24a4f88 (by reading), r67b-apps' c55bd28132 and 06888a4dff, backups of every
   age: 11 mistakes planted, `every_age` sees five and the older tests four more. What it does not see is told: settings are compared with the very function that keeps them, a study cut short is not asked for, and only the
   first place of each row of `stores.txt` went to an older build. I ran neither the older builds nor `gives` and `takes_back`.
   r62-book's laying too, f67d1a2f57 (merge 80f4fb36e0): yes, with the backup and guide tests of `neue-core` and `neue-store` run on it. And hunt/platform's 8978815d1b (B1605), 7466c0865f (B1607), d2183e29c3 (B1608) and
   f33d6b1d5a (B1606): yes, for after the switch, met by no real device. Of ten mistakes planted in `neue-devices/src/sound.rs` four were caught; told: a second pair of headphones pulled out minutes after the first is held by no test.
   **Seen by two, nobody's yet**: `neue-host`'s `an_end_that_keeps_coming_is_told_of_at_the_third` falls once in a great while (two entries in one millisecond, by reading); of the test, for a person does not start the app twice in one.
   **The second tree's joins at 09ba532724** (r710a-sync), read with `git show --remerge-diff`: yes to every place settled by hand. Two tests fell and are told with what mends them: `neue-pages --test prep` (a field scrolled out of
   sight: the page is longer now) and `rest_law` (4 waits in `neue-profile/src/lib.rs`, not 5; the law sees no wait handed over by name). hunt/ai's 87652b8731 (B1664, no empty text sent back to Anthropic): yes.
   Then to 8bdc5d1d3a (r64b and r712 laid, the two falls mended): yes, with the tests of what they touch run. Not read by me: release-prep/security's commits brought over singly.
   **Storage, sync and backups on the second tree, 8bdc5d1d3a. Nothing was lost.** The plays of the morning again (a restore between two devices, both changing one deck, the folder gone and back, its blobs thrown away, a deck open in
   the builder, a copied data folder with both PCs in use, a month-old backup before and after sync): each ended as it did on the first tree. New:
   - **A file of every kind `docs/release/STORES.md` names, and every older shape in `fixtures/old/documents.json`, 108 in all**, sent by a desk to a phone and put back from its backup on a third device. Each came to the letter where
     the list says so and nowhere else. What is joined by what is in it (a guide's book and notes, the playbook, goals, proofs, reports, schedules) is not sent where it does not read, and goes in the backup as it is.
   - **Settings, webs, Prep and the tablet's settings with words of a newer app in them** (B1531): backed up, synced, and put back on the same device, the words are still there. Put back on another device they are in the tablet's
     settings alone, for this version writes the other three as it reads them. It matters only to somebody who goes from a newer version to an older one and to another computer at once; Kotlin does the same.
   - My play changed no web by hand on such a device: its window had read its webs before. `what_a_newer_app_left_here_stops_no_sync_and_stays` asks that.
   **kai's week, the two check files** (boxes 10 to 15): the lead's e02d8ff016 and a4407f2086 (box 10 takes its earlier copy and both files away first, box 11 its program): yes, by reading; Windows runs the boxes. rel-installs' reader of the
   two files, 4d45162f47: **not yet**. It says yes to a copy that broke off halfway, as both checks of 1.90.3 do: it is to tell how many files were counted, and its rows are to say boxes 10, 13 and 14.
   rel-installs' mended reader, 46ea8f0535: **yes** (its own test, my probes, and 32 made-up files each in a place of its own). Its boxes on a Windows PC were not run by me.
   r67c's laying, 4cdaa906c7: **yes**, the join alone. hunt/platform's c2bcde99c2, fd17e76834, dc54883a62, 6cf99a1086, and its sync's merge as laid (f8f4f26986, 687c16e83c, 7a16cca973; last of all,
   once no Kotlin app syncs): **yes**. Its plays against the older engines are its own, not run by me.
   r62-book's 2bd7c78c5b, c54b3cc865, ac8d22aa03 and 2d63ac228e: **yes**. One gap in the last, no worse than before it: an Undo puts a chapter or a block back without what a newer app wrote in
   it, though the version before has it ([a test that falls](review-a-undo-whole.patch), on 5c23f4f70c).
   r67b-apps' 78ea9dfd5a, 46bf2b3a20 and 4c827c7cd8 (tests alone) and hunt/pages' 0c0936cb26: **yes**.
   The mends of B1675, B1676, B1678 (21e0f72bb1, 46df49b1e0) and B1697 (bc0601b18a): **yes**.
   **Next**: a stranger's trial of the pages after the switch, a tool of Ai's that changes something, by a helper that knows the repository alone: `/home/user/neue`, begun 09:57 UTC on 1 January, its diary beside it.

**The second tree (44ff01bbbd) against 1.90.3 as one difference, the stores' half.** What two series do together, each missed by reading one alone:

1. `neue-store/src/backup.rs`, `write_with`: where the disk refused the window's newer webs or Prep and the row holds a newer app's words, the backup holds the **old** ones. B1531 made
   such a row one that is saved over; the backup still takes it as one that is not. Mend: the window's, with the newer app's words kept as a save keeps them; as it is stored only where it does not read.
2. The same file, `with_now`: a restore keeps the person's no to a question and a goal, and puts Ai's rules back whole: one the person turned off since refuses again. Mend: `rule::merge(None, now, was)` there too.
   Both have a test in [the patch](review-a-two-stores.patch) (`git am` will not take it, `git apply` does, on 732f1b1b2f): they fall, and with a trial mend all 108 of neue-store's pass. The mend is not in it.
3. `duel/cover.json` is not in `neue-store/tests/stores.txt`, so not in `STORES.md` either. It stays home here; an app before this one, put back, would send it. One switch, harmless.
4. `deck_learning::carried`: a copied deck takes its guide and rules and not `ai/remembered/guides/<deck>.json`, so what Ai wrote by itself in the copy is not marked as its own.
5. Back on 1.90.3 a chapter of a swarm that waits is refused by its gates, which is final: on the newer app again it is written anew. Read, not run.

Numbers from the lead: 1 is B1675, 2 B1676, 3 B1677, 4 B1678; 5 stands in `updates-plan.md`.

The pages' half:

6. `neue-pages/src/pages/siding/steps.rs`, `step` (B1697, with r713): Ctrl Z and Ctrl Shift Z on Siding change a plan without `tray::siding::by_hand`, which a card marked by hand calls. What Ai asked over the plan that is
   gone goes on waiting, and its yes can only fail; nothing is lost. [A test that falls](review-a-siding-undo.patch), on 732f1b1b2f. By reading, the same of an opponent taken away (`mod.rs`, the
   `keep` of `plans.remove`). One place would do for all: `save`, for each plan that is another than before.

Held up: what is private of Ai's and which backup holds it; a campaign's amount a day, in a backup; a run beside the panel under a sync; the nights as a deck is deleted, Ai is turned off or all is forgotten; a log of both times;
a way back stopped in the middle; the site's place changed while a guide is up. Read since, and held: the Lounge's rooms as they are kept, the updates' clearing away, the pictures asked for again, the worlds' and the duel's first look, Ai's marks in its memory.
The phone's messages (`neue-core`'s and `neue-ai`'s `remote`, `neue-pages`' panel, `neue-android`) and what is read aloud: read, and held. To know: `remote_feed::encode` sends fewer of everything where the
tray is very full, and only the tray says that more wait; and `ai/aloud.rs` says a question of Ai's without "What I heard" and without its cards' names.
Not read: what only draws, and the duel.
10. **Never run by me**: the parity lanes whole, Windows, a Mac, Android, a phone, and Kotlin 1.3.9 reading a text B1531 wrote.

## As it stood on 31 December, 12:45 UTC

**Yes**, each told to its builder and the lead:

- On the line, for the base before the week: a7c344a767, 146b0aa990, c1706216f7, 6df38011d1 (B1458), ea500abaa7 (B1459), 2029ab43cf (B1472, with its line of f1c8d71e8e),
  7f4d194898 (B1500), 9b72892fbe (the Android walk's camera question), 6b1220836f (the lane `backup-paths`; its reasons are narrowed by r67c's `backup-paths.patch` of 4c43f6bfaf, yes too).
- usability/practice: 411082aa2b, 12042b57eb, 4a87f724fe with 7c330afc7b, d5389b0fa9 (alone), 381f167b4c, 73db8f366c, 055025a56b with 097e10c7e4. The rest of that branch is
  reviewer C's.
- hunt/pages to 9657302655, but `7ad73a1464`. r72a-decks: 9a7809d7ff, 6712a28ed5, d585e54068 with 43035c87ba (B1462), 5500022a03.
- **r62-book, all of it to 612670db45**, its midnight tests among it: 35d8c651f0 and 16d518f0d6 mend what 9ba75f5836 and 56d2c2fd76 waited for, and each goes with its own.
- r710a-sync's joined tree, 97da9ae1c4..4947e8ab3e, f25aa1637c..f6ab07d837 and e2f034f426..e4f7477cfc: every clash, and its own commits. 133 has rel-security's yes. B477 and
  `carries_a_report` must come in one commit; 46c7f88325 (the night's report) yes, with three small things asked for after it. Run by me: at 4947e8ab3e neue-core,
  neue-ai, neue-store, neue-net; at f6ab07d837 neue-operator, neue-app and neue-pages' `ai_` files without the pictures. At 1ab7236e2a neue-ai whole, `crews_law` and `answers`.
  All green but `ai_skills`, which falls once in ten: its `read` waits for the skill's text and not for its versions.
  What fell at 1ab7236e2a, two tests, is mended, and passes at e4f7477cfc.

- **hunt/platform's merge of a sync: yes to join, last, once no Kotlin app syncs**: 303348e1b2, 8466ba9642, 2631037241, 94851d6786, 140b4104af, 3e8019f9f6. It begins only when every device's newest
  list says it knows it; until then all is as today. Seven mistakes planted in it, all caught; neue-pages' 144 sync tests green. Kotlin's own engine was never a device of a mixed play.
  The store's tests: 9777c4fb1d, c4e1549d16, e3df65cbf6, 164d8fe18e, 9e2d35ede1. B1475, B1476 and neue-net's tests are reviewer B's.

**With a builder**: nothing.

**Never run by me on these**: clippy, the parity lanes whole, Windows, a Mac, Android, a phone.

## As it stood on 31 December, 01:20 UTC (what is built early, `docs/harness/EARLY.md`)

- **All I was sent is read, and has my yes**; the commits are in that page's table. Nothing waited.
- **hunt/duel** 131; **r62-book** the referee's patches, 128 and the owner's goal (3a80bebb70: after 127, without 774a33a85b); **usability** the
  redesigns, 113 and 118 (not the 147 pictures nor the guides' words).
- **hunt/pages** to `b7f3db093a`, but for `7ad73a1464`, which the lead does not take. LATER 39 is two runs of three commits; each run joins whole.
- **To mind at the join**: 128 and the small faults in `neue-ai/src/swarm`; 113 and the small faults in `backups.rs`.
- **For that release's notes**: Ai's spend reads higher once stopped calls count, though nothing costs more.
- **Never run by me on these**: clippy, the parity lanes whole, Windows, a Mac, Android, a phone. The builders ran the first two.
- **Next, in this order**: each clash on r710a-sync's joined tree; r62-book (17, 23, 8, then 22 and 19); hunt/platform (its tests, then the
  design of a sync's merge before any code); what usability draws anew; hunt/pages' last departure.
- **How**: a second worktree with a build folder of its own; mistakes planted one at a time by a script that puts the file back whatever
  happens; never committed. A yes goes to the lead by its commits, a fault to its builder.

## Friday, from 11:00 UTC

- **B1710**, 74a000201f: **not yet**. hunt/platform found what I missed: two forced ends in a row bring the fault back. My yes is taken back. Run there: neue-core `sync_apart` 24, neue-pages `sync::` 152. With nothing said ahead two
  of its tests fall. With the letter-by-letter look in `taken::stands` taken out none did, though an older file would then go over a newer one:
  [`review-a-b1710.patch`](review-a-b1710.patch) adds the test that falls (every cut of a sync, with what is here left as it was).
- **The second tree**, 655020c17b, 437e493922, fbf5a3aeca: yes. `log_law` was red on the first and is mended in the second.
- **The stranger's trial**: [`review-a-stranger.md`](review-a-stranger.md).
- **B1710**: [`review-a-b1710.patch`](review-a-b1710.patch) on 4dcdda82f1 mends the two ends in a row by one line, and holds two tests. 06c8e57015 is **B1765**; the lead has read 204b0039ae.
- **Next**: hunt/pages B1745 to B1747, r78a B1734 and B1735, r72a-decks B1748 and B1749, r713 B1750; then the roads of unsaved work, as one difference.
- Yes by reading only: r62-book 61a19d9b81 and 0c4365d2c1, r67b-apps 3d596d813f, df4825a6d7 and d976adfe8f (B1701), r72a-decks' patch for
  B1677, 959c6e9d08 and 54beadb37c, and the places settled by hand on the second tree at 7a5a5203c5.
- Never run by me: the whole parity, Windows, a Mac, an Android device, a phone.
- **For the next round, mine**, both on 781d720f37 and reachable from this branch: **06c8e57015**, an agent asked for while the log of the first is being begun is no more told that
  its swarm is over (wants a number; hunt/ai has read it); **204b0039ae**, `NEUE_ANSWERS_WRITE=1 cargo test -p neue-runs crews_played` writes `fixtures/crews/played.json` (nobody has read it).
- **Yes since**: r67b-apps caf4288663 (B1717, by reading), cfa57b0990, 1ccb63e1cb with a969426bec (B1724); r72a-decks 95e52bc0ea (B1720), 5e70db292e, 47b39d7480,
  fa18dfbd25, and its `the-pages-after-a-stranger.patch`.
- **For the next round, mine too**: the commit "Draw what a deck that is not saved goes through", on 98f22b41a5. Its long one wants a line in the nightly lot:
  `cargo test --release --locked -p neue-pages --lib nowhere_unseen_for_long -- --ignored --nocapture`.
- **Yes since**: B1747 for a 1.90.4 (fb1ebe9028, 3d6f92fd9c, 27745b9bfe), B1745, B1746, B1734, B1735, B1748, B1749, B1726, f439afef42, rel-installs' f0ba8e5008, and the form of B1787.
- **What a full disk or a refused write loses**, found by drawing steps: **B1810** (a played duel under the next one dealt) and **B1811** (an edit to a kept replay),
  with hunt/duel; a phone's deck that the library refused, with r78a. Nothing lost of the builder's deck or of Present's talks: both are tests now, 37d4ca10c6 and 5c3ad71452.
- **B1747 on the tree**: yes, whole, to 82b65de712.

## The second tree as one difference (b670a5dabc..d65cebbe03), what keeps things

Read: neue-store, neue-profile, neue-core's sync and backup, neue-pages' sync, backups, Prep, Present and the duel's and the Lounge's files, every file the tree keeps anew; of neue-host,
neue-app, neue-android, neue-net and neue-operator what starts, closes or writes. Not read line by line: what only draws, and Ai's half, which is reviewer B's.

- **Going back to 1.90.3 deletes nine of `ai/run/`'s new files** (it knows five of fourteen). By a test: the night reports this device wrote are then not shown and called unreadable, for good.
- **`day-stop.json` is unknown to 1.90.3**, which goes on with a campaign past the amount a day. By reading.
- **A restore that a crash cut off is not said at the start after it**: the crash's note takes its place. [`review-a-half-restored.patch`](review-a-half-restored.patch) has the test that falls
  and the one word that mends it; neue-pages' `backups::` 33 green with it.
- A deck deleted elsewhere leaves `ai/brain/<deck>/`, its checks and `taught.json` here, and by an older app the new synced files too. Nothing shows them.
- **1.90.3 and the second tree on one sync folder**, by [drawn steps](review-a-two-versions/README.md): 450 roads of two new and one 1.90.3, 300 of two 1.90.3 and one new, 160 of three new: nothing lost,
  and all hold the same at the end. Where a device changes its version on the way (about 590): nothing of the person's lost; of a file only the second tree knows that both sides changed unsent
  meanwhile, one side alone stays, since 1.90.3 cannot join the two.
- Clean: no field was added to settings, webs or Prep; replays, records and the duel in play read both ways.

## Friday, 15:00 to 16:30 UTC

- **Yes**: r67b-apps' five (B1752, B1751, B1776; nine mistakes planted, seven caught, two tests asked for) and 32a3a4e4ba (B1828); hunt/pages 6f8c413917 (B1855, with it B1794), ef8f4b0b42 (B1865),
  2db2c481aa (B1866, B1867), a5f5f85f8d, 06381ee3dd (B1825), 40c3a09342 (B1745); improve-a 2cfb499ecd (B1787); r78a 6053bba669 with d16cd79d27 (B1815), fcacd9fb69, 79fc44ba2d (B1759); hunt/platform's five small ones
  (B1760, B1761, B1763, 7830ec502b, f989ffff40); r713 80edaacaea with a05dd11b37 (B1750), by reading alone; r72a-decks' LATER 95.
- **Yes once mended, and mended**: B1810 (eebf4601bc; for 1.90.3's base d485315f3d with 8eaca7e60e), B1884 428ca758bc, B1885 c3c3bbb49e; B1869 with B1815 (f0eed20de4, 3f1437a660, af7027a88c,
  3a5a50b43c, which go together); B1851 (d18d742970, 03deca9eca, 4c9bffefb3); B1853 (d87fd7826b, aa8ba93827); 21f7ad10b5 (B1865's hole).
- **Yes** too: r78a 783f94974f (B1883); hunt/ai 1b43f4957a (B1788), b289082bbf with 2ac375a303 (B1798), f7803fe9bf with bc25d9124a (B1817), d2f60442ee, 8c87c7facd, their lanes not run by me.
- **Waits for its builder**: **B1856** (550af2fd4f): `duel.names` as the app writes it, and `ai.persona`, belong in `THE_APPS`; shown by a test.
- **To come**: B1835.
- Never run by me: the whole parity, Windows, a Mac, an Android device, a phone, a sync over WebDAV or Drive.
