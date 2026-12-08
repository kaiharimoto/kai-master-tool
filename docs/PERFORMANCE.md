# Performance: what the app costs, measured

kai, 2026-12-07: "I'm also running into performance issues, could you diagnose this so that we can understand how we can
make this program as efficient and powerful as possible? Is this something we can change by switching to a different
coding language? I'm open to Rust if it means the program will run better for the long term."

This document is the answer, from measurements. Every number says how it was measured. §1 is the crash that started it.
§2 is the diagnosis kai asked for, and §3 is the answer to the language question.

## 1. Neue 1.2.18 died of native memory on kai's PC

### What was seen (kai's PC, read through Claude at your desk)

Windows 11, i7-12700F with a discrete GPU, 16 GB RAM, a system-managed pagefile (commit limit 65,369 MB). Neue 1.2.18 on
Temurin 21.0.13, G1, no -Xmx. Skiko 0.144.6 (Compose 1.11.1) drawing with Direct3D 12.

- 38 crash-journal entries between 12-04 and 12-06, all on 1.2.18:
  - 17 × `c51fbdbd8f`: a native out-of-memory ("malloc failed to allocate 2097152 bytes") in the VM thread, during a
    `G1CollectFull (System.gc())`.
  - 20 × `0ea8eb13b4`: the matching unclean ends.
  - 1 × `eb832a5f98`: an access violation in skiko-windows-x64.dll. Direct3D failed at 53 GB, and Skiko's fallback
    crashed while disposing its context.
- At every death the process's private bytes were 52–53 GB. Its working set was 5–10 GB, and the Java heap held
  75–200 MB. The memory was native memory in Neue's own process.
- Unattended, it died at 8,829–8,861 s of uptime every time: a constant 6.0 MB/s at rest. In use it grew 16.2 MB/s.
- `System.gc()` ran every 30 s for the whole life of every process. That is Skiko's `FrameWatcher`, which collects only
  when more than 1,000 frames were drawn in the last 30 s. So the window drew **at least 33 frames a second, all night,
  with nobody there**.

### Why it drew at rest

The studio's own measure (`--measure`, `idle`) had said so for months: on `main` before this work, the builder, duel and
present pages all still asked for frames once settled, and only World, which has no Ai face in its bar, was quiet. The
budget reported this and enforced nothing ("Ai's face paces itself, so that is reported, not budgeted").

- **Ai's face** (`AiAvatar`) steps every frame while its rig is `lively`. `AvatarRig.lively` is true for every
  expression outside idle, sad and sleeping (`CALM`). So a face left wearing any other expression (content, glad,
  thinking…) asked for 30 frames a second in the bar's glyph and 60 in the panel, for ever. A calm face still steps
  every ~65 ms, about 15 frames a second.
- **Chessy** steps every frame while lively and every ~65 ms when calm (`ChessyAvatar`).
- **Breathing squares** (`Breathe`: the Update chip, background work, a sync) step about 15 times a second while their
  work lasts. The card art library's download lasts hours.

Each frame any of these asks for is the whole window repainted. Faces on screen in two places (the bar, the docked
panel), out of phase, are enough to pass 33 frames a second.

### The fix: ambient motion rests

`kit/Ambient.kt` decides whether motion that moves on its own may ask for frames. It may for a minute after the last input,
and while Ai works for up to ten (the rule, exactly, is below). At rest, faces and breathing squares hold the frame they last drew
and ask for nothing until the next input. Nothing in the rule ticks: one coroutine sleeps until the minute is due.

**Held by CI**: the studio now counts the frames a page asks for over three real seconds, drawn only when the scene asks
(it catches loops that sleep between frames, which the old snapshot missed). It does so awake (`awakeFps`) and at rest
(`restFps`). `tools/budgets.json` holds every page to **0 frames a second at rest**, with the Ai panel docked as Ai and as
Chessy too.

### The rest rule, exactly

`kit/Ambient.kt` keeps one clock, the time of the last input: a pointer event, a key, speech heard, or the window being
focused.

- **Awake** for a minute after it.
- **At rest** after that, **whether or not Ai works** (from 1.2.21, §2.2b). Work draws only what it changes itself: words
  streamed, a tool's line, a status. Until 1.2.21 work (Ai answering, a crew, Heavy Swarm, a study, an Ai vs Ai match,
  talk mode, the takeover, Chessy's room) held faces awake for ten minutes past the last input; kai's overnight case, Chessy
  docked while Ai works with nobody at the desk, is the scenario of record now.
- **Away** ten minutes after it (zen's float holds then too).
- **At rest at once** when the window loses focus. **Away at once** when it is minimised, or on the Mac when the session
  locks, the system sleeps or the screen sleeps (`SessionRest`; AWT offers these on macOS only). On Windows and Linux a
  lock takes the window's focus, and the clock does the rest.
- There is no separate focus flag: a focus lost rests it, and any input wakes it, whichever window says so last.

**Real content is never ambient** and must never wait on this: streaming text, a replay or a take playing, a
presentation, dice in the air, a card carried, a list scrolled. Those move because someone asked for them.

### The budget for motion that is meant to be there (Neue UI's animated ground)

The law above is not a ban on ambient motion. It says motion stops when nobody is there. Anything that moves on its own,
like Neue UI Material's animated pixel ground (in design, 2026-12), keeps to all of these:

1. **It waits on `Ambient.awaitAwake()`.** It draws only while the window has focus and input came in the last minute (or
   Ai works). At rest, unfocused or minimised, it holds its last frame and asks for nothing. The studio's `restFps` stays
   0 on every page, with it on.
2. **At most 15 frames a second, stepped**: one step every 66 ms or more, by real time, never every vsync. On the desk
   every frame anyone asks for repaints the whole window, so the ground's rate is the window's rate while it runs. A
   15 Hz step is what the faces and breathing squares already use.
3. **It costs at most 2 ms a step** on the studio's software Skia at 1920×1080. It is measured as the page's median
   repaint with the ground on minus with it off, and budgeted in `tools/budgets.json` as `awakeFps ≤ 15` plus the page's
   usual median. It draws in its own `graphicsLayer`, so a step re-records the ground alone, and the cards are replayed
   untouched.
4. **It allocates nothing native per step.** Paints, shaders, paths and pictures are made once and reused (as
   `HoloCache` and `BrushMemo` do for the foil). A step that makes native objects is the 1.2.18 failure in waiting.
5. **It yields to the work.** It holds still while a card is carried, a list scrolls, or the deck re-fits, so it never
   costs a frame the cards need. It also holds still while the app is past its memory warning.
6. **The person can turn it off** (a setting). It is off where the system asks for reduced motion.

### The leak itself: Chessy's mesh, through Skiko's `drawVertices`

Found by the coordinating session in Skiko's source and confirmed here. Skiko 0.144.6's `Canvas.cc` (`_nDrawVertices`)
takes the index array with `GetShortArrayElements` and never releases it. Positions, colours and texture coordinates
are released; the indices are not. HotSpot always copies for `Get*ArrayElements`, so every `drawVertices` with indices
leaks **2 bytes an index** of C heap. Upstream fixed it in 5138f53 ("Fix memory leak in drawVertices JNI call", #1217),
first released in Skiko v0.150.0, which Compose 1.11.1 does not use.

The app's only caller is Chessy's face (`ChessyMesh.jvm.kt`), once per picture per step. Her pack's 45 pictures come to
18,746 cells at cell 24 (225 KB of indices a step) and 2,862 cells at the chat box's cell 64 (34 KB a step). That is about
0.5 MB/s calm in the chat box, several MB/s lively, and 7–17 MB/s in her room at 60–144 Hz. kai's persona is Chessy, and
1.2.18 grew 16.2 MB/s in use.

**Measured** (`ChessyMeshLeakTest`, Linux, `RssAnon` before and after, 2,000 calls of a 60×60 grid, 21,600 indices):

| call | RssAnon growth | expected at 2 bytes an index |
|---|---|---|
| `drawVertices` with the index array (1.2.18) | 84,288 KB | 84,375 KB |
| `drawMesh` (a plain triangle list, no indices) | −11,796 KB (none) | 0 |

**The fix**: on the desk the mesh is drawn as a plain triangle list. Each index's vertex is written out into three arrays
kept per mesh (`MeshFlat`), so a step allocates nothing, and the index argument is null. The same test holds that the list
draws **exactly the same pixels** as the indexed mesh, pixel for pixel. Android's own `Canvas.drawVertices` is untouched.
A newer Skiko is not forced under Compose 1.11.1; the Compose and Skiko upgrade is a Part 2 item.

**At rest too**: the brief said only her name was in kai's bar, which would leave 6.0 MB/s at rest unexplained. On
2026-12-07, at rest, `desk_screenshot` showed kai's window with Ai's panel docked and two live Chessy faces: the large one
in the empty chat and the composer's. So the mesh was drawn at rest as well, at her calm pace, and this leak plausibly
explains both rates. Two things make it certain: the build with the fix on kai's PC, and its private bytes flat for two of
1.2.18's lifetimes. The minute line names the live faces, so the reading can be checked against them.

### What kai's machine reports now

The minute line in `logs/neue.log` and `desk_status` read, for example (a real line from the Windows soak on
`windows-latest`, the app at rest after a minute; `page:` and `live faces:` join it from 3dec7746):

```
2026-12-07 19:57:26  memory heap 126 of 4096 MB, the computer 12339 MB free of 16378 · process private 731 MB, working set 470 MB · 326 frames in the last minute, DIRECT3D
```

- **Private bytes**: on Windows, `jdk.management`'s committed virtual memory, which is `PrivateUsage`. The module was
  missing from the packaged runtime, which is also why the computer's free memory never showed.
- **Working set**: on Windows, `tasklist`. On Linux, resident and anonymous memory come from `/proc/self/status`. On the
  Mac, resident memory comes from `ps`.
- **Frames**: counted where Skia draws them (`WindowFrames`, a wrapper round each window's `SkiaLayer` render delegate),
  so counting asks for no frame.
- **Render API**: the layer's own, after any fallback.

### Choosing the renderer

`NeuePreferences.renderer` is one of `auto`, `direct3d`, `opengl` or `software`. It is device-only and internal to Ai, and
is set as Skiko's `skiko.renderApi` before the first window opens (`core/prefs/Renderer`). People change it in Settings ›
Diagnostics › Drawing. From outside the app: `desk_set_prefs {"renderer":"opengl"}`, then `desk_restart`.

### Measuring it again

- **Windows**: dispatch `build-app.yml` with its `soak` input, the runs as JSON, for example
  `[{"renderer":"auto","minutes":"25","motion":"rest","ambient":"always"}]`. It runs `memory-soak.yml` on
  `windows-latest` and every other job is skipped. The packaged app is sampled every 10 s, and the summary gives the
  growth in MB/s, the app's minute lines and the render API. `ambient: always` is the app before this fix: the launcher
  gets `-Dneue.ambient=always`.
- **Linux**: `tools/perf/soak-linux.sh <out> <minutes> <OPENGL|SOFTWARE> <normal|always>` under Xvfb.

## 2. The diagnosis: where time and memory go (Part 2, 2026-12-07)

kai's words: "The whole PC bogs down, Cards stutter, Opening things is slow." Each was measured. How it was measured is
said with each number; the tools are in `docs/perf/HANDOFF.md` §7.

### 2.1 How a frame is made, and why that matters

Every frame the window draws is the whole window. Compose on the desk has no partial redraw: one blinking caret, one face
breathing, one pointer move, and Skia paints every card, every word and every line of the window again. On kai's PC Skia
paints with the graphics card (Direct3D), so a frame is mostly the card's work. In the studio (software Skia, the same picture
drawn by the processor) a 1920×1080 builder frame takes 140–180 ms, and 98 % of that is Skia painting
(`RenderNode_nDrawInto` in JFR on the render thread).

So two things decide how heavy Neue is:

1. **How many frames it asks for.** At rest it should ask for none. Part 1 (1.2.19) made faces and breathing squares rest;
   §2.2 is what still does not.
2. **How much work comes before Skia paints**: recomposition, layout and recording what changed. This is Compose's own
   cost, and when it spikes past a frame's budget (6.9 ms at 144 Hz, 16.7 ms at 60 Hz) the motion stutters. It is invisible in
   software frame times, so the studio measures it apart (`FrameClock.composeOnly`: the frame drawn into a picture
   recorder, not painted).

### 2.2 At rest: what still asks for frames

**Zen.** Immersive mode on the builder, ten seconds without input, and the deck floats. Its float was a frame loop that
asked for a frame at every refresh for as long as deep zen lasted: until a key was pressed. It did not read Ambient, focus
or minimising. In the studio deep zen asked for frames at the same rate awake, at rest, unfocused and minimised. A zen frame
costs 1.3 times a builder frame (193 ms against 146 ms in software): sixty shadow blurs, the groups' glow and the
perspective of every card. Left in immersive mode, the window repainted at 60–144 frames a second all night.

**Fixed (f1ddc82):** the float holds where it last drew when the window loses focus or `Ambient.isAway` (minimised, the
session locked, ten minutes without input), and floats on from where it stopped on any input: the time held is not the
float's (`zenFloat`, `zenMayFloat`, `ZenFloatTest`). Ambient's minute of rest does not hold it, on purpose: zen is what
that minute shows. Proof: the studio's zen shots (deep, groups, four float frames) are identical pixel for pixel; zen deep
away asks 0 frames a second (`zen-away`, held at 0 in `tools/budgets.json`, shot with `--rest=away`).

**Other loops that ask for frames with nobody there** (found by reading every loop in shipped code that sleeps or waits
for a frame: 74 of them, most of them work or content that stops by itself):

| Loop | Rate | While |
|---|---|---|
| Chessy's room: the aura | a frame every ~33 ms | her room is open |
| Chessy's room: its clock | 10 a second, a frame each (`toyFrame`) | her room is open |
| Chessy's gift drawer: the gift turning | a frame every ~33 ms | the drawer is open |
| World: Ai's waiting ring | 20 a second | Ai waits for kai on the World page |
| World: a run's timer in tenths | 10 a second | a World script runs |

The first four were ambient motion and did not wait on Ambient; a run's timer is content. **Fixed (e388d22):** each waits
on `Ambient.restUntilAwake()` and takes up where it stopped (`AmbientLoopsTest`). Reading every loop also found **Chessy's
copies**: the layer that draws her copies beside Ai's work asked for every frame while any copy was out, for the whole of
each tool's run, through a crew's night. A standing copy is drawn the same whatever the time, so the clock now runs only
while one blinks in or out, and rests with Ambient. Every loop that sleeps now either waits on Ambient or says on the line
above it why it is not ambient (`// not ambient: …`, 68 of them), and `AmbientLoopLawTest` holds every new loop to that.

The studio's rest measure found one more, not a loop: **a gift with a picture** (a card, a photo, a note), in the drawer or
out in her room, redrew the whole window at every vsync. Its picture is recorded into a layer in its own draw, which bumps a
count the gift reads. The bump read the count, so the drawing observed what it wrote; and the gift redrawn for it shared the
picture's layer, so redrawing the gift drew the picture again. **Fixed (4f5306d):** the bump is unobserved and the picture
draws in a layer of its own; the drawer's picture is identical, and it asks only a one-off transition's frames as rest
begins (4 in 12 s). On World, while Ai's turn lasts, the taskbar counts the turn's seconds: content, a frame a second for as
long as the turn, an unanswered question included.

**Wake-ups at rest, the whole process** (the packaged app under Xvfb on Linux, a settled install, the builder open, past
Ambient's minute; every thread's voluntary context switches over 60 s, read from `/proc`):

| Who | Wake-ups a minute |
|---|---|
| The JVM's periodic tasks (`VM Periodic Task`: performance counters every 50 ms) | 1,215 |
| G1's refinement thread | 1,202 |
| The JVM's monitor deflation | 244 |
| AWT's X11 event thread (Linux only) | 121 |
| The JVM's safepoints, G1's service thread, the compilers | 165 |
| **Neue's own code on the UI thread** | **18** |
| Swing's timers, the coroutines' timer, the JVM's service and cleaner threads, the minute line | 40 |
| **All** | **3,005, using 190 ms of processor time a minute** |

The window drew 0 frames that minute. At rest the app is quiet: 0.3 % of one core, almost all of it the JVM keeping house.
Of Neue's own 18 wake-ups, 12 were the screen count for Present's second screen (every 5 s, on every page) and 2 the check
for Wi-Fi before the art library downloads (every 30 s, on the desk, where the answer never changes). Both are fixed below.
The rest of the 74 loops run only while their work does (a sync, a study, a download, a recording) or wait on Ambient.

### 2.2b The cursor that never rested (kai's PC, 1.2.20)

**What was seen** (kai's log, read through Claude at your desk, 2026-12-07; Windows 11, Direct3D, a 240 Hz display):

- Settings, 17:24–17:31: 0 to 6 frames a minute.
- The Builder, from its first minute (17:32) to 18:19: 12,837, then about 14,000 frames a minute, every vsync, with nobody
  at the desk. Live faces: Chessy's chat box (132 dp) and her empty chat's greeting (168 dp).
- 17:54–18:02: about 3,770 a minute (63 a second), the working set trimmed from 815 to 763 MB, as Windows trims a minimised
  window; back to about 14,000 when it came back up at 18:03.
- Private bytes 1,164–1,166 MB over the twenty minutes from 17:39, about 280,000 frames: no growth with the frames.
- 1.2.19 and 1.2.20 differ in no UI code, and 1.2.19 had rested with the same two faces: a state, not a version.

**The cause** was the family cursor, not Chessy. Its frame clock (`cursor/FamilyCursor.kt`, `CursorLayer`) ran while its
motion said it was animating (a snap to a new target, a caption's fade), and the motion settled only as the cursor was drawn.
Once the pointer is out of the window, the cursor draws nothing and returned before settling. A pointer that left within the
200 ms of a snap — crossing a card or a button on its way out, as it does from the Builder, whose cards and buttons reach the
window's edges — left the clock asking for every frame until the pointer came back: every vsync, and minimised too.

- The studio, on 1.2.20's code: with the pointer over the deck and then out of the window two frames later
  (`--natural-rest=960,540,out`), Ambient reached rest by itself and both faces stopped, and `FamilyCursor.kt:409` asked for
  every frame drawn (20 of 20, then 14 of 14). Left inside the window, nothing of the cursor asked.
- `CursorRestTest` on a 240 Hz grid: 234 frames in the second after the pointer left mid-snap on 1.2.20's code; 2 with the
  fix. A snap inside the window still draws (about 50 frames in 0.4 s) and then nothing.
- Ruled out: Compose's synthetic pointer moves (sent after a layout while the pointer is in the window) as input. With the
  pointer parked over the window, Ambient reached rest on its own clock (`--natural-rest`, `--park`).

**The fix.** The cursor's clock runs only while the pointer is in the window; its loop settles the motion by its own
timestamps (`CursorMotion.settleNow`), so a draw that stops can never strand it; and a cursor that draws nothing (the pointer
out, or the system's own pointer in its place) settles at once (`CursorMotion.rest`). What is drawn is unchanged.

**Why the loop law missed it.** `AmbientLoopLawTest` holds a loop to resting on Ambient or saying why not; this one said why
("frames only while the cursor snaps, a caption fades…"), and that was true of what it was meant to do, not of how it ended.
A law can see that a reason is written, not that a loop ends. What holds it now is behaviour: `CursorRestTest`, and the
studio's `chessy-kai` and `chessy-bar` rest shots, which leave the pointer out of the window mid-snap before resting
(`--leave`), rest again with it left still over the deck (`--park`), and are budgeted at 0 in `tools/budgets.json`.
A look through the other `// not ambient:` loops for an exit that waits on something being drawn found none.

**And the overnight rule** (above, from 1.2.21): Ai's work no longer keeps faces awake. `OvernightRestTest`: Chessy's greeting
and chat box talking and at work, and Ai's face at work, ask for nothing at rest or minimised; the `chessy-kai` shot rests with
`ai.running` on (`--ai-working`).

### 2.2c A minimised window draws nothing

From 1.2.21, while the window is minimised nothing is drawn, whatever asks (`platform/MinimisedStop.kt`, the desktop's).
kai's PC drew 63 frames a second minimised on 1.2.20, and nobody can see one of them.

- **How.** Skiko renders a window's `SkiaLayer` only while the layer says it is showing: its Direct3D, Linux OpenGL and
  software redrawers ask `isShowing()` before every frame. A minimised window is still "showing" to AWT, so while it is
  minimised its layers say they are not (Skiko's own cache of the answer, `isShowingCached`, set by reflection). Compose is
  never asked to draw and its frame clock waits. Restored, the layers say what AWT says and draw at once.
- **What goes on.** Everything that is not drawing: Ai's words stream into its state, a crew or a study works, syncs and
  backups run. Nothing in the app waits on a frame to do work (a look through every `withFrameNanos`: only drawing, dice in
  the air, slide export and a window's hand-over do, and none of those runs minimised). The minute line counts 0 frames.
- **What comes back.** The first frame after the window comes up holds everything that changed while it was down.
- **The operator's screenshot** (`WindowGrab`) lifts the stop for the frames it waits on (`MinimisedStop.drawing`).
- **The Mac: not measured.** Its Metal redrawer does not ask `isShowing`, so the stop does nothing there; whether macOS
  stops a minimised window's display link by itself is a reading of Skiko's code, not a measurement. Linux follows the same
  path as Windows (OpenGL or software).
- **Where Skiko keeps no such cache** (a Skiko that changed), nothing is stopped and the log says so once.

`MinimisedStopTest`, a real window under Xvfb (`NEUE_WINDOW_TESTS=1`; CI's Neue job runs it and fails if it was skipped): 0
draws and 0 frames counted over 40 changes while minimised; the first frame back held every streamed word and the latest
crew status; a grab drew; 0 draws after it.

### 2.2d What a crew of Ai leaves (open)

**What was seen** (kai's log, 1.2.20, the app minimised on the Builder with Chessy docked, 2026-12-07): private bytes after
each crew 1,166 → 1,350 → 1,320 → 1,411 → 1,485 → 1,440 → 1,465 MB (six crews, a peak of 1,626 mid-run), and 1,465 → 1,387 MB
within eight minutes with no crew running. The heap in use stayed 100–160 MB of 4,056. Each crew was one root on DeepSeek
(OpenAI-compatible, over Ktor and OkHttp), 24 tool rounds, its conversation saved up to 450 KB. So part of it comes back: it
reads as memory that is kept and reused (an allocator's, a cache's, a heap the collector committed) more than as a leak.

**What is ruled out, here** (`CrewMemoryTest`: crews one after another in a process of its own whose heap may grow to 4 GB,
as kai's; anonymous memory after each, beside the heap committed, the JVM's own, direct buffers and threads):

- the crew's own code (scripted models: the engine, sessions, logs, traces): 0.2 MB a crew after the second;
- the app's own OpenAI-compatible backend and HTTP client against a local server streaming as DeepSeek's does, the whole
  history re-sent each round: 2.0 MB a crew after the second; the heap committed about 68 MB throughout, no direct
  buffers, the HTTP client's threads made once.

Both are held under 8 MB a crew. Not exercised here: TLS (OkHttp writes TLS records of at most 16 KB, so the JDK's
per-thread cache of direct buffers stays small), the window (her copies at 112 dp, the panel's growing text: Skia's
paragraphs and pictures are native and freed when the collector runs) and Direct3D (Skia's GPU caches and glyph atlases
fill toward their budget as new text and pictures are drawn; on Direct3D 12 that is committed memory, counted as private).

**The minute line now says which part grows**: it ends with "the JVM: heap committed C MB, non-heap N MB, direct buffers D MB
(n), T threads". The heap the minute line reported before was the heap in use (`totalMemory − freeMemory`), which can stay flat
while the heap G1 has committed grows in a burst and is kept, and private bytes count the committed heap.

**The Windows soak with crews** (`memory-soak.yml`, dispatch only, input `crews`): the packaged app with `-Dneue.soak.crews=N`
sets itself up as kai's PC is at night (Ai on, Chessy as the persona, the panel docked on the Builder) and runs N crews one
after another against `tools/perf/fake_deepseek.py` on the runner (`perf/SoakCrews.kt`; off unless asked, and only a server
on 127.0.0.1); the summary gives private bytes and the JVM's fields a minute after each crew. A hosted runner has no GPU:
Direct3D there is Microsoft's WARP adapter, so what Skia's GPU caches cost may read differently from kai's card.

The same soak on Linux here (`tools/perf/soak-linux.sh` under Xvfb, software drawing, the stand-in unpaced): anonymous memory a
minute after each of three crews 542, 558, 555 MB, so no growth a crew after the first; the heap committed rose 66 → 114 MB
with the first crew and stayed (108); the JVM's own 108–110 MB; no direct buffers; threads back to 18–20.

### 2.3 "Cards stutter": the pointer

Measured in the studio in kai's look (Ink, groups Fitted, Chessy, a card selected), 120 real pointer moves a sweep. A
composition tracer counts every composable run.

| Where the pointer goes | Compose's own work a move (median / worst) | What spikes |
|---|---|---|
| Over the paper under the deck | 1.2 / 2.8 ms; nothing recomposes | — |
| Along the bar | 0.5 / 3 ms | — |
| Across the deck | 2.0 ms; **14 ms** median and 38–53 ms worst on the 7 moves that reach a new card | the inspector follows the pointer and rebuilds for each new card: ~450 composables (its buttons' animated colours, its texts, the card), then lays out the new card's words |
| Down the pool | 0.5 ms; 9–12 ms on the moves that reach a new row | the same |
| Carrying a card (before F1) | 1.6 ms; **10.7 ms** median, 12 ms worst on the 7 moves into a new cell | every card in the deck recomposed: up to 2,628 composables in one move |
| Carrying a card (F1) | **1.8 ms; 6 ms worst** | only the cards that move to a new cell |

Every move also repaints the whole window, by Compose's frame model. The cursor cannot be taken into a window of its own
without changing its look: its marks draw in difference blend against what is beneath.

**Fixed, F1 (this release):** a deck card is its own composable scope (`DeckCardSlot`), so a pane recomposed for the drag's
preview re-runs only the cards whose place changes. What the pane builds afresh on each composition (the piece placer, the
role pieces) each card reads through a state, at layout and draw, as before. **Proven the same**: 21 studio pictures — three
drags in Fitted groups and two in a plain deck, each mid-flight and landed, three hovers, four frames of deep zen with groups
— are identical pixel for pixel before and after, and every drag lands on the same order.

**Fixed, IMPROVEMENTS #41 (069ae00):** a pointer move made Ai's face lively for 0.7 s (the rig's turn), so it stepped,
and the window repainted, at every frame between the cursor's moves and after the last. Only the face's own turns are
lively now, and the eyes read the pointer at each of its own steps. On a 60 Hz grid with the pointer swept for 2 s
(`FacePointerTest`): the panel's face asked 120 frames and 42 in the 0.7 s after; now 41 and 10. The bar's glyph 59 and
21; now 31 and 14. Chessy's rig does the same and is not changed yet. Note that *Show frame times* (`FrameMeter`) asks for
every frame itself while it shows: its fps is the display's. How often the app asks is the minute line's frames.

**Remaining, F2:** the inspector's rebuild on hover. Most of its ~450 composables are its own controls (about 23 animated
colours, 25 texts) re-run because the card they belong to changed. Part of the 14 ms (laying out a new card's words) is
inherent to showing a new card. The rest can go by making the controls skip, and by keeping each card's text fit.

### 2.4 The engine: searches that bog the PC down

`TurnSearch` on the reference table (`EngineProfileTest`, JIT warmed for 30 s, 24 searches of 50,000 engine moves):

- **23,308 engine moves a second, 44 KB allocated each**, about a gigabyte a second. That is memory bandwidth and the
  collector's work on every core while the Mapper, a Search seat, Ai vs Ai or a Shootout fit runs.
- **45 % of the time and 56 % of the allocation was the memo key**: `TableKey` wrote each table as a text of every card's
  name, place and state, sorted the cards' texts and hashed the result. **Fixed (1fb9a04):** the key is built field by field
  into two 64-bit lanes, each list the text sorted kept as a multiset; the text's hash stays for the one key written to a
  file (the trainer's positions, `TableKey.stored`). The same 24 searches, each pair held to the same engine moves, tables
  and answer: 32,357 engine moves a second on the text, 50,524 on the structure, the median search 1,536 → 992 ms, 43,870 →
  21,677 bytes a move. `TableKeyTest` proves one partition: 22,840 distinct texts and 22,840 distinct keys over the 11,959
  engine moves of the trace read both ways, and 18 maps, 4 turn searches and 24 stress searches the same with either key.
  The key is now about 17 % of a search; the profile leads with the interpreter's and the physics' copies of maps and
  lists. G1 made 34 pauses in the 24 searches instead of 67, but the worst is still 40 ms.
- **The collector stops every thread, the window's too**: G1's pauses during a search have a median of 22.9 ms and reach
  39.6 ms. The window drops two or three frames at a time while a search runs. Generational ZGC removes them (worst
  0.05 ms) for about 5 % of the engine's speed and a larger heap while it runs (§2.4a).

#### 2.4a Generational ZGC: a measured option, not a default

The same 51 s of `TurnSearch` (`EngineProfileTest`, JDK 21, `-Xmx4g`) on each collector (`LANGUAGE.md` §4):

| | G1 (shipped) | Generational ZGC (`-XX:+UseZGC -XX:+ZGenerational`) |
|---|---|---|
| Pauses (every thread stopped, the window's too) | 67: median 22.9 ms, worst 39.6 ms | 153: median 0.02 ms, worst 0.05 ms |
| Engine moves a second | 23,308 | 22,031 (−5.5 %) |
| Heap committed at the end | 1,375 MB | **4,127 MB** (three times) |

The memory is the cost. ZGC keeps the window smooth during a search by collecting concurrently, and to stay ahead of a
gigabyte a second of garbage it takes heap: here all of the 4 GB it was allowed. The packaged app sets no `-Xmx`, so its
limit is a quarter of the computer's memory, and it hands memory back only after five idle minutes (`ZUncommitDelay`).
On kai's PC, where 1.2.18 died of native memory at 52 GB, that is the wrong thing to try until the leak is confirmed gone.
Allocating less first (the structural key, `LANGUAGE.md` §3) lowers both collectors' work and ZGC's appetite.

**How it would be tried, once the leak is confirmed gone:** a device-only preference (`SyncedPrefs.DEVICE`, described in
`AiSettings`), off by default. A collector is chosen when the JVM starts, so the preference cannot act on the running
process: the launcher would read it (a line the app writes into the jpackage `.cfg`'s `java-options`, or a relaunch with
the flag), and the minute line already says the process's private bytes, so its cost is read on kai's own machine before
anyone decides. Never a default before that reading.

### 2.5 "Opening things is slow"

**Cold start** (the packaged app under Xvfb, software drawing, 4 cores; the log's new lines):

| | First frame after the process began | The pool on screen |
|---|---|---|
| The very first start (an empty data folder, the pool downloaded) | 3.96 s | 6.24 s |
| A start after that, three times | 3.29–3.45 s | 3.09–3.14 s |
| The same with a class-data archive of the app (AppCDS, `-XX:+AutoCreateSharedArchive`, on the full JDK) | **1.48–1.52 s** | 1.36–1.68 s |

More than half of a start is the JVM loading and checking the app's classes for the first time. An archive of them, made
once and mapped at each start, halves it. The packaged runtime cannot use one yet: jlink left out even the JDK's own base
archive (`lib/server/classes.jsa`), and a dynamic archive needs it. Shipping this means making the base archive when the
runtime is built, and pointing the launcher at an archive the app may write. jlink makes it with `--generate-cds-archive`
(Compose's jlink task takes it in `freeArgs`), but only from an image that keeps `bin/java`, and Compose strips the image's
native commands; a prototype failed exactly there. The way through is the task's `stripNativeCommands`, which Compose
keeps internal, or a step of our own after the image is made. On Windows that is
the install folder, which is the user's own since it is a per-user install. It is proposed, not done: it changes how the
app starts on kai's machine, and needs proving on Windows first.

**A page's first opening** (studio, software drawing, kai's look). The time beyond a plain repaint (about 150 ms here) is
Compose building the page and the JVM loading its classes for the first time:

| Page | First opening: first frame, composables | Again |
|---|---|---|
| Settings | 371 ms, 6,748 composables | 251 ms |
| World | 276 ms, 793 | 151 ms |
| Present | 231 ms, 180 | 136 ms |
| Prep | 226 ms, 120 | 156 ms |
| Mapper | 202 ms, 737 | 151 ms |
| Siding | 188 ms, 116 | 127 ms |
| Decks | 178 ms, 5,237 | 178 ms |
| Duel | 178 ms, 409 | 135 ms |
| Shootout | 154 ms, 1,127 | 143 ms |
| Format | 167 ms, 252 | 144 ms |

Settings builds all 6,748 of its composables at once, and is the slowest page to open every time. Every page's first
opening costs 50–125 ms more than its next, which is class loading, the part an archive would take away.

**The pool's search**: the results reach the screen 0.35–0.53 s after a key. 130 ms of that is the debounce, which waits
for the next key on purpose. The search itself runs off the frame thread, and the studio's frame clock reads it only to
within one frame.

**The engine's warm-up**: the engine runs at about a third of its speed for its first second and reaches full speed after
about six (`EngineWarmup`, already played once in the background when Duel or the Mapper first opens).

The three biggest costs of opening, in order: the JVM's first loading of the app's classes (an archive halves a start), the
Settings page building everything at once, and the first opening of each page paying for its classes.

### 2.5a Kit controls at rest: what each composes, and the cheaper shape

Measured with the studio's `--perf=settings` (software drawing): opening Settings composes 6,648 composables, a first
frame of 540–600 ms with 188–236 ms of composition (64–79 ms opened again). Its named sections hold only about 630 of them
(Assistant 319, Operator 113, Lounge 101, Site 47, Sync 13, Backups 12), so building a section when first shown would save
little, and the scroll extent (the scrollbar's thumb) would change as sections arrived. Most of the effects are the kit's
controls' own hover and press transitions, composed while nothing moves:

| control | colour animations | value animations | LaunchedEffect | SideEffect | rememberUpdatedState |
|---|---|---|---|---|---|
| MuButton | 96 | 96 | 160 | 96 | 192 |
| Segmented | 63 | 63 | 189 | 63 | 126 |
| MuSwitch | 22 | 44 | 44 | 44 | 88 |
| MuInput | 11 | 11 | 33 | 11 | 33 |

Each `animateColorAsState`/`animateValueAsState` composes an `Animatable`, a channel, a `LaunchedEffect`, a `SideEffect`
and two `rememberUpdatedState`s; and `collectIsHotAsState` adds two `LaunchedEffect`s a control (hover and press).

**The cheaper shape**, the same pixels and the same motion (a requirement for the new kit, which the Neue UI session is
writing; not built on `claude/perf`, where the controls are about to be replaced):

- **(a)** A transition is one remembered `Animatable` and one `LaunchedEffect(target)` that animates only when the target
  changes (no frame asked when it is the same), with the same spec (`fast()`); an interrupted transition carries its
  velocity, as `animateXAsState` does inside.
- **(b)** One collector for hover and press, not two.
- Estimate, not measured: about a quarter fewer composables on Settings, and its composition down by a similar share.

**The proof to bring:** every studio page pixel-identical; a test driving a control's hover in and out on a hand clock and
comparing its colours frame by frame against `animateColorAsState`'s; `--perf=settings` before and after.

### 2.6 What was fixed in Part 2, and what remains

| | State |
|---|---|
| F1: the deck no longer recomposes whole while a card is carried | Fixed; the same pixels (§2.3) |
| Start-up lines in the log: "first frame drawn, N ms after the process began", "the pool on screen, N ms after the log began" | Added, so kai's own start can be read |
| The screen count for Present polled every 5 s on every page; the desk's Wi-Fi check every 30 s | Fixed: counted only while Present is open or slides are up; the desk's network looked at once. Measured again at rest: the UI thread wakes 6 times a minute (was 18), Swing's timer thread 4 (was 24); no change on screen |
| A class-data archive for starts (halves a start in a measured run) | Proposed (§2.5) |
| Settings builds 6,748 composables at once | Remains |
| Zen's float | Fixed (f1ddc82): holds unfocused or away, floats on with no jump; the same pixels |
| Ambient loops in Chessy's room, the gift drawer and World's waiting ring | Fixed (e388d22): they rest with Ambient |
| Chessy's copies asked for every frame while a tool ran | Fixed (e388d22): frames only while one blinks |
| A gift with a picture (drawer, her room) redrew the window at every vsync | Fixed (4f5306d): the picture's own layer, its count bumped unobserved; the same pixels |
| Her room and World's waiting ring held at 0 at rest by the studio | `chessy-room`, `world-waiting` in `tools/budgets.json` (4f5306d) |
| A rule for every loop that sleeps | `AmbientLoopLawTest` (999ba1e), the 68 reasons in cdfdae6 |
| Ai's face asked for frames as the pointer moved (IMPROVEMENTS #41) | Fixed (069ae00) |
| The inspector's rebuild on hover (F2) | Measured; remains |
| The engine's text key and its allocation | Fixed (1fb9a04): searches 1.56 times as fast, half the allocation, the same partition proven |
| G1's pauses during searches | Measured; ZGC is an option with a memory cost, not a default (§2.4a) |

## 3. The language question

Answered in `docs/perf/LANGUAGE.md`: stay with Kotlin and Compose, and fix what was measured. A faithful Rust port of the
duel's physics is 1.1–2 times as fast and uses a tenth of the memory for the same job. But none of kai's three complaints
comes from the language, and the engine's biggest cost is an algorithm that would cost the same in Rust.
