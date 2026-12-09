# Performance work: handoff (2026-12-08: the branch whole on main at checkpoint 3; §7 ends with what is open)

For the session that takes Part 2. Read `CLAUDE.md` whole and `docs/PERFORMANCE.md` first. Branch `claude/perf`; reports
go to the coordinating session (`session_01Sk61mSf6aes9jMAkfMz1bN`) with `send_message`. Never push `main`, tag or
dispatch a release. `docs/IMPROVEMENTS.md` is the coordinator's: send entries in reports.

## 1. What is done (checkpoint 1: shipped as neue-v1.2.19 / v1.4.95, see §5)

| what | where | held by |
|---|---|---|
| Ambient motion rests: one clock of the last input. Awake a minute; held by work or shows (`showsWork`) to 10 min; rest on focus lost; away when minimised or (Mac) locked or asleep | `table/…/kit/Ambient.kt`, `neue/…/perf/AppWork.kt`, `NeueEffects`, `NeueApp` (focus), `Main.kt` (minimised), `platform/SessionRest.kt` (Mac) | studio `restFps` = 0 on every budgeted page (`tools/budgets.json`) |
| Things that wait on Ambient | `AiAvatar`, `ChessyAvatar`, `Breathe` (kit/Parts), `GroupSlides`, `ChessyGlitchName` | the same |
| Speech is input | `AiVoice.kt` (Partial/Final), `DuelVoice.kt` (Final) | — |
| Chessy's mesh drawn without indices on the desk (`MeshFlat`): Skiko < 0.150 leaks 2 bytes an index per `drawVertices` | `neue/src/jvmMain/…/ai/chessy/ChessyMesh.jvm.kt` | `ChessyMeshLeakTest`: same pixels; 2,000 calls grow nothing against 84,288 KB for the indexed call |
| Minute line: process private and working set (Windows), resident (Linux, Mac), frames in the last minute, render API, page, live faces | `platform/ProcessMemory.kt`, `platform/WindowFrames.kt` (wraps each `SkiaLayer.renderDelegate`), `DiagnosticSystem.jvm.kt`, `perf/LiveFaces.kt` | — (`desk_status` calls the same `memory()`) |
| `jdk.management` in the packaged runtime (private bytes on Windows; the computer's free memory had been missing) | `neue/build.gradle.kts` `modules(…)` | — |
| Renderer choice `NeuePreferences.renderer` (auto, direct3d, opengl, software), device-only, Ai-internal, set as `skiko.renderApi` before the first window; Settings › Diagnostics › Drawing | `core/…/prefs/Renderer.kt`, `Main.kt`, `SettingsPage.kt` | `RendererTest`, `OldDataTest` |
| WindowGrab lets the window's layers go after a grab | `neue/src/jvmMain/…/operator/WindowGrab.kt` | — |
| Memory guard: warn max(4 GB, 25 % RAM); idle restart max(8 GB, 50 %); ceiling 75 % of the commit limit, or the restart line with < 3 GB commit free; at most 2 restarts in 6 h; "rising" line; a recovery copy of an unsaved deck at the ceiling | `core/…/perf/MemoryGuard.kt` (pure), `neue/…/perf/MemoryGuardRunner.kt` (desk only) | `MemoryGuardTest` |
| One list of what a restart would cut short (the guard, `desk_restart`, `desk_update`) | `perf/AppWork.restartBlockers` (`OperatorUnattended.busy()` returns it) | — |
| Guard journal entries (kind `guard`) are never counted as crashes | `CrashJournal.crashes`, used by `CrashJournalWriter.atLaunch`, `OperatorUnattended.atLaunch`, `Main.crashLoopTrace` | `GuardEntriesTest` |
| Studio rest measure and waiter names | `studio/…/NeueStudio.kt` (`--measure`: `awakeFps`, `restFps`, `askers`), `studio/…/FrameAskers.kt` | `tools/budgets.py` |
| Windows soak | `.github/workflows/memory-soak.yml`, called by `build-app.yml` dispatched with input `soak` (JSON runs); `tools/perf/soak_summary.py` reads the app's minute lines | — |
| Linux soak | `tools/perf/soak-linux.sh` (Xvfb; no xdotool here, so rest only) | — |
| Release notes draft | `docs/releases/neue-v1.2.19-v1.4.95.md` | — |

Debug switch, measuring only: `-Dneue.ambient=always` (old behaviour). The soak job puts it in the jpackage `.cfg`.

## 2. What is measured, and where

- **The mesh leak**: `ChessyMeshLeakTest` output (neue jvmTest). 2,000 indexed calls grew 84,288 KB of `RssAnon`, against
  84,375 KB predicted. `drawMesh` grew none. Her pack: 18,746 cells at cell 24, 2,862 at cell 64, 12 bytes a cell a step.
- **Windows soak**, run 47903214804 on app code 6f0c373 (persona Ai, no Chessy; `PERFORMANCE.md` §1 has the table).
  - Direct3D did run on `windows-latest`.
  - Flat private bytes in every configuration (0.003–0.030 MB/s), against kai's 6.0. A generic per-frame leak in Skiko's
    Direct3D path is ruled out on that adapter.
  - At rest the first Ambient build still drew about 315 frames a minute for 22 minutes, then 0. The causes were
    GroupSlides (gated since) and the fresh install's download progress.
- **kai's PC** (through the operator's read tools):
  - 1.2.18 died 17 times at 52–53 GB private.
  - The native libraries loaded were Skiko, SQLite, AWT, FreeType and AMD's D3D12 driver (`amdxc64.dll`).
  - On 2026-12-07 its window rested with Ai's panel docked and two live Chessy faces.
  - 1.2.15 also died silently after 2–3 h. 1.1.60 ran 11 h cleanly.
  - Compose and Skiko are unchanged across that range (1.11.1 / 0.144.6). The JDK went from 21.0.12 to 21.0.13.
- **Studio, kai's state** (local, software Skia, 1920×1080): builder-kai median repaint 144.6 ms, p95 190.6. `restFps` was
  0.7 before the GroupSlides gate. CI's main baseline: builder 99 ms, duel 22.5, present 40.6, world 3.9.
- **Not yet**: the checkpoint on kai's PC. The coordinator reads the minute line's slope after the release, then tries
  `renderer: opengl` and a restart to compare.

## 3. Part 2, in the coordinator's order, with what is already known

1. **Zen** (a proposal before any change; kai decides).
   - `ZenClockwork.kt`: `LaunchedEffect(floating)` asks for every frame while `h.zen.deep > 0f`, unpaced, focused or not,
     minimised or not.
   - Measure it with the studio's `--zen=deep --measure=true`, then propose a rule. The coordinator's lean is to stop at
     once when minimised or unfocused, and to hold still after the ten minutes.
   - The fluttering is kai's design (CLAUDE.md, zen), so pixels while awake must not change.
2. **The pointer's cost**, for the Neue UI session.
   - Measure frames a minute while the pointer moves over a page with no leaning cards, the frame's cost by page, and
     whether the app-drawn cursor (`table/…/cursor/FamilyCursor.kt` `CursorLayer`, drawn last over the whole window) is
     what forces them.
   - The studio can drive the pointer: `--mouse=`, `--hovers=` (see `studio/…/Pointer.kt`).
   - Every pointer move redraws the cursor's Canvas over the whole window. On the desk that is a whole-window repaint
     per move. A cursor in its own small layer or window would cost less: measure first.
3. **Lively faces in use.** `core/…/ai/avatar/AvatarRig.kt`:
   `lively = clock - since < FACE_SETTLE || (!still && (e !in CALM || …))`, with `CALM` = idle, sad, sleeping. Any other
   expression steps every frame for ever (30/s glyph, 60/s panel).
   - Proposed fix: step at full rate through `FACE_SETTLE` and while the expression's own motion needs it, else at the
     calm pace.
   - Measure each expression's motion per calm step, as was done for Chessy (`ChessyPacingTest`), and prove the settled
     frames are the same pixels.
4. **The diagnosis** (`PERFORMANCE.md` §2). kai feels "cards stutter" (the pool scrolling, dragging, the deck re-fitting,
   the foil) and "opening things is slow" (start-up, page switches, dialogs). Rank those first, on the builder at real
   size: a 40–60 card deck with groups, the pool at 13,000+ cards (the studio has 14,711).
   - The studio's `FrameClock.timed()` and `--measure` give whole repaints. Composition, layout and draw apart need a
     `Recomposer`/`FrameMeter`-style breakdown.
   - Start-up: time to the first frame and to usable, from `DiagnosticLog`'s "started" line to `WindowFrames`' first
     frame.
   - Engine hot loops: `TurnSearch`, the Mapper (`MapSearch`), the goldfish, Shootout's fit. Use JFR on the JVM
     (`-XX:+FlightRecorder`); core's tests can drive them.
   - The APK: `android-smoke.yml` only, no emulator here (no KVM).
5. **The language question** (`PERFORMANCE.md` §3). Answer it from the numbers. Weigh each layer (UI toolkit, renderer,
   engine, storage, Ai's harness), the cost against this codebase and its tests, and the three platforms (desktop,
   Android, the wasm guest). Also weigh the options in between: JNI/FFM kernels, JVM flags, AOT/CDS, a shrunk build, the
   renderer choice, and the Compose/Skiko upgrade.
6. **Compose and Skiko upgrade.**
   - Skiko ≥ 0.150 carries the `drawVertices` fix (5138f53, #1217); then `MeshFlat` can go.
   - Find the Compose version that pulls it, and what else it changes. Do not force Skiko under Compose 1.11.1.

## 4. Things a successor would otherwise rediscover

- **Local Gradle**: Maven Central answers 429 through the proxy. Loop the build: `--max-workers=2` and
  `-Dorg.gradle.internal.repository.max.retries=8`, retrying on 429. The studio needs `-Pmastertool.studio=true` (it is
  not included otherwise). `tools/shoot.sh` runs the studio, about 4 minutes a page.
- **CI triggers**: a push to `claude/perf` starts build-app and android-smoke about 10 minutes late, and a later push
  cancels the earlier run. Stop pushing while a candidate's run is in flight. Changes only under `docs/` or `tools/perf/`
  start nothing. Dispatching `build-app.yml` on the branch runs the branch's copy. Its `soak` input runs only the
  Windows soak, in its own concurrency group.
- **A workflow not on `main` cannot be dispatched by name**. That is why memory-soak is a reusable workflow.
- **jpackage on Windows**: the PID of `Start-Process` is not the JVM's; read the app's own minute lines.
- **OpenGL on `windows-latest`** falls back to SOFTWARE_FAST (no GL driver).
- **Skiko counts a frame** in `SkiaLayer.update` (`FrameWatcher.nextFrame`). An AWT `paint()` also asks for a redraw,
  which the studio cannot see; `WindowFrames` counts both on a real window.
- **FrameAskers** finds waiters by reflection on Compose's `BroadcastFrameClock`. A loop that sleeps with `delay` and
  writes state shows as frames with no waiter (GroupSlides did). Search for `delay(` loops that write snapshot state.
- **The operator's tools** (`desk_status`, `desk_log`, `desk_read`, `desk_crashes`, `desk_files`) are available here. The
  coordinator allows the reading ones only. `desk_read` greps one substring and pages at 15,000 characters.
- **NMT would see the mesh leak** as "Internal": HotSpot's `Get*ArrayElements` copy is `NEW_C_HEAP_ARRAY`. Driver memory
  is untracked. A one-run `-XX:NativeMemoryTracking=summary` in the `.cfg` would split the two if a leak remains after
  1.2.19.
- **kai's PC**: Windows 11, i7-12700F, an AMD GPU, 16 GB RAM, commit limit 65 GB. The persona is Chessy, the theme Ink, a
  40-card Labrynth deck with groups Fitted, Ai's panel often docked, and crews run overnight through the operator.

## 5. The studio rest law, as it stands (2026-12-07, after 45c5a574)

The release was held by the studio's `restFps` check. What was learned, in order:

- **`FrameAskers` was blind until c43a4540.** Compose 1.11 keeps a frame clock's waiters in an `AwaiterQueue` of
  androidx.collection lists, so the old walk found none. A probe with a 500 ms `withFrameNanos` loop proved it. The walk
  now goes to any `CancellableContinuation` near the clock. The Recomposer idling in `awaitWorkAvailable`
  (Recomposer.kt:615) holds one at every reading and is filtered out: it waits for work, not a frame.
- **`ImageComposeScene.hasInvalidations()` over-counts.** It is `hasPendingDraws || ComposeSceneRecomposer.hasPendingWork`.
  The second includes `effectDispatcher.hasImmediateTasks()`, i.e. any `LaunchedEffect` resuming from a `delay`. A window
  never draws for that: frames are scheduled through `updateInvalidations`. The studio now counts a frame only when
  `BaseComposeScene.hasPendingDraws || Recomposer.hasPendingWork` (`FrameAskers.wantsFrame`). `RestMeasureEdgeTest` holds
  that an empty scene asks for none.
- **World's taskbar clock** ticks once a minute: content, budgeted by name (`restFramesPerMinute: 1`, `restWhy`).
- **The pages with Ai's panel docked** (builder-ai, builder-kai, builder-chessy) had real frames in CI (run 47917966886):
  - Ai's face clock (`AiFaceClock`, every 120 ms) changed the mood at rest. The face falls asleep at `SLEEP_AFTER` = 60 s,
    the same minute as Ambient's rest. That crossfaded the face strip's kaomoji and status (`Transition.animateTo`).
  - Fixed in 354a811e: at rest the face is put to sleep at once and the clock waits for input. The faces finish settling
    (at most `REST_SETTLE_NS`, 3 s) before holding still. The studio's rest window opens once a whole second has passed
    with no frame (at most 5 s in).
  - The `SnapshotStateList | SnapshotStateList` that CI saw is not yet named. It is likely written by the same face
    change, but this is not proven.
  - **354a811e passed every job** (build-app 47929246422; android-smoke 47929246483, whose tablet leg failed once on the
    emulator's "timeout publishing content providers" kill and passed on re-run). It is released as neue-v1.2.19 / v1.4.95
    from acd499a9. Studio at rest, every page 0.0, no waiters: builder 171.9 ms median, builder-ai 184.8, builder-chessy
    185.7, builder-kai 187.1, duel 37.8, present 55.1, world 4.0. The SnapshotStateList did not show again.
- **Pushes**: the coordinator asked for one push per candidate. The stop hook asks to push everything, so diagnostic
  commits were held locally until a fix.

## 6. Where to start

- Part 2 begins with zen (§3 item 1): measure, propose, change nothing until kai decides.
- The first thing to read after the release is kai's minute line, through the coordinator (`desk_log`, `grep frames in the
  last minute`). It shows private bytes, frames, the page and live faces. Flat private bytes over about five hours of
  uptime is the proof the leak is gone. If they still rise, read the live faces and the render API on those lines first,
  then the renderer A/B (`renderer: opengl`).

## 7. Part 2, as it stands (the second session, 2026-12-07)

Reports go to the coordinating session (`@parent`). Item numbers are the coordinator's.

### What is measured (numbers in `PERFORMANCE.md` §2 and `LANGUAGE.md`)

- **Item 1, zen.** It asked for a frame at every vsync from one waiter, at rest, unfocused or minimised, until a key. A
  zen frame costs about 1.3 × a builder frame in software. **Done** (f1ddc82, below).
- **Item 2, the pointer.** Every move is a whole-window repaint (Compose Desktop). Compose's own work spikes as the hover
  crosses a card (the inspector rebuilds: 14 ms median, 53 worst) and as a carried card crosses a cell (the whole deck
  recomposes: 11 ms, up to 2,628 composables). F1 (the deck) is written; F2 (the inspector) is not.
- **Item 6, the engine.** Profile of `TurnSearch` on `FxRef.full`: 23,308 moves a second, 44 KB allocated a move, the text
  key 45 % of time and 56 % of allocation, G1 pauses up to 40 ms (ZGC: 0.05 ms). The Rust port of the physics
  (`tools/perf/duel-physics`) reproduces all 11,959 of Kotlin's tables.

- **Item 3, sleeping loops.** 74 loops in shipped code sleep or wait for a frame. At rest the packaged app woke about 3,000
  times a minute, almost all the JVM's own housekeeping, for 190 ms of processor time and 0 frames. Neue's own code woke the
  UI thread 18 times a minute; the screen-count poll (12) and the desk's Wi-Fi check (2) are fixed. Ambient loops that drew at
  rest: Chessy's room (aura, clock), the gift drawer, World's waiting ring, and (found by the audit) Chessy's copies.
  **Done** (e388d22, cdfdae6, 999ba1e, below).
- **Item 4, opening.** 3.3–3.5 s to the first frame (packaged, Xvfb), 1.5 s with an AppCDS archive on a full JDK; the
  packaged runtime has no base CDS archive, so shipping one needs a build step (proposed). Settings builds 6,748 composables
  at once. Pages' first openings cost 50–125 ms more than later ones.

### Pushed, and waiting

- 55244d4: F1 and the start-up log lines (CI green: build-app 47947942220, android-smoke 47947942217).
- ccef977: the screen-count and Wi-Fi wake-ups (CI green: build-app 47951417888 on its second attempt — the first failed
  only `DuelScaleTest`'s wall-clock menu assertion in the browser job — and android-smoke 47951417899).
- 069ae00 (CI build-app 47961027302, android-smoke 47961027164), the coordinator's decisions of 2026-12-08:
  - f1ddc82 **zen holds** while the window is unfocused or `Ambient.isAway` (minimised, locked, ten minutes idle), and floats
    on from where it stopped (`zenFloat`, `zenMayFloat`; `ZenFloatTest`). Studio: `--rest=away`, the `zen-away` page at 0 in
    `tools/budgets.json`; zen's shots pixel-identical.
  - e388d22 **the four ambient loops** on `Ambient.restUntilAwake()` (`auraClock`, `roomClock`, `giftTurn`, `waitingBreath`),
    and **Chessy's copies** (`crewClock`: frames only while a copy blinks) — found by the loop audit; `AmbientLoopsTest`.
  - cdfdae6 the 68 `// not ambient:` markers (comments only); 999ba1e `AmbientLoopLawTest`.
  - 069ae00 **IMPROVEMENTS #41**: a pointer move no longer makes Ai's face lively (`AvatarRig`; `FacePointerTest` on a 60 Hz
    grid, `SceneFrames` = the studio's `FrameAskers.wantsFrame` for tests). AiAvatar.kt untouched.
- 4cac08a (CI build-app 47966079889, android-smoke 47966079744; 069ae00's build failed only on `ChessyMeshLeakTest`'s
  RSS reading, fixed in 4cac08a):
  - 4f5306d **a gift with a picture** redrew the window at every vsync (two cycles: `made++` read in its own draw, and the
    picture sharing the solid's layer); its picture is unobserved and in a layer of its own. The studio pages
    `chessy-room` and `world-waiting` (`--world-turn-clock=off`) are held at 0 at rest.
  - 1fb9a04 **the structural `TableKey`**: `key()` built field by field for memory, `stored()` the text's hash for files (the
    trainer's positions). `TableKeyTest` proves one partition on the trace's tables and the same results from 18 maps, 4
    turn searches and 24 stress searches; searches 1.56 times as fast, half the allocation (`EngineProfileTest
    .theTwoKeysOnTheSameSearches`, `PerfMain keys`).
  - 4cac08a `ChessyMeshLeakTest` reads anonymous memory less the Java heap's committed size.
- 4cac08a is green (build-app 47966079889, android-smoke 47966079744): zen, the loops, the lint, #41, the gift, the key.
- Then: 7d727b3 **the banlist history's lists resolved once per lookup** (F2: the inspector's `CardWorth` resolved every
  dated list's names for every card hovered; a new card shown 8.8/30.6 → 4.5/12.5 ms median/p95); 36d7982 `--perf=inspector`.
- **Checkpoint 2's top item, "Chessy never rests" on 1.2.20** (`PERFORMANCE.md` §2.2b): it was the family cursor. Its clock
  ran while its motion animated, and the motion settled only as it drew; with the pointer out of the window it drew nothing,
  so a snap the pointer left in the middle of asked for every vsync until it came back (234 a second at 240 Hz in
  `CursorRestTest` on the old code; kai's log: about 235, and 63 minimised). Fixed in `FamilyCursor.kt`; the overnight rule
  (work no longer holds faces awake: `Ambient.held` and `showsWork` are gone); `OvernightRestTest`; the studio's `--leave`,
  `--park`, `--natural-rest`, `--ai-working`; the `chessy-kai` and `chessy-bar` shots at 0 in `tools/budgets.json`.
- `ChessyMeshLeakTest` measures in child JVMs with a fixed, pre-touched heap, drawing as the app does (one canvas, one paint),
  plus a minute of frames at 240 Hz; the coordinator wants ten runs on main's code and ten on the branch.
- The carry guard: `--carry-measure=true` (`PerfStudio.carryComposables`), `carryMost` in `tools/budgets.py`; the pickup is
  counted apart (`carryPickup`), being once a carry.
- Read `docs/harness/DECISIONS.md` on `claude/lucid-franklin-yc4auk` before every push; it outranks messages.
- **Checkpoint 2's performance half is b789453f** (build-app 47972753113, android-smoke 47972753150, both green on the first
  run), plus 7ba9b419 (the minute line's JVM fields and CrewMemoryTest), cherry-picked by the coordinator.
- After it, on the branch (ships with the next checkpoint): d9f56834 the carried card on a restarted gesture
  (`CarryCancelTest`), 7bd6fb38 `FrameLoopExitLawTest`, d6c6ee16 Ai's face one frame a step at 60/144/240 Hz
  (`FaceCadenceTest`), 21a78ec7 the Mac labelled not measured, 7cdee384 a pointer never makes Chessy lively in the panel
  (`answersHand` for her room and the takeover), 89eac8f8 the Windows crew soak (`perf/SoakCrews.kt`,
  `tools/perf/fake_deepseek.py`, memory-soak.yml `crews`; dispatched as build-app 47980790413), 70973fdb the studio's
  Settings attribution.
- Open: the crew memory (`PERFORMANCE.md` §2.2d: not the crew's code, not the wire on Linux; the soak and kai's next log
  will say heap committed vs the rest); Settings (proposal sent: the kit's idle animations, not sections); the class
  archive.
- Proposed, not pushed: the glyph's step rounding (2 ms slack; it changes the lively glyph's cadence, 20 → 30 steps a
  second, so it waits for a yes). Chessy's rig turns to the pointer as Ai's did (left to the coordinator).
- Next, in the coordinator's order: the rest of F2 (the inspector's composition and its text fit); Settings built a section
  at a time; AppCDS on Windows behind its proofs. Done: the studio pages, the structural `TableKey`, ZGC written up
  (`PERFORMANCE.md` §2.4a), `LANGUAGE.md` (a)–(d) with one recommendation and three reopen triggers.
- The memory limit of this container: a studio run with a JFR recording and `jfr print --json` of it was killed for memory
  (and took the worker with it). Read recordings as streamed text (`jfr print --events jdk.ExecutionSample`), never JSON.

### The third round (2026-12-08, after checkpoint 2)

- **CI red on 2e3106d0** (build-app 47981420144), both mine, fixed in the next push: `AmbientLoopLawTest` (the soak's crew loop
  had no reason) and the studio's rest budget on `chessy-room`/`chessy-kai`. The latter was the studio's settle, not the app:
  a slide's crossfade (`GroupSlides` autoplay) and the deck's lean outlasted the 5 s wall-time cap at software speed;
  b789453f reads 1.0 locally too. The settle is bounded in the studio's frames (`RestSettle`, d203aebb; `PERFORMANCE.md`
  §2.2f); CI's studio job read every page 0.0 with it.
- **For checkpoint 2** (cherry-picked by the coordinator): d203aebb, d015090a, 2d8108c7; on its branch `OperatorCenter.kt:527`
  needs a `// not ambient:` line (operator-loop's brace-less wait), which the widened law reads.
- **The ~320 frames a minute at rest** on the Windows soaks is the HD art sweep's ticker on a fresh data folder
  (`PERFORMANCE.md` §2.2g); kai's PC has the library. Fixed for checkpoint 3 (61088983, `ArtTickerRestTest`).
- **android-smoke 47981420385 on 2e3106d0**: the tablet's camera rate 2.9 a second against the floor of 3.0 (the phone 9.5; 13
  green walks 8.1–15.1). Not re-run (DECISIONS); reported. Nothing since b789453f touches the camera or Present.
- **The crew soak** (47980790413): about 5 MB a crew on WARP with the stand-in, not kai's 70–90; the step at the fifth was
  Chessy's takeover (`PERFORMANCE.md` §2.2d, §2.2e). The takeover's loop stops at its clock's end; the law reads loops without
  braces; the soak sets the takeover seen.
- **The class archive** (checkpoint 3, Windows only; `PERFORMANCE.md` §2.5b, `docs/releases/class-archive.md`): core
  `perf/ClassArchive` (decides from the JVM's flags), `platform/ClassArchiveCare` (does, at every start, off the start's
  path), the jlink task's base-archive dump and the package tasks' launcher options in `neue/build.gradle.kts` (Windows
  builds only), the proof `class-archive.yml` + `tools/perf/class_archive_proof.ps1` (dispatch `build-app.yml` with
  `soak: class-archive`). What the JVM decides at start cannot be undone from inside: the write at exit (also on
  `Runtime.halt`), and its attempt into a folder that cannot be written (code 1). `-XX:+RecordDynamicDumpInfo` would let the
  app write at a quiet moment instead, but with no archive file the JVM then refuses to start: never use it.
- **main merged** (a622f7db, after checkpoint 2 reached main): the update proof now updates A to B through
  `Unattended.windowsManual`, kai's own Update as main has it (56dd2e54), and closes the app as a person does even when no
  main window answers (`taskkill` without `/F`, c16ddfed). The proof on 5ede062f (47994252740) ran the older script; the
  main-based proof is dispatched once it ends (`build-app.yml`, `soak: class-archive`: one group, so a second dispatch
  cancels the first).
- **The walk's camera rule** (`TakeRate`, `PERFORMANCE.md` §2.2i): first a rule against the camera alone, timed two seconds
  before the take, at half of it (5e701060; green on android-smoke 47996909543). It failed both emulators on a3949c0a
  (48003494610): the take kept the same, the baseline read 7.8 one run and 28.0 the next. Now what an emulator can tell: at
  least 1.0 a second, never a second between two kept pictures, the camera alone said and never judged. The CPU's share is
  kai's PC's question and the soak's.
- **Chessy's mind at rest** (`PERFORMANCE.md` §2.2h): on the textbook branch's studio she fell asleep inside the rest window
  (48000994084). `mindBeat` holds at rest with her room and gives the time back to her clocks (`ChessyAmie.rested`).
- **`DuelScaleTest`** (6c4ed566): the menu on a full table is held to K × the opening table's, both best of three after
  three warm-ups in the same run; the 3,000 ms is held on the JVM alone (`DuelMenuSpeedJvmTest`). Ratios on a3949c0a: the
  JVM 9.3 here, 9.2 on CI (322 / 35 ms); wasm 8.6 (3,075 / 357 ms, over the old 3 s, which is why it is the JVM's alone).
  K = 20, about twice the larger.

### Checkpoint 3 (2026-12-08): the branch whole on main

- **On main.** The orchestrator first took slices as cherry-picks (main 8c332de9), then the whole branch at 20ce3187
  (build-app 48040601960, android-smoke 48040601793, green on every job): main 6063efd7, with the guide's textbook beside it
  (build-app 48046878012, android-smoke 48046877887, green). No release yet; `claude/perf` was fast-forwarded to 6063efd7.
- **Four flaky tests, each fixed at its cause, never re-run to green:**
  - `StudyCrewProofTest` under load: the study's scripted search reached the live web through Ai's own HTTP client. Ai's web
    tools take their client from `AppDependencies.webClient` (733cf412); `TestHolders.make` hands them an offline one
    (`import io.ktor.client.HttpClient as KtorClient`, since `java.net.http.HttpClient` clashes). `AiWebClientTest` (5a5e717d)
    holds that the guarded client still follows no redirect itself: one onto this computer is refused and never asked for,
    one to another public page is followed by hand and checked. Ktor's `HttpRedirect` refuses an https→http downgrade on its
    own, so a test of the guard redirects https→https, or a plain client passes it too.
  - `FacePointerTest` (ff5e2d48): `AvatarRig`'s blink schedule is seeded from `System.nanoTime()`, and a double blink (one in
    five) is lively about 0.57 s, some 34 frames at 60 Hz, which read as the pointer's. The test counts only the frames no
    blink asked for (`AvatarRig.blinkNear()`, now public; `AiAvatar(rigHook = …)`). Chessy's test is unchanged.
  - World's taskbar clock (ae1e9fd5): `taskbarClock` steps at the turn of the minute (of the second while Ai's turn is
    counted, `turnSince`), its clock and sleep injected (`TaskbarClockTest`); budgeted by name (`restFramesPerMinute: 1`) on
    `world-waiting` as on `world`.
  - `MinimisedStopTest` hung the Neue job (48014938598, on 9f8dcb2b): under Xvfb the JVM's exit deadlocked in libGLX (the VM
    thread in `_dl_call_fini` → `XESetCloseDisplay` waiting for the X lock, which AWT-XAWT held in `XGetWindowProperty` with
    its error handler parked at the safepoint). OpenGL hung 2 starts of 4 here, software 0 of 5. The test draws in software,
    so it proves the stop on Skiko's software path only (`PERFORMANCE.md` §2.2c); the step has `timeout-minutes: 10` and
    `--rerun`, the Neue job 45 (c50c7d23; green on 48035065532, the step 8 s).
- **The class archive: rejected, and off unless a build asks** (`-Pneue.classArchive=true`, 419d90b2; `PERFORMANCE.md` §2.5b,
  `docs/releases/class-archive.md`).
  - The first proof proved nothing: Compose's `launcherJvmArgs.set(…)` replaced the `addAll`, and the proof acted on jpackage's
    launcher, not the app's process.
  - The second (48017205923) shows it works and is safe: 33 starts, no crash entry, A→B through kai's own Update. But it saves
    about 2.5 s a start, costs about 16.5 s on each version's first start (the JVM's dynamic dump, everything about 3.4 times
    slower) and about 140 MB private on every run.
  - `-XX:ArchiveRelocationMode=0` (48030399016): the same, about 130 MB. The variant that writes the archive at update time
    was not run: it cannot remove the memory.
  - If it is ever taken up, three defects wait: HotSpot writes the archive read-only and Windows refuses to delete it; the
    proof's garbage case wrote nothing for that reason; an unwritable folder is never probed again.
  - The proof: dispatch `build-app.yml` with `soak: class-archive` or `soak: class-archive-relocation0` (`class-archive.yml`'s
    `variant`).
- **Where the memory goes** (`PERFORMANCE.md` §2.7; `tools/perf/memory-linux.sh`, bb95fc9e). kai's 1.2.21 holds about
  1,090 MB private a minute in, of which about 440 is the JVM's. On Linux in software the same configuration is 563 MB
  anonymous: 358 the JVM's by NMT, about 205 native. So roughly 450 MB more sits with the Direct3D path on kai's PC (an
  inference from two machines). The updater streams its downloads to disk. Sent to the orchestrator as IMPROVEMENTS
  candidates: cap Coil's memory cache absolutely (a quarter of the heap today, about 1 GB on kai's), and G1's periodic
  collection while idle. Both want a soak before and after.
- **kai's 1.2.21 at rest** (the orchestrator's readings, 2026-12-08; Settings, Chessy at 132 and 168 dp live, 0 frames a
  minute): 1,232 MB private at 09:04Z, 1,239 at 09:29Z, read again at 10:06Z and 10:37Z, 1,229 at 11:08Z. Flat so far. The
  orchestrator gives no verdict before five hours flat.

### Open, for the next round

- kai's 1.2.21 with the pointer moving and after a crew (they wait for kai to be awake). They say whether the cursor's fix is
  enough, or Chessy's own liveliness under the pointer needs the rule Ai's face got. A 60-a-second cap on faces is kai's call.
- The renderer A/B on kai's desk (software for one restart, two minute lines, then back) splits the ~450 MB. The orchestrator
  holds it until the five-hour flat run is done.
- Settings builds 6,748 composables at once; F2's composition and text fit; the Compose and Skiko upgrade (§3 item 6).
- The harness's crew soak (48063425900, `PERFORMANCE.md` §2.2j): its eight crews were two, each carried on three times by the
  supervisor; minimised a crew's growth is the Java heap G1 committed, and drawn it adds about as much native, flat at rest.
  G1 gives committed heap back only past `MaxHeapFreeRatio` (70 %), so a periodic collection alone returns nothing (measured
  here). Built in 8f82ae09 (a crew counted as a crew, the live set behind `"gc"`, NMT behind `"nmt"`, `"as"`, the minute
  line's heap after the last collection); its soak (48077019605) found the live set flat at 80–81 MB after every crew and the
  drawn native part freed by a collection. NMT has to be read by the runner's `jcmd`: the app's jlink'd runtime offers only
  `JFR.configure` through its DiagnosticCommand bean. Read so in 48089193633 (efeffa25): the JVM's own native memory is flat
  beyond the heap, and what moves is outside the JVM, freed by collections. The proposal for kai (a periodic collection and a
  lower `MaxHeapFreeRatio` at rest) waits on kai.
- The rest give-back (8b3bb77c, behind `-Dneue.restGiveBack=true`) and its soak (48167558243, `PERFORMANCE.md` §2.2j): about
  130 MB given back at rest in either window state, at the cost of about twice the collections while crews run and a heavier
  first minute on waking (p95 4.1 against 3.6 ms, worst 32.5 against 17.1, one run each). kai's word of 2026-12-09: it
  ships on by default with a device-only switch to turn it off (`restGiveBack`, Settings › Diagnostics › Memory at rest),
  measured on kai's PC after it ships and never called fixed before days of rows. F2, Settings and the upgrade survey are dropped for now (the lead, 2026-12-08, the weekly limit).

### Things learned in this round

- Compose's `AbstractJPackageTask` sets `launcherJvmArgs` in its own configuration, after any `configureEach`. Add options in
  `gradle.taskGraph.whenReady`, and refuse to package without them in `doFirst`.
- jpackage's Windows launcher runs the app as a second process. Read the app's pid from its log ("started · … · process N").
- A JVM whose attach listener is wedged still answers `jhsdb jstack --pid`; gdb gives the native stacks.
- PowerShell is not run here (a downloaded `pwsh` was refused), so a proof script's first parse is on the runner: 40f65772
  fixed one found there, pushed alone (`tools/perf/` starts no build).

### The tools this session added (measuring only, nothing shipped)

| what | where | how |
|---|---|---|
| Studio `--perf=zen\|pointer\|open` | `studio/…/PerfStudio.kt` (a `CompositionTracer` counting composables; `FrameClock.composeOnly()` times Compose's own work into a picture recorder, no raster) | `tools/shoot.sh --page=builder --perf=pointer …`, writes `<name>-<kind>.perf.txt` and `<name>-pointer.jfr` |
| The search's profile | `core/src/jvmTest/…/perf/EngineProfileTest.kt` | `NEUE_PERF_ENGINE=30 java -Xmx4g -cp <cp> com.kaiharimoto.mastertool.core.perf.PerfMain profile` |
| The physics trace and Kotlin's replay | `core/src/jvmTest/…/perf/EngineTraceTest.kt` | `NEUE_PERF_TRACE=<dir> … PerfMain trace` |
| The Rust port | `tools/perf/duel-physics` | `cargo build --release && ./target/release/duel-physics <dir>/trace.jsonl 20` |
| Start-up lines in the log | `WindowFrames` ("first frame drawn, N ms after the process began"), `NeueEffects` ("the pool on screen") | read `logs/neue.log` |
| Starts and wake-ups of the real app | `tools/perf/starts-linux.sh` (Xvfb; settles a fresh data folder; `/proc` context switches) | `tools/perf/starts-linux.sh <out> 3 60`; `BIN=` another launcher, a fourth argument for JVM options |

The test classpath for `PerfMain` comes from a Groovy init script, since Gradle's test worker has a 512 MB heap:

```
allprojects { if (name == "core") { afterEvaluate { tasks.register("printTestClasspath") {
    def c = kotlin.targets.getByName("jvm").compilations.getByName("test")
    def files = c.runtimeDependencyFiles + c.output.allOutputs
    doLast { println("CP=" + files.files.join(":")) } } } } }
```

### Things the second session learned

- **No Gradle init script pointing at a mirror of Maven Central**, in or out of the repository, until kai approves one
  (`DECISIONS.md`, 2026-12-08). The earlier session's `~/.gradle/init.d/mirror.gradle.kts` was deleted on 2026-12-08; a cold
  build here may meet Maven Central's 429s, and waits them out. An Android SDK (`platforms;android-36`) is installed with the command-line
  tools into `/root/android-sdk` and named in `app/local.properties` (gitignored).
- **The studio's frames are 98 % raster** (software Skia): JFR on the render thread is almost all `RenderNode_nDrawInto`.
  Compose's own cost is invisible in whole-frame times; `FrameClock.composeOnly()` measures it apart.
- **The VM's speed drifts** run to run by up to 40 %: compare languages in alternating rounds and give ranges.
