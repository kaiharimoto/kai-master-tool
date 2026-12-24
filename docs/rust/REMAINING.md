# Rust rewrite: what is left, slice by slice

Written 2026-12-21, on `58032563`. [The staged plan](../perf/RUST-PLAN.md) has the stages and their proofs. This page
cuts what is left of R5, R6 and R7 into slices a single worker can finish, in the order they depend on each other. Each
slice is reviewed, checked against Kotlin and merged on its own ([R0](R0.md), "How a piece of Kotlin is ported"). A
slice's record goes in its stage's page, and its row here is ticked. What a worker is told is [on its own page](WORKERS.md).

## How much

Counted again on 2026-12-22, on `f098380c`, in lines of Kotlin with tests left out. A file counts as ported when a Rust
file names it, so a file ported without being named still counts as left.

| Module | Lines | Left | What is left |
| --- | ---: | ---: | --- |
| `:core` | 170,000 | 48,000, and 12,800 that are not to be ported | The slices of logic below |
| `:neue` | 125,400 | 100,900 | Every page but Builder, Decks, Siding, Format and Prep, and what runs behind them |
| `:table` | 18,100 | 14,500 | The duel's table and the Lounge's client |
| `:builder` | 2,800 | 1,400 | Mostly the shader seam and the updater |
| `:androidApp` | 1,600 | 500 | The updater and Ai's background work |
| `:guest` | 800 | 500 | The Lounge's page in a browser |

**Not to be ported, 12,800 lines of `:core`.** Nothing the app runs reaches them, followed from every file of the other
modules by the names each file declares.

- The classic play stage's: `core/render`, `core/scene`, `core/mat`, `core/tune`, `core/board`, the hand, pile and
  breakdown layouts beside them, and `core/egg`. Duel was built without them. What the stored settings keep of them
  was ported in R2, so nothing kai saved is lost.
- `ReaderGuideSample`, `BookSample`, `EffectsPlan`, `TeachBack`, `DuelCoverage`, `FrameProbe`, `RestSettle` and
  Shootout's simulated judges. Only tests use them.

## R5, Android

Closed on 2026-12-22, on `0c2387f5` ([its exit](R5.md#exit)).

| | Slice | Needs |
| --- | --- | --- |
| ☑ | R5.1 The builder on Android | |
| ☑ | R5.2 The Java layer: crash reporter, scanning, documents and sharing, network | R5.1 |
| ☑ | R5.3 The Duel Companion, the launcher shortcut, tilt, orientation and standby, a `.ydk` opened from another app; crash reports that name their stack; lanes for `neue_pages::phone` | R5.2 |

## R6, Ai and the operator

| | Slice | Kotlin | Needs |
| --- | --- | --- | --- |
| ☑ | R6.1a The harness's core | `core/ai`: loop, wire, sessions, tiers, trace | |
| ☑ | R6.1b The catalogue, prompt, memory, evidence, providers and text | `core/ai` | R6.1a |
| ☑ | R6.2 The guide's book: its model, writer, references, notes, suggestions and reviews | `core/ai/report` | R6.1b |
| ☑ | R6.3 The guide's layout and its painters: pages, scroll, PDF, SVG and HTML | `core/ai/report/book`, `core/pdf` | R6.2 |
| ☑ | R6.4a What Ai learns: playbook, proposals, skills, rules, brain, code, predictions, feedback | `core/ai` | R6.1b |
| ☑ | R6.4b Studying: courses, exams, seminars, lab | `core/ai/course`, `exam`, `seminar`, `lab` | R6.1b |
| ☑ | R6.5a Crews, first what R6.4a and R6.4b left for each other (the brain's measure, the lab's half that reads the book) | `core/ai/crew`, `lab`, `brain` | R6.4a |
| ☑ | R6.5b Heavy Swarm and what the phone remote decides | `core/ai/swarm`, `remote` | R6.5a |
| ☑ | R6.6a The goldfish, the library of effects, and following a line on the engine | `core/duel/effects`, `mapper/LineFollow` | R6.4a |
| ☑ | R6.6b Ai at the table, matches and series, and the coach, with what a report counts from them (`ReportMeasures.of`) | `core/duel/ai`, `match`, `coach` | R6.6a, R7.3a |
| ☑ | [R6.7a](R6.md#r67a-the-rest-of-the-harnesss-logic) The rest of the harness's logic: Test scores' sets, the Library, the MCP server's core, the command-line apps' words, spend, pictures and web addresses | `core/ai/eval`, `library`, `mcp`, `cli`, `usage`, `vision`, `video`, `web`, `meta`, `advisor` | R6.5a |
| ☑ | [R6.8a](R6.md#r68a-the-operators-logic) The operator's logic: its door, lock, inbox, records, digest and the unattended scripts | `core/operator`, `core/perf`, `core/update`, `core/files`, `core/async` | R6.5a |
| ☑ | [R6.7b](R6.md#r67b-reaching-a-model) Reaching a model: keys, streamed requests, every provider, the command-line apps, the MCP server, and a conversation that runs | `neue/ai` | R6.7a |
| ☑ | [R6.7c](R6.md#r67c-ais-tools-answered) Every tool answered: `AiHost` and its groups, the tiers and asking first | `neue/ai` | R6.7b, and the holders of the pages below |
| ☑ | [R6.7d](R6.md#r67d-crews-schedules-sleep-and-heavy-swarm-running) Crews, schedules, Sleep and Heavy Swarm, running | `neue/ai/crew`, `swarm` | R6.7c |
| ☑ | [R6.7e](R6.md#r67e-courses-exams-the-lab-and-seminars-running) Courses, exams, the lab, Test scores' runs and seminars, running, with the browser a course is read in | `neue/ai/course`, `lab`, `neue/seminar`, `browser` | R6.7c |
| ☑ | [R6.7f](R6.md#r67f-the-phone-remote) The phone remote: its keys, its server and the mail | `neue/remote` | R6.7d |
| ☐ | R6.8b The operator: its server, its reach, its records, unattended updates | `neue/operator` | R6.7d, R6.8a |

**R6's proof** is `AiToolsTest`'s catalogue (R6.1b) and the operator's tests (R6.8b).

**Ai's tools still unanswered**, by who has each (`NOT_YET` in `neue-pages/tests/tools_law.rs` is the list itself):

| Tools | With |
| --- | --- |
| The Mapper's, the Effects' and training's (`mapper_*`, `deck_compare`, `deck_ratios`, `fx_*`, `train_*`, `eval_heldout`) | `rust-work/r67c`, built; joined with R7.5 |
| The course study's browser (`browser_*`, `course_frames`, `course_pictures`, `course_page_save`, `watch_video`) | `hunt/duel`, built; read next |
| `world_app` | `rust-work/r76b`, built; being read |
| `delegate`, `consult` | `rust-work/r76b`, after the crews |
| Present's (`present_state`, `present_edit`, `present_view`), and `match_request`, `match_results` | `rust-work/r67c`, built; being read |
| `duel_ladder`, `value_propose` | `rust-work/r713`, with Test scores' own work |
| Ai's own code (`code_propose`, `code_run`, `code_admit`, `code_apply`) | `rust-work/r62-book` |
| `tell_claude` | `rust-work/r68a`, with the operator |

## R7, the pages

First the logic of the pages, which needs no window and which Ai's tools answer through (R6.7). Each is held by lanes.

| | Slice | Kotlin | Needs |
| --- | --- | --- | --- |
| ☑ | R7.3a The duel's words: typed commands, notation, completion, preview, questions, help and speech | `core/duel/text`, `voice` | |
| ☑ | [R7.3b](R7.md#r73b-replays-two-players-and-the-lounges-rooms) The duel's records, replays, two players and the Lounge's rooms | `core/duel/record`, `replay`, `net`, `lounge` | R7.3a |
| ☑ | R7.4a Prep and Shootout: the event, drills, the ledger; the bench, the picker, teaching and versus | `core/prep`, `core/shootout` | |
| ☑ | [R7.6a](R7.md#r76a-the-worlds-logic) World: its boards, desk, maths and instruments | `core/world` | R6.6a, R7.4a |
| ☑ | [R7.8a](R7.md#r78a-ais-face-chessy-and-the-sounds-without-their-drawing) Ai's face and Chessy: the rigs, the moods, petting, the toys, the gifts, the takeover and every sound made in code | `core/ai/avatar`, `chessy`, `core/audio` | R6.1b |
| ☑ | [R7.10a](R7.md#r710a-sync-your-site-and-the-mappers-training) Sync, Your site and the Mapper's training | `core/sync`, `core/site`, `core/duel/mapper/train` | R6.4a, R6.6a |
| ☑ | R7.7a Present: presentations, their stage, edits, modules and takes | `core/present` | |
| ☑ | [R7.7c](R7.md#r77c-deck-profiles-from-the-guide-and-the-guides-reading-order) Pull request 24, deck profiles built from the guide: its Kotlin taken into the reference, its logic ported. Its pages go with R7.7b | `core/present`, `core/sync` | R7.7a, R7.10a |

Then the pages.

| | Slice | Kotlin | Needs |
| --- | --- | --- | --- |
| ☑ | R7.1a The frame every page stands in: the rail and bars, turning to a page, dialogs, menus, the palette, help, the three looks with High contrast | `neue/shell`, `NeueApp`, `NeueKeys`, `NeuePalette`, `core/look` | |
| ☑ | [R7.1b](R7.md#r71b-settings-the-setup-backups-and-the-desks-window) Settings, setup steps, backups, immersive mode, notes and the crash screen on the desk | `neue/pages`, `start`, `backup` | R7.1a |
| ☑ | R7.2a Decks, with versions, History, own art, pictures and QR codes | `neue/pages`, `shot`, `art`, `qr` | R7.1a |
| ☑ | [R7.2b](R7.md#r72b-format-siding-and-the-rules) Format, Siding, the rules in force and banlists by date. Hides a web's decks from Decks | `neue/pages`, `web`, `core/cards` | R7.2a |
| ☑ | [R7.3c](R7.md#r73c-the-duels-table) The duel's table: a duel alone and at one screen for two, by mouse, keys, typing and finger, its log, its look | `:table`, `neue/duel`, `core/layout` | R7.1a, R7.3a |
| ☑ | [R7.3d](R7.md#r73d-the-spotlight-the-dice-the-shortcut-window-and-combos) The Shortcut window, the Spotlight, dice and coins, spoken commands and combos | `:table`, `neue/duel` | R7.3c |
| ☑ | [R7.3e](R7.md#r73e-replays-records-the-review-two-devices-and-the-search-at-the-table) Replays, records, review, solving a turn, a duel on two devices, and the app's own search at the table. The ladder's runs are R7.8's and series R7.5's | `:table`, `neue/duel` | R7.3b, R7.3c |
| ☐ | R7.3f Ai at the table and Ai against Ai, watched, with the series between two versions of a deck | `neue/duel` | R6.7c, R7.3d, R7.3e |
| ☑ | [R7.4b](R7.md#r74b-preps-page-and-the-event-a-web-is-played-at) Prep, with Format's event view and the field's cache | `neue/prep`, `pages` | R7.2b, R7.4a |
| ☑ | [R7.4c](R7.md#r74c-shootouts-page) Shootout, with the games at each of a deck's versions | `neue/shootout` | R7.4b |
| ☑ | [R7.5](R7.md#r75-gameplay-mapper-the-effects-the-goldfish-and-the-training) Mapper, Effects and training; what Ai does there is R7.8's | `neue/mapper`, `effects` | R7.3c, R7.10a |
| ☑ | [R7.6b](R7.md#r76b-the-worlds-scripts-and-its-desktop) World: its scripts, its desktop, Files, Editor, Terminal and the boards | `neue/world`, `JsRuntime` | R7.1a, R7.6a |
| ☑ | [R7.6c](R7.md#r76c-the-worlds-own-programs-and-the-apps-ai-makes) World: Browser, Library, Thoughts, Instruments and the apps Ai makes | `neue/world` | R7.6b |
| ☑ | [R7.7b](R7.md#r77b-present) Present: its slides drawn, its page and editor, the show and what goes out of it, deck profiles included | `neue/present` | R7.1a, R7.7a, R7.7c |
| ☑ | [R7.7d](R7.md#r77d-recording-a-take) Recording: the camera, the microphone, takes and the video made from one | `neue/present/record`, `platform` | R7.7b |
| ☑ | [R7.8b](R7.md#r78b-ais-panel) Ai's panel: the conversation, its blocks and cards, the box, the context and the model's picker | `neue/ai` | R6.7b, R7.1a |
| ☑ | [R7.8d](R7.md#r78d-ais-setup-settings-memory-papers-and-test-scores) Ai's setup, settings, memory and papers | `neue/ai` | R7.8b |
| ☑ | [R7.8e](R7.md#r78e-ais-face-chessy-and-the-takeover-drawn) Ai's face and Chessy drawn, petting, the gifts and the takeover | `neue/ai/avatar`, `chessy` | R7.1a, R7.8a |
| ☑ | [R7.8c](R7.md#r78c-ais-last-windows) Fine Tuning, courses, seminars, crews, Heavy Swarm and Test scores on screen | `neue/ai`, `remote`, `seminar` | R6.7d, R6.7e, R6.7f, R7.8d |
| ☑ | R7.9a The guide's reader: notes, editing by hand, suggestions, the Review Center and exports | `neue/ai/reader` | R6.3, R7.1a |
| ☑ | [R7.10b](R7.md#r710b-sync-and-your-site-running) Sync and Your site, running: the places, the centre and their settings | `neue/sync`, `site` | R7.9a, R7.10a |
| ☑ | [R7.10d](R7.md#r710d-what-sync-left-out) What sync left out: Google Drive, *Review copies*, a guide's artwork and home page, Present's status | `neue/sync`, `ai/reader` | R7.10b |
| ☐ | R7.10c The Lounge, with its page in the browser | `neue/lounge`, `:guest` | R7.3b, R7.3e |
| ☑ | [R7.11](R7.md#r711-zen-the-foil-screen-readers-and-the-last-of-the-builder) Zen, screen readers, the builder's last pieces, its phone layout (its rows stand about 115 px higher than Kotlin's at 1080 × 2400), and what [R7.2a](R7.md#r72a-the-decks-page) left out | `neue/zen`, `builder` | R7.1a |
| ☑ | [R7.12](R7.md#r712-hearing-and-sounding) Hearing and sounding: the microphone, Whisper on the desk, Android's recogniser, reading aloud and the speaker | `neue/platform` | |
| ☑ | R7.13 The builder's search pop-out, card lists, sets of groups, the groups in numbers, the deck that leans, and the phone's preview on the desk | `neue/builder` | R7.1a |
| ☑ | [R7.14](R7.md#r714-the-apps-own-health) The app's own health: the minute line, the report, frame times, resting, keeping awake and memory | `neue/platform`, `perf` | R7.1a |
| ☐ | R7.15 The last doors: what was shut between two pages until both were here, and a test of what is still said to be missing | `neue/builder`, `world`, `ai/reader` | R7.5, R7.6c, R7.7b, R7.9a |
| ☐ | R7.2c The library of every card's full-size picture, its download and its row in Settings, and a card shown full screen, turning with the hand | `neue/art/ArtLibrary`, `builder/Showcase` | R7.2a |
| ☐ | R7.8f Ai's face on the window: the bar, the panel, the box and each place Kotlin puts its mark; Chessy's ways in and her settings; the first setup's steps for Ai, the pictures, the World and the camera | `neue/ai/avatar`, `chessy`, `start` | R7.8e, R7.12 |
| ☐ | R7.8g Every button that begins a conversation of its own kind, and a change Ai proposes, applied | `neue/ai`, `reader`, `present`, `shootout` | R7.8b, the panel's run |
| ☐ | R7.8h Ai answering on a phone and a tablet, and at work out of sight ([brief](../harness/briefs/r78h.md)) | `neue/ai` (`androidMain`), `androidApp` | R7.8b, the panel's run |
| ☐ | R7.8i A course studied from its window: begun, paused, stopped, its exam, its review, its copy and its replays ([brief](../harness/briefs/r78i.md)) | `neue/ai/course` | R6.7e, R7.8b |
| ☐ | R7.8j The lab from its window, two books side by side, `desk_lab`, and a stale number worked out again (the same brief) | `neue/ai/lab` | R6.7e, R7.8b |

**What the app still says it has not got.** Counted on 24 December 2026 on `39a44602d`, and again on `2f3e2c70f`, from the app's own words ("is not in this
version yet"), so that nothing is left at the end that nobody was building. A slice that brings one takes its words away.

| What says so | With |
| --- | --- |
| Ai's face in the bar, the panel and the box, drawn since R7.8e and put nowhere; who answers, cat mode, the takeover and petting's sounds in Settings; the setup's steps for Ai and the World, the camera and offline art | R7.8f, `usability/practice` |
| High-resolution art, and a card's *Full screen* | R7.2c, `rust-work/r72a-decks` |
| Fine Tuning's lessons, writing the guide and a pass over it from the reader, updating it from a review, Shootout's interview, supervised and apprentice sessions, Ai's reading of the deck, judging the hands again, learning from a seminar | R7.8g, `improve/a`; applying a proposal, a drill's position and "what can you do?" are joined |
| The player's guide and the siding guide; Present built and restyled by Ai; writing a card's effect | R7.8g's other half, `rust-work/r67c` |
| A player's conversation in a match, a tool of a connected app | R7.3f |
| What Ai learned of its own deck, for a seat of Ai vs Ai: said nowhere in the app, but a series "without its brain" compares two equal seats until it is here | R7.15, once `rust-work/r78a` has joined |
| A course studied, its exam and its copy; a replay added | R7.8i, `rust-work/r76b` |
| Seminars recorded, learnt from and written out | `rust-work/r712` |
| The lab: two books side by side, a trial's chapter kept | R7.8j, `rust-work/r710a-sync` |
| "Start when you log in" | R6.8b with `rust-work/r68a` |
| The ladder's own section, and agents together against one | `rust-work/r713` |
| Any answer of Ai's on a phone or a tablet, Sleep there, and what else only the desk's window hands the app | R7.8h, `rust-work/r67b-apps` |
| The Lounge from the duel's menu and its setup; the setup's step for it | R7.10c |
| Speaking, talk mode, Speaking a command; the setup's steps for voice and seminars | `rust-work/r712` |
| The operator's door: its hostname, its test, its address | R6.8b |
| *Data folder* on Android, which wants the folder lent to the Files app | `rust-work/r712`'s builder |
| *Drawing* and *Memory at rest* | Kotlin's own machinery, with nothing here to choose. R8 takes the two rows away |

`neue-pages/tests/not_here_yet.rs` holds every one of them, by its file and its words. A slice that brings one takes its line out
there; one said anew needs a line there and an owner here. Empty, the app says it nowhere (R8's second step).

**R7's proof** is each page's tests and shots, as R3 proved the builder.

## R8, the switch

1. ☑ The speed pass on the engine and search ([R4](R4.md)). Whether to add the allocator it tried is still to be decided.
2. Every item each stage's page leaves "for later", closed or decided, and "not in this version yet" said nowhere in the app, which a
   test holds.
3. The copy check of the plan's §3 on a copy of kai's data, run by kai.
4. The installers, the APK under the app's own identity, and a way back to the Kotlin app.
5. kai's week with every page in use, and kai's devices for what an emulator cannot show ([R5](R5.md)).
6. The [bug list](BUGS.md), most serious first. kai asked to start on it as soon as the rewrite is done.
