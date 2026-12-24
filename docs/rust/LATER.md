# What was left for later, and where it stands

R8's second step ([REMAINING](REMAINING.md)) asks that each thing a stage's page left "for later" is closed or decided. This page
is that list, made on 24 December 2026 from [R1](R1.md) to [R8](R8.md), REMAINING, every note in `handoff/`, the newcomers' notes on
`usability/practice`, and a list of the Kotlin files no Rust file names. Each was looked up at `36217e16f` (`rust-work/r78a`). A
line that names a branch was looked up at that branch's newest commit of 17:50 UTC. Nothing here was run: **closed** means that the
code or its test is there, not that I saw it work. Faults have [their own list](BUGS.md), and only what no row there holds is here.

- **Week?** says whether kai's week could begin without it. "Yes, said" means yes, if kai is told first.
- Paths without a folder in front are under `rust/crates/`.

## Open: nobody has it, or nobody has said so

Most serious first. No branch I looked at holds any of these.

| | What | Said in | What it would take | Week? |
| --- | --- | --- | --- | --- |
| 1 | **A backup leaves a Heavy Swarm campaign out as it is restored**, "put back once R6 pauses a restored campaign". R6 has that since: `neue-ai/src/swarm/files.rs` `pause_restored`. Nobody joined the two: `neue-store/src/backup.rs:331` still sets it aside, on every branch. | R2, "Restored as Kotlin restores" | Small: write the record, call `pause_restored`, a test that nothing runs before *Go on* | No. The way back in the week is a backup |
| 2 | **Ai in a room of the Lounge**: its seat, its talk and the host's switch. R7.10c left it to R7.3f, and R7.3f joined without it. `neue-pages/src/lounge/lobby.rs` says it is not here, and so does *Ai at the tables* in Settings. Kotlin's `LoungeAiPlayers.kt` and `LoungeTableAi.kt` are named by no Rust file. | R7.10c, "Left for later" | Middling. The turn (`RoomAiTurn`) and Ai's player are ported; the join and its red team are not | Yes, said |
| 3 | **Nothing taps back on a phone or tablet.** Kotlin gives a small tap as a card is lifted, lands or snaps (`DeskFeel`, `Haptics`, `Feel.android.kt`). In Rust only the code scanner does. The notes own up to zen's alone. | `handoff/rust-work-r710a-sync.md`; the rest found here | Small: the table of events, one number to Java, a test. How it feels is kai's to say | Yes |
| 4 | **Reading a player's conversation** after a match of Ai against Ai. `neue-pages/src/pages/duel/match_bar.rs:158` says it is not here. REMAINING gives it to R7.10d and R7.3f, and both are done. | REMAINING, the table of words | Small: a page that shows a kept conversation, which the panel already draws | Yes, said |
| 5 | **A backup made by Rust, restored by Kotlin**, is tried by hand only. Nothing in `.github/` or `tools/` starts `BackupRoundTripTest` with one. CI's trial has Kotlin open Rust's folder, which is another thing. | R2, "What R2 leaves" | Small: `cargo xtask backup-out` in the trial, then that test | Run it once by hand first |
| 6 | **On a phone, a guide edited while the desk's campaign writes it.** Kotlin asks the desk's feed and refuses (`swarmWritesOnDesk`: five places of the reader, and Ai's `reader_guide`). Rust has the feed and never asks. On the desk itself both apps use the book's lock. | R7.8g, `handoff/improve-a.md` | Small: one question asked of the feed, by each edit and by the tool, and a test of each | Yes, if no campaign runs on day 5 |
| 7 | **Duels save on the window's own thread**, the whole log at each move: 11 ms at 1,000 entries (`neue-pages/src/pages/duel/duels.rs` `save`; B203's second half). R7.3c wanted it measured before R8. | R7.3c, "Differences" | Small to middling: written on a thread, the newest last, and owed as the app closes | Yes |
| 8 | **Searching the pool holds the window** for 45 to 58 ms (B515's second half), more on a phone. | `handoff/hunt-platform.md` | Middling: the search on a thread of its own | Yes |
| 9 | **The allocator**: mimalloc saved about a fifth of the engine's time. No decision is written. | R4, "For R8" | A decision. Mine would be to leave it out until after the switch: it is one more dependency under every byte, and the speed pass has already been made | Yes |
| 10 | **Whole crews played by both languages with equal logs.** `:neue`'s tests need no Android SDK any more, which was the reason given. | R6.7d; `handoff/rust-work-r64b-studying.md` | Middling: a fixture written by Kotlin, as `fixtures/study/` was | Yes |
| 11 | **The phone walk's own failure in Kotlin** (`aPhoneHeldUpright`, the switch to English text), never explained. The last Kotlin release needs that walk green. | R1; IMPROVEMENTS 87 | Unknown. Its next failing log says what the window held | Yes |
| 12 | *Drawing* and *Memory at rest* in Settings say they are not here, and have nothing to choose. R8 is to take the two rows away. | R7.1b; REMAINING | Minutes: `neue-pages/src/pages/settings/rows.rs:659-668` and its list | Yes |
| 13 | Windows does not tell the app that it is shutting down, so the next start may say the last one never closed, and the record of crashes counts one. | R7.14 | Small: a hidden window that hears the end of the session, tried on Windows | Yes, said, or the week's "no crash" row misleads |
| 14 | A card's banlist history reads every list's names again at each look (`neue-pages/src/rules.rs:109`). It was to be cached before the inspector showed one, and the inspector does. | R1; IMPROVEMENTS 86 | Small: Kotlin's memo, and a measure first | Yes |
| 15 | A picture dragged in from a web browser as a link is not taken for a card's own art. Kotlin takes it (`Pictures.jvm.kt`). | R7.2a | Small on Windows and the Mac, if the window's library hands links on | Yes |
| 16 | A letter from the phone that was done, but whose answer could not be written, is not done again, and the phone hears nothing. | R6.7f | Small: the answer is owed, and tried again | Yes |
| 17 | Two or three fingers for undo and redo, in deep zen. | R7.11 | Small | Yes |
| 18 | A script of a World whose one step is long goes on after Stop until the engine looks again. Kotlin's too. | R7.6b | Large: the engine in a process of its own | Yes |
| 19 | The crash's trace cannot be picked out by dragging, nor most words that are no answer of Ai's. They are copied whole. | R7.1b; `handoff/rust-work-r710d.md` | Middling, in the kit | Yes |
| 20 | An amount in Present is not changed by dragging its number. | `handoff/rust-work-r712.md` | Small | Yes |
| 21 | Fast rejoining at a table of two devices: a friend who joins again while still seated is turned away once. | The newcomers' notes | Small: the seat's own token takes the old line's place | Yes |

**Tests that are owed**, none of which stops the week but perhaps the first:

- **Every shape an older version stored.** R2 shares out the 123 tests of `OldDataTest` among the stages, and some of their pages say that
  theirs are held. No list ticks them off one by one. Since kai's folder holds such files, this one is worth an hour before the week.
- A stop during a summary and a slash command, by the names Kotlin's `AiQueueTest` has (`handoff/rust-work-r713.md`).
- The full disk that ends the four threads which fetch pictures (R7.2c). Tickets, kept sessions, a let-go phone's nonces, a pairing's
  place and a closed server, in the phone's remote (R6.7f).
- Three spots of Ai's puzzles: how far a combination reaches, whom an only-attacking player attacks, and the optimization's words
  (R6.7a). Its builder said that it would add the other three; I did not find by name whether it did.
- The logic of the builder that R3 lists without a lane. It is pinned (`neue-lanes/tests/builder_pins.rs`, `decks_pins.rs`) and
  held by pictures, not asked case by case. The same for `neue_pages::phone` (R5).
- Mistakes planted in review that nobody has read again: 865 in Ai's tools (R6.7c), some 816 in the Mapper's pages (R7.5) and those of
  R7.8c, where none was planted at all in the pages themselves.

## Being built

| What | Said in | Whose | Week? |
| --- | --- | --- | --- |
| Claude at the desk: operating, the tunnel, updates, *Keep Neue running*, *Start when you log in* | R6.8b | `rust-work/r68a` (`ff2cd5117`), written | No: R8's row 2 |
| `tell_claude`, and turns between Claude and Ai. **Not begun**: its note says a part of `neue-app` moves to a crate of its own first | R6.8b | `rust-work/r68a` | Yes, said |
| The ladder's section, `duel_ladder`, `value_propose`, the playbook's series, a crew against one | REMAINING | `rust-work/r713` (`5ecf23fdd`), written | Yes |
| Speaking, talk mode, a spoken command, seminars recorded, learnt from and written out; the Data folder on Android | R7.12, R7.8c, R7.1b | `rust-work/r712` (`b699ae275`), written | Yes, said |
| A course studied, its exam, copy and replays | R7.8c | `rust-work/r76b` (`e188300e2`), read by critic A | Yes, said |
| The lab from its window, two books side by side, and a stale number worked out again (`recheckGuide`). **To mind as it joins:** its note says nothing brings the guide into a conversation yet, and `neue-pages/src/tools/told.rs` does since, so that is where `recheck::read` belongs | R6.7e, R7.8c, `handoff/rust-work-r73f.md` | `rust-work/r710a-sync` (`f7cbf0ddb`), after a no and its mends | Yes |
| Present built and restyled by Ai, a card's effect written | R7.5, R7.7b, R7.8g | `rust-work/r67c` (`3a503f9c2`), written | Yes, said |
| A writing pass over the guide, Shootout's interview and sessions, the reading of the deck, the hands judged again | R7.4c, R7.9a, R7.8g | `improve/a` (`c9e30d0a6`); the pass and what Shootout asks are on the base | Yes, said |
| Ai's face in the bar, the panel and the log's head, its mark, Chessy's ways in and her rows in Settings, the setup's steps | R7.8b, `handoff/rust-work-r73f.md` | `usability/practice` (`da9f98fe1`), written | Yes, said |
| Ai answering on a phone and a tablet, Sleep there, work out of sight; Android's day picker | R7.8d, R7.2b | `rust-work/r67b-apps` (`6d10ee589`), written | Not day 5 without it, if Ai is to be tried there |
| The brain and the reader from the World's Library, one more copy on the same hands, a deck profile from the reader, an agent of Ai's own code, a key for a seat; the test that lists each "not in this version yet" (`not_here_yet.rs`) | R7.6c, R7.13, R7.9a | `review/c` (`d62ecf406`), written | Yes |
| The door to the real folder, the switch's identity and names, `REQUEST_INSTALL_PACKAGES`, the sign-in's address, the preview's wall in sync | R5, R7.10b, R7.10d, R8 | `release-prep/installs` (`175815423`) | No |
| The list of stores as the app is now, 7 and 6 rows left in place of 14 and 25, and the round trip of each | R2, R4, R8's step 2 | `rust-work/r62-book` (`8888591d1`) | No |
| A package's numbers in targets and presets (`neue-pages/src/tools/code.rs`) | Found here | `rust-work/r62-book`, whose copy says it no more | Yes |

When these are in, "not in this version yet" is left in the Lounge (2), a player's conversation (4), the two rows (12), and in the
fallbacks of a window with no model, which the app itself never shows.

## Decided

| What | Where |
| --- | --- |
| 12,800 lines of `:core` that nothing the app runs reaches: the old play stage, samples, probes, Shootout's simulated judges | REMAINING, "Not to be ported" |
| `EngineWarmup`, the class archive, the collector's care, `RestGiveBack`: Java's needs, and the program is compiled | `handoff/rust-work-r68a.md`, "What of Kotlin's care is not needed" |
| The search seat that reads the playbook stays off until a paired series passes it | R6.6b; CLAUDE.md, wave 1 |
| The classic app's settings are not tidied as they are read (`sanitised()`): only the format and the search of the text are written there | R2, "What R2 leaves" |
| Three-way drafting, the weekly exam and the brain's insights are off in Kotlin's release, so they are not here | R6.7d; `handoff/rust-work-r710a-sync.md` |
| The desk draws by the processor. Zen on a 4K screen without a graphics card stays slow for now | `docs/harness/DECISIONS.md` (B703) |
| 32-bit phones and Macs before 11 stay on Kotlin; 2.0.0 on both tracks; 30 days of way back | R8, D1 to D5 |
| Google Drive stands among the choices with no registration, and says so. The release's workflow stops without one | R7.10d; `.github/workflows/rust-release.yml:189` |
| Three of the reader's 71 pictures stay out, since they would name a printed card | `docs/harness/DECISIONS.md` |
| What a guest's page leaves out: Ai, zen, Shootout, takes, the original pictures | [LOUNGE-PAGE](LOUNGE-PAGE.md) |
| Settings' dialogs stand over the whole window; a replay is stepped, saved and dated as R7 says, stage by stage | R7, each "Differences from Kotlin" |
| The dimmed card at 0.354 and the zen picture `zen/drags`, each a hair from Kotlin's: listed, and may only shrink | R3; R7.11 |

## Closed

**The logic under the pages**

| What was left | What shows it |
| --- | --- |
| R1: `CardArt`, `Hsb`, `DeckVersions`, `DeckWeb`, `GoalCount`, the siding set, the search set and fuzzy names | `neue-core/src/model/card_art.rs`, `neue-core/src/model/hsb.rs`, `neue-core/src/deck/deck_versions.rs`, `neue-core/src/web/deck_web.rs`, `neue-core/src/hand/goal_count.rs`, `neue-core/src/siding/`, `neue-core/src/search/` |
| R1: `CardSetOdds`, `LensOdds`; `OpeningHand` is reached by nothing now | `neue-lanes/tests/tools_pins.rs:163`, `neue-core/src/deck/group_stats.rs` |
| R1, R2: the banlists fetched and kept; `HtmlText`, `Yugipedia` | `neue-pages/src/banlists.rs`, `neue-core/src/cards/banlist_store.rs`, `neue-core/src/ai/web/html_text.rs`, `neue-core/src/ai/rules/yugipedia.rs` |
| R4: `replay/`, `record/`, `text/`, `ai/`, `net/`, `lounge/`, `match/`, `coach/`, `voice/`, the dice's stage, `train/`, `TrainingExport` | their folders in `neue-core/src/duel/`, `neue-core/src/duel/dice/stage.rs`, `neue-core/src/duel/mapper/training_export.rs` |
| R4: `PlaybookOrder`, `LineHints`, `FieldProfile`, the library of effects | `neue-core/src/duel/search/playbook_order.rs`, `neue-core/src/ai/playbook/line_hints.rs`, `neue-core/src/ai/meta/field_profile.rs`, `neue-pages/src/effects/` |
| R4, R8's 2a: the ladder's, puzzles', Mapper's and suites' files read | puzzles, boards and suites: `neue-pages/src/mapper/`; the ladder's with `rust-work/r713` |
| R6.1b: `LatestWrites` | `neue-core/src/ai/latest_writes.rs` |
| R6.2: who may write a suggestion, held as a law | `neue-pages/tests/reader.rs:1512` |
| R6.7b, R6.7d: `delegate`, `consult`, the crew's and schedules' tools. `NOT_YET` in `tools_law.rs` names them because a bare window has no model | `neue-app/src/crew_tools.rs`, `neue-app/src/crews_tests.rs` |
| R6.7f: the crews behind the phone's remote; letters after a sync | `neue-ai/src/remote/on_desk.rs`, `neue-pages/src/sync/centre.rs` |
| R6.7a: `ai/video` took a key with no quotes | `neue-core/src/ai/video/gemini_video.rs:73` reads strictly |
| B452's Rust half, which the list says nothing of | `neue-ai/src/crews/asked.rs:306`, by reading |
| B454's Rust half | `neue-app/src/table_tests.rs:695` |
| B729's Rust half: a lesson that filled its room says so in a note | `neue-pages/src/ai/lessons.rs` `let_go`, by reading |

**The pages**

| What was left | What shows it |
| --- | --- |
| R3: lean, lifts, toasts, the focus mark, the viewer, touch, Material, phone, tablet, settings kept | `fixtures/parity/desk-lean.json`, `neue-pages/tests/` `viewer.rs`, `fingers.rs`, `ground.rs`, `phone.rs`, `tabbing.rs`, `settings.rs` |
| R3: a screen reader hears nothing | `neue-host/src/reader.rs`, `neue-host/tests/reader.rs` |
| R3: the pictures' folder had no limit | `neue-host/src/kept.rs`, `MOST`, 512 MB |
| R3: a deck changed just before the window closes | kept as it closes: `neue-app/src/main.rs:524` |
| R5: a `.ydkw` refused; a huge file read whole; a native crash with no trace; a crash's stack | `neue-host/src/system.rs:56`, `neue-android/src/limits.rs`, `neue-android/apk/src/main/java/rs/neue/preview/Tombstone.java`, `neue-android/build.rs` |
| R7.1a, R7.1b: zen, Tab, Ai's rows in the help, high-resolution art, Diagnostics | `neue-pages/src/zen.rs`, `neue-pages/tests/tabbing.rs`, `neue-pages/src/art_library.rs`, `neue-pages/src/diagnostics.rs` |
| R7.2a: the originals, names stamped in the foil, "Latest set", pictures on Android | `neue-pages/src/art_library.rs`, `fixtures/parity/name-ink.json`, `neue-pages/src/shot.rs:297`, `neue-android/src/asks.rs` |
| R7.2b, R7.4c: "They may bring in", *Play them out*, the siding guide's PDF | `neue-pages/src/pages/siding/theirs.rs`, `neue-pages/src/pages/siding/choice.rs`, `neue-pages/src/siding_guide.rs` |
| R7.3c to R7.3e: Ai at the table and against itself, `duel_opponent`, its watches | `neue-pages/src/pages/duel/at_table.rs`, `answering.rs` beside it, `neue-pages/src/tools/duel.rs:427`, `neue-app/src/table_tests.rs` |
| R7.4b: *Show the position* of a mistake; a proposal's Apply | R7.8g; `neue-pages/src/tools/edits.rs` |
| R7.7a: drawing, takes, the seams for the camera and FFmpeg, and FFmpeg in the installers | R7.7b, R7.7d; `rust/packaging/app/`, `.github/workflows/rust-release.yml:195` |
| R7.8b: words chosen and copied, pictures sent | `209245f20`, `dd5d304fe`; `neue-pages/tests/ai_pictures.rs` |
| R7.8d: Learn About You, Sleep, the questions of Test scores | `neue-pages/tests/ai_interview.rs`, `ai_sleep.rs` beside it, `neue-ai/tests/exams.rs` |
| R7.9a: its pictures not compared | `neue-pages/tests/reader_shots.rs`, 68 of 71 |
| R7.10b: Drive, *Review copies*, a guide's art and home page | R7.10d; `neue-pages/src/sync/art.rs`, `neue-pages/src/reader/recovered.rs` |
| R7.14: Android could not share the diagnostics | `neue-pages/src/diagnostics.rs:76`, `neue-android/src/asks.rs:226`; no device has done it |
| Newcomers: nothing kept for a new account on Linux; no word where there is no file chooser; Tab under the setup | `f5e0a25cf`; `neue-host/src/system.rs:387`; `neue-pages/tests/tabbing.rs` |

## What kai alone can do

None of these can be closed here. All but the last two are in R8's lists.

- **Before day 1**: both checks on a copy of the real folder (R2, R8), which need the next preview published. The new Android key, if
  kai takes it.
- **On the PC**: the graphics card and the 240 Hz screen, a real microphone, speaker and camera, a night left open with the memory flat,
  FFmpeg on Windows, *Keep Neue running* and an update by Claude.
- **On a phone and tablet**: a code read through the lens, the tilt, the usual keyboard, TalkBack, the Keystore and its prompt, how a real
  camera turns its picture and how fast a video is made, the Files app showing the Data folder.
- **With a real account**: each of Ai's providers and the plans' own apps (none was asked by a test), Google Drive, WebDAV, GitHub for the
  site, the Lounge through Cloudflare, a paid course, the 2 GB of pictures.
- **On a Mac, if there is one to try**: VoiceOver, the microphone's question, the picture of the installed app.
- **To decide**: signing (R8, D6), the day the way back closes and when a kept copy is deleted, whether a guide's own covers belong in a
  backup (R2: they are not in one, and neither app says so), and whether the first start must read every file (R8, row 22).
- **To feel**: the small taps of 3, once they are there.
