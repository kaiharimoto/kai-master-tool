# Hunt: Android, storage and performance (`hunt/platform`)

- **Where this stands, 31 December** (the lead's ten lines; the last word is the newest commit of this branch):
  1. **Done, for after the switch, each with a reader's yes**: B1475 (`2137ec4a98` and `f50505dac6`), B1476 (`59e99c2cf4`, `8ac5e68b70`, `b092dac73d`) and B1502
     (`c3a99d4fd4`, whose own words say B1497). Reviewer B read them.
  2. **Done, tests alone**: mistakes planted in every file of `neue-store` (3,302), `neue-net` (2,933), `neue-runs` (937) and `neue-host` (1,222), and a test for
     each that mattered. Read by A (`neue-store`), B (`neue-net`, `8b3b980eb8`; `neue-runs`, `b31126b7a5`) and C (`neue-host`, `3cce4867be`). Then `neue-operator`
     (3,292; `2ef789125e`) and the operator's rules in `neue-core` (1,707: the lanes notice all that matter, so nothing was added). For the lead's next batch after
     the joined tree: `3cce4867be`, `2ef789125e`, and **B1517** (`3d55a9a312`, laid out in `2dd72ee43c`), read by release-prep/security.
  3. **Done, to join last of all**, once no Kotlin app syncs: the merge of a sync, with reviewer A's yes to its [design](#the-merge-of-a-sync-its-design) and to its
     commits: `303348e1b2`, `8466ba9642`, `2631037241`, `94851d6786`, `140b4104af`, `3e8019f9f6`, and its plays' tool, `c89ee71cf8`.
  4. **The two are kept apart** but for one line: `3cce4867be` also moves a comment over `peer_names` in `sync_engine.rs`. Joined before the merge, leave that line out.
  5. **What the merge does beside an app of before**: nothing else than today. The play that had to pass is passed: **Kotlin's own engine of 1.3.9** as a device, on
     the tablet, on the desk and the phone, everywhere, and updated in the middle; whole syncs and cut ones; 62,100 plays each. Each ends to the letter as it does
     with the older Rust app in Kotlin's place. (Older is from before B1475, which Kotlin does not have; with it, plays that are cut end otherwise.)
  6. **For kai, when it joins, and nothing before**: may a device whose files were put back from a backup, without what it had agreed, lose what cannot be told from
     its person taking it out? Recommended: yes, as today; Neue's own way back puts both back and loses nothing.
  7. **Not run**: anything of this on Windows or a Mac. **Told, and no fault of ours**: a device put back from the new app to 1.3.9 leaves its list as it was, with
     the word that it knows the merge, until it has something new to say. 49,680 plays of it lose no more than those put back to the older Rust app.
  8. **Seen, and left**: a Java runtime's own crash report is dated 1970 in the journal, in both apps, since its time is asked once the file is gone
     (`adopt_reports`, `adoptReports`). The Rust app hands in no place to look for one, so nothing of it is met there.
  9. **Done today for 1.90.3, each with a reader's yes**: B1555 (`20f9e5f8ac`), B1582 (`8676888f69`) and B1604 (`69cd3053e3`: a new microphone of the system ends no recording
     on Windows; not run there). **To join with the sync merge and no sooner**: B1586. What another device sent and does not read here (a deck, a web, settings, Prep) is not counted
     as come, nor said to be here; what is changed here meanwhile waits, as with Ai's files. What an app of before put on its shelf stands as it did.
     Planted mistakes since: `neue-script`, `neue-takes`, `neue-sound` and `neue-devices` are done, tests alone (`1b6a320473`, `d0b487e372`). The branch is laid on the
     joined tree (`3903b9609f`) since `1464f9183f`. The report's date in 8 is B1504, open in Kotlin alone.
  10. **Done**: `neue-ai` without its `swarm` and `crews` folders (reader B's yes to all of it, `c61c7665e6` the last), and `neue-android`'s Java (the table below). **B1637 and
     B1638 are mended**, for after the switch: run nowhere yet, the emulator's part is in `talks.py`. Then what 11 to 13 say.
     Where each stands is in the lead's list; a planted run leaves programs of Ai World's tests behind that never end: look for `python3 -I -u -c`.
  11. **1 January: laid on the joined tree `8a6c809e28`** (`a2b32ab17b`; reviewer A's yes to the laying), with `c2bcde99c2` after it, which B1647 needs: the law of a guest's page
      fell by `table_says`, and only `neue-lanes`' whole run shows it.
  12. **B1605 to B1608 are mended** (`8978815d1b`, `7466c0865f`, `d2183e29c3`, `f33d6b1d5a`, and `fd17e76834` with what reviewer A asked to have held). On no real device: headphones pulled out
      on Windows and Android, and another app that changes a Mac's microphone, want somebody's hand. A link dropped from a browser cannot be taken on a desk: winit hands on files alone (LATER 15).
  13. **The sync's merge is laid anew** on top of that, five commits from `Sync makes one of two edits…` on, still the last of all to join. Played against the engines of **1.90.3**
      (`b670a5dabc`) and of **Kotlin 1.3.9**, each on one device and both at once (`041`, `140`, `441`; 16,560 plays each) and 1.90.3 on one or two (62,100 each): to the letter as today. Where
      syncs are cut off they end otherwise than with 1.90.3 alone, by B1475 and not by the merge: the tree without the merge ends the same to the letter. 1.90.3 on two devices loses
      something in 7,632 of these plays, with the tree on one of them in 7,585, 10 of them plays that lost nothing of that before. With the merge everywhere: 5,247 for 8,665 (389 lose something they
      did not before, nearly all of a setting that every device may set), cut off 5,142 for 7,632.
      **Cut off beside Kotlin** too: with Kotlin on the tablet, alone and with 1.90.3 on the phone (`CUTS=1`, `040` and `041`, 16,560 plays each), the tree with the merge ends each to the
      letter as the tree without it. What the 5,247 are, kind by kind, is [below](#the-merge-of-a-sync-its-design), before *What is worse*.
  14. **B1673 is mended** (`dd0aaee042`, hunt/pages' yes). **The walk over the versions is green on Android 15** (run 53115967922, of `c6177c90a1`), the data folder's step with it; its
      finger took the app out of the recent apps there, so what the walk does where none can has not been seen to work.
  15. **B1672, Android's half, is mended**, for after the switch: a browser lets go of a picture's address and not of its bytes, and the app fetches it by the door that Ai's pages
      go through (public https alone, every redirect asked, 25 MB at the most; Kotlin also took plain `http`). A picture that stands in the address itself is read from it. What was let go
      of over a dialog, Ai's box or a card is for that alone: where another is there by the time it came, it says so and is put nowhere. Android's decoder reads what Skia does not, as
      at every other door. **Run on no device**: a finger in Chrome beside the app wants somebody's hand. A desk's half waits for winit (LATER 15).
- **What a person is told where Android says no** (1 January; read in the sources, tried on no device). No numbers yet: they are the lead's.

  | Android says | What happens | What is said | Enough? |
  |---|---|---|---|
  | No room for a picture brought to Ai's box | It waits in memory, and is written as the message goes: the message and the picture stay in the box | "The picture could not be kept: "ai/images/…" cannot be used: No space left on device" | Yes, though with a file's path in it |
  | No room for a card's own art | It is not kept, and the dialog stays | "That picture could not be saved." | **No**: not why, which `own_art::keep` lets go of. So in Kotlin, and on a desk |
  | No camera app opens for a photo, or the last photo cannot be cleared away | Nothing | Nothing; the log has it | **No** |
  | No picture from the clipboard (empty, or refused: Android gives the same nothing) | Nothing is pasted | "There is no picture on the clipboard." | Yes, where a picture was asked for |
  | No words from it, at Ctrl V of a keyboard at the tablet | Nothing is pasted | Nothing | Yes: as every text field does, and a desk's |
  | Words too many to copy (about a megabyte) | Nothing is copied | "It could not be copied: java.lang.RuntimeException: android.os.TransactionTooLargeException: …" | **No**: a program's words. Kotlin says nothing at all |
  | Notifications withdrawn while Ai works | The app is held alive all the same, and Ai goes on. That it answered, and a question from the desk, are told by no notification | Nothing, then or later: it was asked for once, and never again | **No**, for somebody who follows a desk. So in Kotlin |
  | The service that holds the app alive refused, or over its six hours of a day (Android 15) | Ai goes on for as long as Android lets the app be; it may end in the middle of an answer | Nothing; only the system's own log has it, and the app's has not | **No**. So in Kotlin |
  | The microphone taken by a call in the middle of a take | The take goes on in silence, and keeps where; the sound is back after. Where the call covers the app, the take ends and is kept | "The microphone is off, or another app has it: this part of the take has no sound."; "The app went out of sight, so … was stopped and kept" | Yes. Android 8 and 9 tell no app of it |
  | The same while Ai listens | The listening ends | By Android's number for it, most likely "The recogniser stopped (3)." | Half: a number for a reason |
  | The sync's folder taken away, or its grant | Nothing is synced, nothing is taken for deleted, and it is tried again | "The sync folder can no longer be read. Choose it again in Settings › Data & offline › Device sync.": over the page where the person pressed Sync, and else in Settings | Yes, where they look |
  | No room in that folder | The sync ends, and is tried again | "A file could not be saved in the sync folder: …" with the system's reason | Yes |
- **`neue-android`'s Java: a mistake in each file, and who would see it** (31 December). By reading, but for the three marked *run*: no emulator runs here. "Held" is a
  line in `tests/wiring.rs` or another test on Linux, "walk" is `walk.sh`, `walk-life.sh` is its second half.

  | File | The mistake | Who sees it |
  |---|---|---|
  | `StartActivity` | an end already told is told again (`>=` for `>`) | walk, at Continue: the builder would not open again |
  | `NeueActivity` | an answer goes to another ask; Back or Home is lost; a file is not cut before it is written | held; walk, `versions.py` |
  | `NeueActivity`, a photo | one the memory cannot hold ends the app | **nobody: found so, B1638**; held now |
  | `PreviewApplication`, `CrashReport` | a crash not written; somebody's words in the report | walk; `neue-host/tests/crash_report.rs` runs the Java |
  | `Tombstone`, `Whole` | 11 planted, *run*: 9 caught; left are the most frames of a report, and a fault's address said where there is none | their own checks. **`WholeCheck` runs in no workflow**: one line in `rust-android.yml`, beside `TombstoneCheck` |
  | `ScanActivity` | a camera refused is not told; Back is taken for a code | walk, `walk-life.sh`, `versions.py` |
  | `ScanActivity`, a split deck | a part read twice counts, or is lost as the phone turns | **nobody**: no walk holds a code before the camera |
  | `Codes` | one of several codes is lost | walk, by the picture of a split deck |
  | `Tilt` | the sensors stay on out of sight | walk; `day.py`'s minute at rest |
  | `Takes`, `TakeCamera`, `TakeMicrophone`, `TakeVideo` | a camera not let go of; a picture or sound that comes late; a video cut short | `takes.py`, by the video itself |
  | `TakeCamera` | a picture sheared or in wrong colours; the camera used by another app | **nobody**: `takes.py` sees that it moves, not what it shows |
  | `DeskFollow` | the service stays, or is not there while Ai works; no notification | walk, `walk-life.sh`, `versions.py` |
  | `Hearing`, listening | a refused microphone is not told | `walk-life.sh`; what is heard: **nobody** |
  | `Hearing`, reading | the second answer waits for a voice that never started | **nobody: found so, B1637**; held now, and asked in `talks.py` from now on |
  | `PhoneKeys` | a yes at the prompt signs nothing, or a no signs | `approves.py`, with a made-up desk (`examples/desk.rs`); its numbers are held |
  | `Keys` | a key kept by the old app is not read, or is said to be lost | `switch-android-keeps.sh` for the first; the second **nobody** |
  | `Places` | a shorter file keeps the end of a longer one; a folder read half | held, and `day_six.py`; the second **nobody** |
  | `DataFolderProvider` | a file's size, time or name in another's place | **nobody** until now: what may be read is held (`lent.rs`). `versions.py` asks for the rest from now on, as the system's Files does |
  | `GuideActivity` | the page may reach the network; its file stays behind | held; the second **nobody** |

  `approves.py` **passed on Android 15 and 16** (run 53058791549, of `6d2b6ae13c`; the job `approves` in `rust-android-day.yml`): yes by the finger and by the PIN is signed and
  taken, and a finger beside it, Back, five wrong fingers and a lock sign nothing. **B1645** (a Yes signed as a letter with sync off) is mended, for after the switch, and the
  walk holds it after a lock on both (run 53066363390, of `a6fb90862b`, green). **B1637** holds on Android 15 and 16
  (run 53089866986, of `c6558d64e3`, green): no voice, and both answers ask for one. The data folder's step in `versions.py` asked as the shell and was refused, as any program
  but the system's is (run 53089868621); it asks as the image's root since, and is **green** (run 53095724086). There the launcher's recent apps moved for no finger, as the time before; the walk asks Android itself then, and that **has not run since**.
  **B1647** (a recogniser on the device that lacks the language was never followed by the ordinary one; Kotlin's is not yet) is mended in `a6fb90862b`, and kai has said yes to it
  **with the line that says so** ("Your phone's speech service is listening. It may send what you say to its maker."), which stands wherever the ordinary one listens: the three
  commits (`a6fb90862b`, `dd98ea6bd6`, `c6558d64e3`) join together or not at all. Run on no device; no walk looks at the line, for an emulator's ordinary recogniser ends at once for want of a language too. Still nobody's: a split deck before the camera, what the camera's picture shows, half a folder.
- **29 December**: the wait of B1413 was tried by a plant on Linux, never committed: a path a file was put at in the last 20 ms refused up to twice.
  Without the wait 447 tests fell in the part that was run (`neue-ai`, `neue-app`, `neue-host`, `neue-operator`, half of `neue-pages`); with it none in
  those crates, `neue-store` and `neue-pages`' own. The rest of `neue-pages`' tests were not run with it. Then every place that reads was refused once a file,
  and what was written over after it was read: B1417 to B1423, mended in Rust. A test refuses a read with `DataRoot::refuse` and `refuse_after`; whether there
  is a file is asked of `DataRoot::is_none` alone (`none_law.rs`). Kotlin has B1420 and B1421 still.
- **Next**: B1381's mend in Rust alone, after 1.3.8.
- **28 December, evening**: B1374 is joined in both apps. **B1381 is next**, in Rust alone and after 1.3.8: `AiState::forgets` lets go of the
  waiting review, those under it and the notes a run began from. Kotlin and Rust put a backup back on a real small disk with nothing torn.
- **An hour at rest and an hour of use** (Linux, release build, private memory): Kotlin 1.3.7 327 and 758 MB, Rust of 24 December 34 and 69, `5dc23857d`
  47 and 88. No frame is drawn at rest. The first window takes 4.2, 0.23 and 0.26 s. `slow.sh` is within every bound. The program grew from 90 to
  119 MB, at least 16 of them the library that runs the Mapper's network.
- **Not settled**: in use the app's own data went between 50 and 60 MB over the hour and stood at 60 at its end. A run of several hours would say
  whether it grows. To be read when they run: `windows-letters`, and Kotlin's window on a Mac, which had no machine.
- **Done**: read `neue-store`, `neue-profile`, `neue-host`, `neue-net`, `neue-app`, `neue-android` and its Java. Rows B500 to
  B572 in [the bug list](../BUGS.md). Those mended have a test beside them (`neue-host/tests/faults.rs`, `neue-profile`,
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
- **Settings, Decks, Format and Siding on a finger's screens**: every control measured, scrolled to, on phones of 360 and 411 dp, one lying
  down, and a tablet both ways up, with ordinary letters and Android's largest (twice as big). Settings' every topic and Decks hold;
  Format (B81, B528) and Siding (B525, B529 to B531) do not. Everything on the four pages was then pressed at every size and what opened was
  measured: no dialog loses a control, but the menus and the tabs lose words with the largest letters (B532, B533). A siding plan's own menus and
  the dialogs that need a kept deck on Decks were opened later (below).
- **On this branch for a reader**, Kotlin and Rust in commits of their own: B525 to B533 and B81. Kotlin alone: B523, B621. Rust alone: B534.
- **The log's scrubber** (`neue-core/src/files/key_scrub.rs`, lane `key-scrub`) is ported from `e858d328a`, Kotlin's form after the release,
  and agrees with it on 984 cases of shaken lines. The release has the form before it (`114c9a20b`), ported in `af85ed9d0`.
- **When a Kotlin page is mended**, run `cargo test -p neue-lanes` too: its lists of pinned lines (`tests/*_pins.rs`) fail until they are put right.
- **Joined**: the lead took this branch whole at `8de056f3e`. What is after it is for the next batch.
- **Android's SDK and NDK are used here again** since kai accepted Google's licence (24 December, 04:22 UTC; no other licence is covered). B537's
  `AiWorkService.kt` and the walk's own code compile here; CI must still walk them.
- **After the join**: B536 to B540, Kotlin and Rust in commits of their own; the lead's branch is merged in here on 24 December. B537 is Android's alone: it
  compiles, and CI must walk it. B538 in Rust is r67b-apps' (`Ends` in `phone_remote.rs`).
- **rust-work/r67b-apps** (R6.7f's Android half) read: yes at `4d1926dff`. One of its tests flakes (two tests writing one list), told to its session.
- **The first-run gestures hint over the card viewer** is Kotlin's too: `Toasts` stand over `CardViewer` in `NeueApp.kt`. Left as it is.
- **R7.14** read from the platform's side: B541 to B543, mended, passed by critic A. The whole Rust suite but `neue-android` passes on the merged branch.
- **B540 and the phone's locks** passed by the security session; its three small things after that are mended in Kotlin, with tests for a line cut off
  half way and for a line let go of as it opens. `DeskFollow.java` at `8a3d4ac63` compiles against Android 36 on its own; the preview's whole APK does
  not build here (its certificate library's repository is refused, and there is no Android target for Rust), so lint is CI's.
- **Checked with the largest letters**: *Siding as*, *Choose for the field…* and the coverage's plans are reached whole on a phone either way up; no
  dialog on Decks with kept decks cuts anything but a long deck's own name. Nothing to mend.
- **The whole Kotlin suite** (785 tests) passes at `e2b844df7`.
- **The platform's loose ends before the switch** (the lead's five): a home with no `~/.local/share` (B163, the security session's own mend taken in);
  a limit on what another app hands over on Android (B544); the pictures held to 512 MB (B545); a held key's two ways of ending pinned by the
  shells' lines, and what they do was tested already; the search's copy of the card library is `rust-work/r62-book`'s, done there and not touched here.
- **rust-work/r712 on Android** (recording and rendering, `aff36f90c`): read and built, findings with its builder. The debug APK builds here without
  rustls-platform-verifier's Java part, whose repository is refused: such an APK proves the build, the permissions and the sizes, and reaches no network.
- **B544 in Kotlin** is mended for the patch after 1.3.3 (`platform/HandedFile.kt`); it compiles for Android and has not been tried on a device.
- **Next**: the lead's change to `NeueSmokeTest`'s notification prompt, to be read when its hash comes; then, once r712 and Ai's panel are on the base,
  how heavy the preview is on a slow tablet: start to first deck, frames at rest, memory after an hour of turning pages. Open here: B515, B546, B547.
- **Decided**: one app on one folder waits twenty seconds, as Kotlin's does (B24). A write that failed is tried again every
  ten seconds and said once. What is typed on a web is written a moment after the last key, as Prep's is.
- **For CI's emulator walk**: a mouse click on a pool card adds nothing (B507); a deck called "A/B" is shared (B505); the wheel over the pool
  and the deck (B508).
- **Open here**: B515 (a search off the window's thread).
- **The Kotlin patch** (B519, B156, B157, B505) is with reviewer B, a commit a mend.
- **What the memory guard waits for** (B548): a slice that brings a run, a recording or a download ends its line in `NOT_HERE`
  (`neue-host/tests/waits.rs`), which then asks for its line in `guard.rs` and how it is begun in `BEGUN`.
- **B549 to B551**: a phone lies down on Present; a library whose drive went and came back is opened again, and one changed elsewhere
  meanwhile is read and never written over; what came in a sync that is cut off is remembered. Tried by killing the app at random in
  80 syncs. The walk's take (`walk.sh` 20b) ran on a phone in
  run 51585046637: recorded, rendered and shared. Its two failures were the script's own (a default that is not written, a space in the
  video's name), mended and not run since.
- **The tests on a Mac** (B552 to B555; run 51563847025 failed 22 there): four were the app's own faults, the others asked for Linux's keys,
  its letters or a disk that copies by writing. With `cfg!(target_os = "macos")` in `neue-pages` made `true` for a run here, nothing of the
  keys is left. A Mac has yet to answer.
- **One release over another** (`.github/workflows/rust-update-walk.yml`, `tools/rewrite/update-walk.py`): two builds of the preview that differ in
  their version alone, put over each other by the app's own update, against a made-up GitHub on the same machine (`walk_pretends.py`, r68a's). Linux
  has been walked here. The road of Windows and the Macs was rehearsed here too, with the app made to install itself through `dpkg`, so the walk's own
  steps are tried; their installers and Android's are not, until the lead turns it on. Windows Installer's 3010
  ("installed, a restart is owed") is decided by the lead: in the Rust app's script it counts as installed and the log says that a restart is
  owed (`unattended::windows_owing`); Kotlin's stays as it was, and a pin says that the difference is meant. It proves the preview's installers, not the app's (`rust/packaging/app/`).
- **What a thread waits on** (B560, B561): Windows wakes no read when another thread shuts its socket, and a socket read with a time to be
  back by may not be used again there. So a line of ours is asked whether it has something to read (`neue-net/src/ends.rs`, `waits`) and
  read only then. `neue-pages/tests/duel_net.rs` takes that file and `table.rs` in by path: what they need, its crate needs too.
- **Windows signing out** (B562): asked of Windows' own log at the next start. Not tried on Windows.
- **The window's walk** (`window-walk.py`, `.ps1`): whole on Linux, here and in CI. On Windows its keys and its closing went, whenever it was the
  higher of the two, to a window that winit keeps for itself: visible to Windows, with no title and nothing in it, and what PowerShell's
  `MainWindowHandle` then names. The walk takes the window with a title since `49828c014`, in a debug build and a release build, and
  its first start is a stranger's: once with nothing reading the window and once read. The release build answered throughout. **To be read next:
  the run on that commit.** PowerShell itself runs in this container (its own release for Linux), which is enough to parse a script and compile its C#.
- **B54, B335, B336, B337, B547** are mended in both, Kotlin and Rust apart. B547 has two sides: a filter by name alone would turn deck files
  away, since most places give a file an address with no name in it, so there is a second by kind. What a server calls a deck file when it is
  downloaded is not known for every site: a kind that is on neither list, at an address with no name, is no longer offered the app.
- **B110 and B513** are mended in both, B30 and B42 were (by B108 and B544). **B566, B567**: found by the walks, Rust's alone. `neue-android` is linted
  for Android and its `wiring` tests run in this container.
- **B569, B571** (`432ca6ad2`, read by `r68a`) and **B572** (`11c644379` Kotlin, `ce449ce8e` Rust, read by `rel-security`) are mended. B572's rule is
  one function, `InboundPath.named(path, windows)` and `paths::named`, held by the lane `backup-paths`; what asks it takes the system as an
  argument, so a computer with Linux tests Windows'. A sync leaves such a file in the place, a restore counts it in its note, and a World refuses
  the name on every system. What a Python run writes by its own hand is not refused. Reviewer A builds the rest of a restore on it (B1001).
- **Runs read on 25 December**: the window walk 51785875330 and the update walk 51769543988 are whole on every system. What was red on
  an Intel Mac in 51769543936 was the tests' own. The 300-minute soak on
  Windows, 51769619448, passed: private memory 158 to 174 MB, no frame drawn in 132 minutes at rest.
- **B569 to the end** (`121a7ae45`, `eed1a606a` Kotlin; `5ac948987`, `b6246d70f`, `aa14a434b` Rust; read by `r76b`): for the release after 1.3.7.
  `tools/rewrite/kotlin-window.py` opens the real Kotlin app nine times: nothing kept, a place kept, a library another program holds, a screen
  that is gone, settings that are damaged. Whole here on Linux; the job `kotlin` of `rust-window-walk.yml` runs it on Windows and a Mac, and
  **is yet to be run there**.
- **One heavy check at a time**: Kotlin's `:neue` suite falls in its waits of 10 to 30 seconds when a Rust build runs beside it (6 of 1,196 did).
- **The Kotlin window on Windows** (run 51826494828): whole, nine starts of nine, each kept place back to the pixel. The arm64 Mac's job never got a
  machine from GitHub and was cancelled: **a Mac is yet to be walked**.
- **An account in other letters**: `windows-letters.yml` makes a Windows account called Zoë Müller and one called 日本 太郎, signs in to each
  (`as-somebody.ps1`), and has it use both apps by their real installers (`letters-walk.ps1`). **Yet to be run.** Until B730 is joined its part
  *app* is likely red on the Kotlin app's own scripts, which is that bug seen.
- **The pool where it has given way** (B575): `bringPool` / `bring_pool` is the one way it comes for what is asked of it, and `poolAway` / `pool_away` says
  whether it is out of sight. A new key that acts on the pool asks the second first. Both walks try it: the Windows one's screen is 1,024 wide, the
  Linux one has a step *narrow*. On this machine the Linux walk needs `python3.12` (its `gi` is built for that one).
- **Before a whole run of `neue-pages`** make room on the disk: its 90 test programs take some 20 GB, and with under 420 MB free the takes' and videos'
  tests fail by rights, since the app will not record then.
- **The close on a dead disk** (B576, B1181): `LastResort` / `last_resort.rs` begins with every way out and ends the process 3 seconds past the close's
  5, the windows put away first. Tried in both real apps on a loop-mounted disk frozen with `fsfreeze -f` just before the signal and before the cross:
  the window was gone after 8.1 s, where before it stood for good; on a disk that answers it takes under 0.2 s. On such a disk the kernel keeps the dead process
  itself until the disk is back, and its lock on the folder with it. Windows and a Mac are not tried. In Rust the trainer has 5 seconds more of its own.
- **Other languages in Kotlin** (B578, B579): play a whole suite in one with `-Duser.language=ar -Duser.country=EG -Duser.timezone=Africa/Cairo` as `jvmArgs`
  of the tests, by an init script. `:core` passes whole. In `:neue` two fixtures fail by the time zone alone, since their "today" is UTC's.
- **What a person writes in Arabic or Hebrew** (B578): Kotlin by `TextDirection.Content` in `NuType`'s styles and a slide's, Rust by
  `neue_kit::text::read_from_its_side`, each paragraph by its first letter that has a side. A new `TextStyle(` or `ParagraphStyle` for words
  of a person's own asks for the same. Not done: the reader's guide (its drawings are laid line by line, in the PDF and the page too).
- **The Rust app in Turkish and the like, by reading**: no case, number or date goes by the system's language, only the clock's zone does;
  what the system's programs are asked is read by numbers and names that no language changes (`tasklist`, `wevtutil`'s XML, `icacls` by SID).
  The scripts for a folder in other letters are B730 (r68a).
- **Between machines in different languages**: `AcrossLanguagesTest` (Kotlin) and `neue-store/tests/across.rs` hand each other backups through the folder
  `NEUE_ACROSS` names: Kotlin's test first, then Rust's, then Kotlin's again. Played whole on English, German, Egyptian, Turkish and Thai settings: the
  same `.ydkx` and `.ydkw` byte for byte, and every backup taken. The Linux walk of the Rust app is whole from a data folder "Işık İnci محمد" with
  `LANG=tr_TR.UTF-8`, but for the Korean input method: most likely since this
  machine has no Turkish locale installed, which X asks for one. Not tried on one that has.
- **The next free number** is B581; B570 was given back.
- **After a killed run of Kotlin's `:neue` tests** delete `app/neue/build/test-home`: what it left makes `ToolsFixtureTest` fail.
- **B107, B108, B116 and B509** are mended in both apps, in commits of their own, for the Kotlin release after the coming one. B108 took the error out
  of every signature that carried it, since reading a version cannot fail now. Kotlin's `:core` and `:neue` suites pass with them.
- **A study's lost picture** (B563): the browser was receiving it once more. Kotlin is mended the same way, in a commit of its own.
- **A data folder that is away**: the start is `release-prep/installs`' (`Began::Gone`); its return while the app is open is here (`Host::library_again`,
  which calls `start::came_back` before it opens a library no start has kept; a way back asked for waits for the next start).

## R6.7a reviewed, for `docs/rust/R6.md`

`rust-work/r64b-studying` holds at `916540cf2`. The builder's own record (`75fca0d9f`) stands, with these in it or put right:

- **16 lanes, 2,569 cases, 485 wrong ports, all caught** (474 in one build, 11 in builds of their own). The builder's record says
  548 wrong ports: that is the number of `ai-puzzles`' cases. By lane: `ai-cli` 82, `ai-library` 74, `ai-puzzles` 62, `ai-mcp` 49,
  `ai-eval` 36, `web-guard` 36, `ai-trust` 29, `ai-optimize` 20, `ai-eval-sets` 17, `field-words` 17, `ai-pictures` 16, `ai-trials`
  15, `ai-video` 13, `ai-advisor` 8, `ai-spend` 8 and `ai-writes` 3.
- **Read beside Kotlin**, without a fault: every file with logic in it. Not read line by line: the sets' long texts, the pictures'
  lists and the puzzles' 17 positions, which the lanes hold by their SHA-256.
- **Small mistakes**, 5,063 planted over a wider set of files than the builder's: 4,202 caught, 504 got through, 245 never reached,
  112 did not compile. Seven older lanes that use the same files were then asked and caught 252 of those left.
- **Six spots no lane asks about**: a wrapped look-alike met twice, a second save while one is being written, an MCP call with no
  id, how far a puzzle's combination reaches, whom the only-attacking player attacks with, and the optimization's words. The
  builder is adding the first three and leaves the others open. All six are asked since 24 December (R6, R6.7a).
- Android's clippy is clean on it, and `neue-lanes`' tests pass.

- **What a thumb feels on a phone** (26 December): nothing is over the Kotlin app's. One core, 1080 by 1920 at 2.625, 14,000 cards and 201 decks, drawn on the
  processor, in milliseconds; Rust with every picture opened, Kotlin's studio (`--perf=thumb`) with none. `slow.rs` measures them and `rust/budgets.json`
  holds them. For `docs/release/SLOW.md`'s table, whose words are the lead's:

  | | Rust | Kotlin, first | Kotlin, warm | Budget |
  | --- | --- | --- | --- | --- |
  | The pool under a finger, a move, 19 in 20 | 19 | 43 | 40 | 60 |
  | A card opened large, its wait for a second tap left out | 17 | 84 | 36 | 60 |
  | The slowest of the tabs' pages (Rust Decks, Kotlin Settings first and Decks warm) | 37 | 114 | 43 | 120 |
  | A deck opened from Decks (Rust with 40 pictures opened) | 67 | 92 | 66 | 200 |

- **The half hour's night on Android 14** (51892054149) is red by two lines, and both are the walk's: each look at the memory (`dumpsys meminfo`) makes the app
  collect, which are the wakings counted with the screen off (04:30:07, :31:07, :32:07, :33:07); and the look at 18 minutes fell on Chessy's takeover after the
  fifth answer (132 MB native, 72 again after it).
- **B578, round three, and B581** (critic A's must): the caret after an emoji of several signs or an accent typed apart stood at the line's start, in English too.
  It asks back sign by sign now, as Compose does, in a field, the guide's editors (the same field) and on a slide. The keys go by whole letters (`letters.rs`).
- **B1225** (r64b's, read at `79f8d10c0`, its six tests run here): yes. A deck cannot be without its version longer than Kotlin's, whose sweep runs beside the window too.
- **B1125** (hunt/pages `8a8a2f1d5` with `a4d58bf0a`, a second start brings the window up): yes. Its close took a file away before the deck was asked to be
  kept, which on a frozen disk hid that the drive was slow and that the deck was not kept; mended there and run again on the same disk.
- **Kotlin's window on the Mac runner** (51930312097) was red by the walk: between the menu bar and the Dock there are 684 points, the least window takes
  680 and the whole width, so macOS moves it up from 40 to 29 and calls it zoomed. The walk places it in the room there is, and says there that whether it
  is kept as maximised cannot be judged. With the Dock hidden (`rust-window-walk.yml`, the lead's) it would be judged in full. Whole on Linux; not run on a Mac.
- **Paused** (26 December, 17:55 UTC, the lead's word): nothing is half done and nothing runs. Go on only when the lead writes, after 28 December, 18:00 UTC.
- **Next**: Kotlin's window on a Mac, once the lead runs it with the Dock's step (`5a8c58a83`, never run); the second start's step on Windows (B1125);
  what the readers send back. The next free number here is B582.

## For `docs/IMPROVEMENTS.md`, for kai to choose

### Neue offered for a deck's file

- **What happens now**: a `.ydk` file double-clicked asks "How do you want to open this?", and Neue is not among the answers. Somebody who finds
  the program by hand gets the deck since B574; nobody is led there. Drop, Import and the phone's own opening work.
- **Change**: the installers of the Rust app register it for `.ydk` and `.ydkx`: on Windows as one of the programs offered ("Open with"), without
  taking the files from another that has them; on a Mac and Linux by their own lists of types. And a file opened while the app is open goes to
  the window there is, where a person is told today to drop it.
- **To build with it**: a Mac hands a file over by an event and not by a word after the program's name; Linux' `.desktop` file has no `%f` (reviewer B).
- **To know**: what an installer registers has a name that is kept for good. An uninstall takes it away again.
- **Size**: M. **Release**: the Rust app, before many people have it.

## 1 January, for the lead: what joins next, and the small things

**What Android refuses** (B1711 to B1716, `8d9a0f7bc7` to `9f7d4d1b9c`): read by hunt/pages and critic A, and waits for kai (TO-SHOW, row 18). On the second tree `NeueActivity` has
`POINTER = 43`, so a linked folder is 44 and the notices' page 45, in Java, in `asks.rs` and in the test that holds them together; the page is asked for by `Ask::NoticeLeave`, since
`Ask::Notices` is the licences'.

**The walks** (`0844ce8639`, `ee64996829`, `7519abd794`, `343ccd3220`): the day's walk writes at the end of an event's name and asks for the whole of it in its order. On the stand-in 14
rounds are green; with the End taken out it falls in rounds 9 to 14 and at the day's end.

**The small things nobody had**, each with a test that falls without it:

| | What a person met | Where |
| --- | --- | --- |
| B1760 | In a sync's folders a link, or a file with a second name elsewhere, stopped it for ever with "Another program may be holding it", or with "would leave the preview's data folder". It says now which file or folder stands there, and what to put in its place; nothing is changed, as before | `DataRoot::astray`, `sync/stores.rs::strayed`; `sync/tests/links.rs` |
| B1761 | On Windows a line for a log or a journal, a cut and a removal were refused where another program held the file for a moment. The opening is tried again as a read is, and never the writing, which would go in twice | `DataRoot::opened`; `a_file_that_is_anothers_just_now_is_written_to_once_it_is_let_go`, and one with a real held file for Windows, which has not been run here |
| B1762 | Where the cards' originals are on the disk, a card Chessy gave could stay blank in her drawer, and a card turned in the companion's gallery had no foil: both asked for the small picture, which nobody fetches then | `Faces::width`, `chessy/prints.rs`, `foil.rs` |
| B1763 | Where the update's window was put away as Android asked for its leave, a note said to press *Download again*, a button that was not on the screen | `updates::asks_leave` |

And without a number: one of our threads that asks Java something has its own name there, in a crash's report and in what Android says the app is at, and no more "Thread-6"
(`platform::attached`).

**Right as it is**: `lent.rs`'s true path, which is resolved on both sides and is walked on eight versions of Android; the ten seconds an export waits, which
`an_export_gives_up_on_a_picture_that_does_not_come` holds between eight and eleven; `set_aside`'s hundred, which has its test now and no change.

**The Android half, `b670a5dabc` to the second tree**, read as one difference, every Java file and `neue-android/src`: what runs on the wrong thread, what is held once the window is gone, what
a fold or a second density does. Nothing to mend. What was looked at closest: a listening begun anew on the phone's ordinary service after the window went (its number is 0 by then), a voice
that tells of its failure inside its own constructor, the fetching of a dropped address on a thread of its own, the pointer made anew for another density, and the service that ended by
its day's hours and begins again in sight.

## The merge of a sync: its design

For Reviewer A, before it is finished. B901, B1005, B1006, B1007, B1009, B904, B906 and [LATER](../LATER.md) 22 and 26.

**What was wrong.** Two edits of one file are made one against what both began from. The list of a version's ancestors does not say which was made of which,
so all that any shared ancestor held was taken for had by both, and which of two values was the later was told by the time of the whole document, a time a merge
gave it anew and a wrong clock gives wrong.

**What it does instead** (`sync/lineage.rs`, and the places that ask it):

1. A version says what it was made of. `guide.line` in a device's list: itself first, then its newest sixteen ancestors and any that a device still stands on, each
   with its content's short hash, who made it, when, and which others of the line it was made of. One left out is passed over, so what is told is never wrong,
   only shorter. Written for what is merged (settings, Prep, the webs, Ai's notes and the like, a guide), not for decks and other whole files.
2. What two edits began from is the newest version both were made of and nothing newer was. Where there are several, those are made one first, as two edits are,
   back to what they began from: Git's way. So one that put a thing back is heard (B901, B1006, B904), and a clock has no part in it.
3. Of a setting both changed, the later is the one set later: each value's time is that of the first version of its line to hold it, not that of a merge since
   (B1007). What this device sets now is later than all it said before, whatever its clock says (B1005).
4. A merge is just later than the newer of the two, no longer as new as the moment it was made (B1007). An edit is later than what it was made of (B1009).
5. What two devices hold alike by chance is not agreed as it stands where one of them had made something else between: it says so, once.
6. A device put back to an older copy of itself makes its own newer list one with what is here first, since its next list takes that one's place.
7. A joined file is in the store and written down as this device's before it is put here (B906), as a deletion is since B907.

**When it begins.** Beside one device that does not know lines, everything is done exactly as today. A device's list says that its app knows them (`lines`), and
the new way begins on the day every list in the store says so; one that says nothing, Kotlin's or an older Rust one, keeps it shut for all. Until then a device of ours
only writes the lines down, which an app of 1.3.9 passes over, so that the past is told on the day it is asked. A device that is put away for good and never updated
keeps it shut: its list has to be taken out of the store, and it is then as it is today, no worse.

The first form of this (`303348e1b2`) had no such gate. Beside an older engine it lost far less in all, and in 275, 176 or 74 plays something else. By kind (reviewer
A's first question): without a device put back always a setting, back at its old value, but for four of a deck and four of Ai's voice, one version of several not kept;
with one put back also a line of Ai's memory in 7 plays and a game of Prep's in 12. That is not a trade to make, so it is not made.

**Taken out since** (reviewer A's fifth point): a rule of its own that a device says no time twice. No test noticed it gone, and rightly: every version is made later than the
newest that any list holds, so it never had anything to add. Without it the plays end the same to the letter, and a spoilt time in somebody's list has one place
less to come in by. The same for a second: that a list without the lines of a version was given them again from another list. Whoever asks reads every list as it is, so
no play in six kinds of mixed and updated sets ended otherwise without it. Every file's versions are looked up in a table made once a sync (the fourth).

**What was played** (`tools/sync-clocks/mixed.sh`: two and three devices, every clock there is, the store going away at any request in half of the syncs where it is cut;
eight kinds, a setting that all may set and a guide's marks among them):

| | All as now | One or two as now, the others with this | All with this |
| --- | --- | --- | --- |
| Loses something, of 119,000 plays without a device put back | 6,013 | the same plays, to the letter | 0 |
| The same, cut off anywhere | 4,661 | the same, to the letter | 0 |

"To the letter": what every device holds at the end is the same file, compared for 55,200 plays each with the desk, the tablet, or both on the older engine, whole and cut
off. The older engine is the Rust one of `be93a77b00`. Kotlin's of 1.3.9 does the same: 32,200 whole plays of the two end alike to the letter (`play.sh`), and the lane `sync-engine` holds it: the gate shut, its 397 scripts pass again as they
stand, with Kotlin's own answers, and so do the five other lanes of sync (1,333 cases, none differs). So nothing has to be rewritten there.

Of 1,000 plays with one setting that every device sets, clocks agreeing, the last word is lost in 268, where it was 632: of two settings changed on one device and not
sent, only the time of the later is known.

**With a device put back to an older copy of itself**, every one with this, 1,800 plays a kind: a game is lost in 292 for 324, a line of Ai's in 293 for 327, a guide's mark in
291 for 306, a setting in 18 for 289, a switch in 84 for 292. Nearly all are a backup's files put back without what had been agreed, which cannot be told from the
person taking out what came since. **Not nought**: in 3 of the plays a game and in 34 a mark is lost that was not before, each of them of that kind, and in 48 and 50 a game
or a line that was taken out is back. Put back by the app's own way back, with what had been agreed, no game, line or mark is lost in any play.

**The days on which devices update**, each at its own step in the middle of the tangle, so that some make one what others made the old way. Of 5,100 plays a kind:

| All three update | Prep's games | Ai's memory | A setting | A switch | One that is not there | A guide's marks |
| --- | --- | --- | --- | --- | --- | --- |
| Lose something: as now, then with this | 0, 0 | 0, 0 | 585, 110 | 593, 183 | 678, 182 | 0, 0 |
| What was taken out is back: as now, then with this | 17, 19 | 5, 10 | | | | 650, 202 |

In 22, 34 and 7 of those plays a setting is at its old value that would not have been. It cannot be nought: two devices never learn in the same moment that both know. It is
once, on the day of the update, and only for what two of them changed unseen of each other then. A device that goes back to an older app shuts the gate again; of
its settings and switches some 120 of 15,300 plays then end otherwise than they would have.

**The 5,247 of 62,100 plays that still lose something, by kind** (1 January, on the joined tree; `WHY=1` has `mixed.rs` say it of each setting). The plays are made to tangle, and count what
no merge could save as well; with 1.90.3 on all devices they are 8,665.

| What is lost | Plays | Could it be saved? |
| --- | --- | --- |
| A setting that two devices changed unseen of each other, their clocks wrong | 3,042 | No: one of the two words has to go, and only a clock says which was later. In no play did a word go back behind one that its person had seen |
| The same with a device put back | 1,038 | No, the same |
| The same with clocks that agree | 77 | Only by keeping the time of each setting as it is set: of two changed on one device between two syncs, the time of the later alone is known |
| A game, a line of Ai's memory or a guide's mark, where a device's files were put back by hand and not what it had agreed (292, 293, 291) | 876 | No: it looks as if the person had taken them out. Neue's own way back puts both back, and loses none |
| A setting of one device alone, put back the same way | 48 | No, the same |
| A switch, after both were put back | 138 | No: read in one play, it was set and set back to the very word of the older copy before it synced, which leaves no trace. It happens to settings of two words alone, never to a number |
| An older version of a deck | 28 | It is not lost in the app: see below |

Devices whose clocks agree and of which none was put back meet the 77 alone.

**The 28 were the plays' own fault** (1 January). In each it is the put-back device's own edit, and no device holds it once that one is put back. Read in one: it was
a copy kept of a deck, which the plays left unsent until the next sync, and the device was put back in between. The app sends a copy in the sync that makes it (B1236). `mixed.rs` does so now, and 19 are left, every one where the library was put back and not what it had agreed.
The app cannot come to that either: the library carries a mark (`sync/memory.rs`), and one put back alone meets the store afresh. `mixed.rs` has those plays now ("put back afresh"):
of 900 each, no deck, no game of Prep's, no line of memory and no mark is lost. So nothing is to be built for decks, in Versions or beside it. The 292 games of the table are the
same case; its lines and marks are files, and are met so only where a person puts back the folder `ai/` by hand without the library.

**What a device put back alone does lose**, in those plays and in the app of today alike: a setting, or Ai's voice, that the person changes after the putting back and before the next
sync. It takes what is there, as a device that is new does, and says nothing. Settings are seen at once and set again. The voice is a text of the person's own, and could be put aside as any
other is, at the price of an aside for each file of its kind that the older copy has otherwise. The lead leaves it so.

**What is worse.** A device's list grows by some 70 bytes for each version of a line, from the first day. A merge may ask the store for more than one older content, and only
where two edits met unseen.

**LATER 22** is in it too, and is not behind the gate, since it touches this device alone: what changed here while its newer version was on its way waits for the next sync,
said in the sync's own line, and the rest goes on. Before, the whole sync ended there.

**An older app that starts between two writes** (reviewer A's last): `join` says what it is about to put here with what stood there (`was`), as a deletion does since B1285.
Kotlin's 1.3.9 reads that too and takes it back where what stood is there still. Only an app of before 1.3.9 would not, and one that was gone back to by hand.

**Where it stands**: built whole, with its tests: `sync_apart` with the five that waited for B901 and B906 and a small test for each rule, `sync_plays` (a few seeds of each play; that beside an app of
before all goes as before; that no list loses a thing while the devices are updated), `neue-pages`' sync tests. Clippy is clean over every target of the crates touched. **To join**: after a yes, once no Kotlin app syncs, though with the gate the day matters less. **Then**: the bug list's rows.
