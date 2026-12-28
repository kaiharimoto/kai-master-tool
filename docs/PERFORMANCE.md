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
- **What the windowed test proves** (`MinimisedStopTest`, under Xvfb in build-app's Neue job): the stop on Skiko's
  **software** path only (from c50c7d23, "drawn by SOFTWARE_FAST" in its line). Its OpenGL path under Xvfb is Mesa's, whose
  libGLX finaliser deadlocked the test JVM's exit now and again (2 of 4 runs here; an hour on the orchestrator's build
  48014938598): the VM thread waiting for the X display's lock in `XESetCloseDisplay`, AWT's X thread holding it in
  `XGetWindowProperty` with its error handler parked at the exit's safepoint. Both redrawers ask `isShowing()` before
  every frame, so the same code is proved; the Linux OpenGL and the Windows Direct3D redrawers themselves are not drawn by
  any test: kai's Direct3D is read only from kai's own minute lines, minimised.

`MinimisedStopTest`, a real window under Xvfb (`NEUE_WINDOW_TESTS=1`; CI's Neue job runs it and fails if it was skipped): 0
draws and 0 frames counted over 40 changes while minimised; the first frame back held every streamed word and the latest
crew status; a grab drew; 0 draws after it.

### 2.2d What a crew of Ai leaves (open on kai's card)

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

**The Windows soak's answer** (build-app 47980790413, `windows-latest`, eight crews in 30 minutes, Chessy docked on the
Builder, the stand-in paced at 0.15 s a chunk). Private bytes at each crew's end / a minute later: 840 / 834, 844 / 843,
851 / 845, 856 / 851, then 867 / **1,136** at the fifth, then 1,164 / 1,162, 1,167 / 1,164, 1,156 / 1,153, and 1,152 flat for
the eight minutes after with no input. The JVM: heap committed 166 → 182 MB (the step at the fifth), non-heap 138 → 146 MB,
direct buffers 0 MB throughout, threads 34 at a crew's end, 22 at the last. So a crew costs about 5 MB on that runner, and
nothing after the fifth: kai's 70–90 MB a crew is **not** reproduced with the stand-in on WARP. The step at the fifth is not
a crew (§2.2e). What remains between the soak and kai's PC is what the soak cannot have: kai's card (Skia's GPU caches and
glyph atlases, which on Direct3D 12 are committed memory counted as kai's private bytes; on WARP they are the CPU
rasterizer's own and read differently) and real answers (long markdown, tables, card art). kai's next overnight minute
lines, with the JVM's fields, say which part it is.

### 2.2e Chessy's takeover held the window open with nobody there

The crew soak's step at its fifth crew (+270 MB, and about 630 frames a minute for the rest of the run with no input, where
it drew about 320 between crews before) was Chessy's takeover. The soak set `persona = chessy` but left `ai.takeover` at
`none`, so the fifth reply played it (`AiRun.kt`, `TakeoverGate.due`), and its question (Keep Chessy / Switch back) waited
for an answer nobody gave: "live faces: chessy 132 dp, chessy 349 dp" and Ai's 104 dp to the end. **The cause, file and
line:** `TakeoverLayer.kt` asked for every vsync for as long as the takeover was up, `while (true) withFrameNanos { tk.tick() }`,
though its clock stops at `Takeover.END` and the picture with it. On kai's 240 Hz display that is 240 whole-window repaints a
second until someone answers, and the window's recording (`Takeovers.layer`) is held as long. **The fix:** the loop runs
while the clock is short of its end (`while (tk.t < Takeover.END)`); Skip starts it again. The same pixels: from the end
nothing it draws moves, and the faces inside rest by their own loops. `TakeoverRestTest` (a 240 Hz grid, the faces at rest):
9 frames in 0.5 s before the end (a takeover frame costs about 60 ms in software), 0 in 2 s while the question waits; with the
1.2.20 loop put back, 37. kai's PC is not in this state (it has seen the
takeover, and its log shows no 349 dp face); a first install with Chessy, or an overnight crew's fifth reply, is.

`AmbientLoopLawTest` did not see that loop: it read only a body in braces. It reads a body without braces now (the one
statement that follows, to the end of its line or of a lambda opened on it; `aLoopWithoutBracesIsRead`). The soak sets the
takeover seen, as kai's PC has it, so a crew soak measures crews. Whether the takeover should wait for someone present before
it plays at all is what kai sees, and is kai's to decide.

### 2.2f The studio's rest settle, counted in its own frames

The studio counts frames at rest after a settle. The settle opened the window once a whole second passed without a frame,
capped at five seconds of wall time. But the studio's frames advance its clock a fixed sixtieth of a second each, whatever a
software repaint costs, so what ends by itself ends after a number of *frames*: the Groups panel's slide crossfade
(`GroupSlides` autoplay, 320 ms) after about twenty, the deck's lean (`DeckMotion`, its step clamped to 0.1 s on a real
display) after up to ninety. At a repaint of 0.3–1 s that is ten seconds to a minute and a half, so on a slow runner the
window opened inside them: chessy-room read 0.3 to 2.0 frames a second at rest (`Transition.animateTo`, the slide's
crossfade, traced with a composition tracer to `Crossfade` keyed by the slide's index; 1.0 on b789453f itself), chessy-kai
parked 1.0 (`DeckMotion.kt:113`), and the configurations job 0.3 (the slide's two `SnapshotStateList`s). On a real display
none of these lasts: the lean steps 0.1 s a frame however long a frame takes.

The settle is bounded in the studio's frames now (`RestSettle` in core, 600 frames, ten seconds of studio time), keeping the
second of quiet in wall time for what waits on the world's clock (faces falling asleep). Past the bound the window opens
anyway and counts, and names, what still asks. `RestSettleTest` on a hand clock: a 2 s tween reads 0 at rest at 16 ms,
300 ms and 1 s a repaint; one that never ends still fails; the old 5 s cap read the tween's tail as rest. On CI (build-app
47990209195, the studio job): every page 0.0 at rest; the settles took 0 to 21 frames, and World's waiting ring 312.

### 2.2g Frames at rest on a first install: the HD art sweep

The Windows soaks of kai's configurations (47979318564) drew about 320 frames a minute with the window up and nobody there,
focused or not, and 0 from 23 minutes after the start in every configuration; the studio read 0. **The cause, file and
line:** `ArtLibrary.kt`'s ticker. While the originals download (`hdArt`, on by default; about 2 GB on a first install), it
wakes every 400 ms and writes Compose state (`version`, the counts, the rate) that every card's art and the rail's "HD art
N%" read: about five frames a second, whatever `Ambient` says, until the sweep is complete. The studio never runs the sweep.
Reproduced with the packaged app on a fresh data folder under Xvfb: with HD art 698, 314, 294, 300, 296 frames a minute
(3,891 originals in six minutes); the same with `hdArt` off 230, 530 (the start), 43, 0, 0. kai's PC has the whole library,
so its ticker sleeps. **The fix** (61088983): the ticker waits on `Ambient.awaitAwake()` before it publishes; the downloads go
on, and the first tick after someone is back tells everything that arrived. The same pixels while a person is there.
`ArtTickerRestTest`: originals arriving at rest write no state the window reads; one tick after input tells them all (the
old ticker fails it). A soak of kai's desk should still start with HD art off, or a complete library, to measure kai's desk
rather than a first install's downloading.

### 2.2h Chessy fell asleep at rest (the textbook branch's studio)

**What was seen** (build-app 48000994084, job 147255771408, on `claude/guide-textbook`, which does not touch her room):
chessy-room read 2.3 frames a second at rest. The studio's settle ended after 13 frames; inside the rest window that followed,
her state was written `SLEEPING` and "Nya… five more minutes…" typed a unit at a time (`ChessySay`, the layer's typing loop).
main's gate passed the same page: it depends on the runner's speed.

**The cause.** Her room's half-second beat, `ChessyAmieLayer`'s mind (lonely 9 s after the last touch, asleep at 24, catnip's
beats, a gift when every heart is full), ran on while the app rested, on the wall clock. Her room's clock and her aura
already held at rest. On a slow runner the 24 seconds after the studio's pet ran out inside the window, and the doze typed its
line there. On kai's PC the case is her room left open with the window unfocused, so at rest at once, within 24 s of a touch.

**The fix.** `mindBeat` holds at rest as `roomClock` does, and gives the time held back to her clocks before it beats again:
`ChessyAmie.rested(seconds)` moves every moment she keeps on by it, and the layer moves her mood's end and a new gift's mark
with it. She takes up where she was, and whatever she says or does happens while someone could see it. The settle was not
widened and no budget changed. Awake she is as before. The one change kai can see (accepted by the orchestrator, 2026-12-08):
with her room open and the window unfocused, she dozes 24 s into kai's own time rather than being found asleep on return.
`ChessyAmieTest.timeAtRestIsNotTimeSheWasLeftAlone`, `catnipTakesUpWhereItWasAfterARest`,
`AmbientLoopsTest.herMindHoldsAtRestAndTakesUpWhereSheWas`.

### 2.2i The take's pictures on the emulator walk: what an emulator can tell

The walk (`NeueSmokeTest`, a take with the synthetic camera) held the pictures a take keeps to a floor. Each picture is a
JPEG made on the CPU, so on an emulator the rate reads how busy the emulator is, not the app.

| build | walk | the take kept | the camera alone, 2 s just before | rule then | verdict |
|---|---|---|---|---|---|
| 2e3106d0 | 47981420385, tablet | 2.9 a second | not timed | at least 3 a second | red |
| 5ede062f | 47994243814, tablet | 2.5 (14 in 5,567 ms) | not timed | at least 3 a second | red |
| 5e701060 | 47996909543, pixel_7 | 12.7 (49 in 3,834 ms) | 7.8 | half the camera alone | green |
| 5e701060 | 47996909543, tablet | 7.8 (45 in 5,704 ms) | 8.5 | half the camera alone | green |
| a3949c0a | 48003494610, pixel_7 | 12.8 (51 in 3,992 ms) | 28.0 | half the camera alone | red |
| a3949c0a | 48003494610, tablet | 6.98 (43 in 6,159 ms) | 14.0 | half the camera alone | red |

The take is steady; the two seconds of the camera alone are the noise: 7.8 one run and 28.0 the next on the same image, low
while the emulator's own services work and near the camera's 30 when it is quiet. On a quiet emulator a healthy take keeps
about half of it (0.46–0.50: the stage, the preview and the sound share the CPU), so "half the camera alone" failed a healthy
build whenever its baseline landed on a quiet moment. It was accepted on one green run, whose baseline happened to be busy.

**The rule now** (`TakeRate`, the orchestrator's pick, 2026-12-08): what an emulator can tell. At least 1.0 picture a second
and never more than a second between two kept pictures (a camera that stalled), with the walk's own checks (the moments
rise, none past the take's end). The camera alone is still timed and said beside the verdict, never judged. **How much of the
CPU the app's own work during a take takes from the camera is not an emulator's question**: it is kai's PC's and the Windows
soak's. `TakeRateTest` holds every reading above with its count to the rule (each passes), and a stall at 30 a second to failing.

### 2.2j What a crew leaves, split (the harness's crew soak 48063425900)

Two soaks on `windows-latest` (2026-12-08, `claude/harness` bed1215a): kai-seeded, Chessy docked on the Builder, the stand-in
paced at 0.15 s a chunk, `-Dneue.soak.crews=8`, ambient as shipped; one minimised, one with its window normal. **Direct3D on
a hosted runner is WARP**, Microsoft's software rasterizer inside the process, not a GPU driver. Read from the app's own
minute lines: the soak's `samples.csv` reads jpackage's launcher (1 MB private in every sample), as the class archive's first
proof did (§2.5b), so the summary rightly reads the app's lines first.

**The eight "crews" are two.** Since G1 (`CrewCarryOn`, f47d7ded, which the first crew soak's code at 89eac8f8 did not have)
the supervisor cues a crew's root on when it runs out of rounds. The soak waits for the panel's run to end and starts its
next crew a minute later, but `AiState.startCrew` refuses while a run is under way (`if (!crews.here || running) return
null`), and the cued run still was. Each log names one crew for the soak's crews 1–4 and another for 5–8, cued after the
first, second and third leg and "stopped cueing: 3 cues in a row changed nothing (out of rounds)" after the fourth. So the
summary's "per crew" is per leg of a crew whose conversation, sent whole every round, keeps growing. A whole crew cost 41 and
59 MB minimised, 190 and 102 MB with the window: the order of kai's 70–90.

Private bytes split by the minute line's own fields: the heap committed, non-heap (metaspace, class space, compiled code),
and the rest (the JVM's GC structures, thread stacks and symbols, and everything that is not the JVM's: Skia, WARP, fonts,
the C runtime). The heap in use is in brackets. With no collection at rest it is garbage and live together, so it is an upper
bound on the live set.

| MB | a minute in | after crew A (4 legs) | after crew B (4 legs) | 13 min at rest, 0 frames |
|---|---|---|---|---|
| **minimised**: private | 717 | 758 | 817 | 817 |
| — heap committed (in use) | 148 (116) | 204 (98) | 246 (92) | 246 (98–99) |
| — non-heap | 120 | 126 | 126 | 126 |
| — the rest | 449 | 428 | 445 | 445 |
| **window normal**: private | 730 | 920 | 1,022 | 1,020 |
| — heap committed (in use) | 160 (101) | 248 (125) | 304 (138) | 304 (145–146) |
| — non-heap | 123 | 136 | 139 | 139 |
| — the rest | 447 | 536 | 579 | 577 |

1. **With nothing drawn, a crew's memory is the Java heap G1 committed.** From a minute in to the end the heap committed rose
   98 MB of the 100. Non-heap rose 6 MB, and the rest is flat (449 → 445). Threads come back to 21 (35 during a crew) and
   direct buffers to 9 MB. The heap in use at rest is at most 99 MB, after crew A and after crew B alike. So whatever the
   crews keep alive (sessions, transcripts, logs) is inside that bound, while 147 MB of committed heap sits unused.
2. **Drawn, it adds two things.** The heap committed rose 144 MB against 98: drawing makes garbage (Compose's frames, the
   panel laying out streamed answers), and G1 grew to meet it. The rest rose 130 MB against nothing. It rose 56 MB in the
   minute crew A began streaming into the drawn panel and 11 more by its first leg's end, then by steps: +5, +10 and +7 a
   leg, +41 at crew B's first, then 575, 551 and 579. It falls as well as rises and holds flat at 0 frames, so it reads as
   caches filling toward a size and being trimmed. A leak per frame like Chessy's mesh (§1) would have shown as a slope over
   the 15,000 or so frames drawn during the crews. On WARP those caches are Skia's (glyphs, text blobs, pictures) and WARP's
   own; on kai's card they are the GPU resource cache and the driver's. Which of them it is, the run cannot say.
3. **"Flat, not returned" is a kept heap, not a leak, as far as these lines can tell.** Both at rest hold more than half of
   their committed heap unused, and the unused part is what private bytes keep. A leak would show as **the heap in use right
   after a full collection (the live set) rising from crew to crew**: that is the reading that tells them apart, and it is
   not in the log. For the rest, the same applies: after a second, identical crew, a cache has stopped growing and a leak
   grows by the same again.

**What G1 gives back, measured** (JDK 21 here on Linux, `-Xmx4g`, the initial heap 256 MB as on a 16 GB machine; 90 arrays of
1 MB kept, each filling a 2 MB region, so 181 MB live settled; eight bursts of about 1.2 GB of garbage that each keep one more
array; then a minute idle; the live set at the end 197 MB):

| setting | committed after the eighth burst | committed at rest, after a collection |
|---|---|---|
| as shipped (no collection at rest: in use stays 413) | 502 | 502 |
| `-XX:G1PeriodicGCInterval=15000` | 466 | 466 (collected: in use 197) |
| the same and `-XX:MinHeapFreeRatio=10 -XX:MaxHeapFreeRatio=30` | 286 | 286 |
| `System.gc()` once at rest | 524 | 524 |
| `System.gc()` and the ratios 10/30 | 444 | 284 |

A collection gives committed heap back only when more than `MaxHeapFreeRatio` of it is free afterwards (70 % unless set), so
G1 keeps up to about 3.3 times the live set however often it collects. The soaks' heaps (246 and 304 MB over at most 99 and
146 live) are inside that, which is why nothing came back and why a periodic collection alone would not give it back either.
With 30 % it keeps about 1.4 times the live set: about 140 MB minimised and 210 MB with the window, 100 MB less each at rest.
The ratios also hold the heap smaller while working (286 against 466 here), so they cost collections then.
`G1PeriodicGCInterval` and both ratios are `manageable`: the app could set them from inside through
`HotSpotDiagnosticMXBean.setVMOption` (the packaged runtime has `jdk.management`), for example once Ambient has rested a few
minutes, with no launcher change. It changes no pixels. It is a JVM behaviour for kai's PC to decide, after a soak before and
after.

**The soak's answer, with crews counted as crews** (48077019605 on 8f82ae09, 2026-12-08; `windows-latest`, so WARP; seeded as
kai-crews-chessy-builder; three crews of four legs each; `gc` on; read from the app's own lines):

| MB | a minute in | after crew 1 | after crew 2 | after crew 3 | 10 min at rest |
|---|---|---|---|---|---|
| **minimised**: private | 733 | 792 | 807 | 825 | 825 |
| — the live set (after a full collection) | — | 80 | 80 | 81 | 81 |
| — heap committed | 160 | 230 | 254 | 256 | 256 |
| — non-heap | 120 | 126 | 127 | 128 | 128 |
| — the rest | 453 | 436 | 426 | 441 | 441 |
| **window normal**: private | 707 | 876 | 965 | 1,014 | 926 |
| — the live set | — | 81 | 81 | 81 | 81 |
| — heap committed | 144 | 232 | 288 | 294 | 294 |
| — non-heap | 121 | 133 | 136 | 138 | 138 |
| — the rest | 442 | 511 | 541 | 582 | 494 |

- **No leak in the Java heap.** The live set is 80–81 MB after every crew and at rest, in both runs.
- **What grows is committed heap G1 keeps.** It ends at 256 and 294 MB over a live set of 81, about 3.2 and 3.6 times it, near
  the 3.3 times that `MaxHeapFreeRatio`'s 70 % allows. Each crew adds less than the one before: private bytes at each crew's
  end rose 52, 38 and 2 MB minimised, and 169, 90 and 49 MB with the window. The heap is reaching the size the crews' garbage
  asks of it, not growing by a crew's share for ever.
- **Drawn, the native part is memory dead Java objects held.** It rose with each crew (511 → 541 → 582). Within a minute of
  the last crew's forced collection it fell 88 MB (582 → 494; private bytes 1,014 → 926), with the heap committed and
  non-heap unchanged. In the harness's run, with no collection at rest, it stayed at 577–579 for 13 minutes. The likely holders
  are Skia's wrappers (the paragraphs, pictures and images laid out as answers stream into the panel), whose native memory goes
  only when the collector finds them dead (an inference; NMT's run below shows it is outside the JVM and freed by
  collections); G1 does not collect at rest. **A collection alone frees that part**, whatever the
  free ratio, so a periodic collection while idle would give back the drawn native memory even with the default ratios. The
  committed heap needs `MaxHeapFreeRatio` lowered as well. Minimised, the native part stays flat (453 → 441). One more drop of
  19 MB came there at 14:57 with nothing running, unexplained.

**NMT's split** (48089193633 on efeffa25, the window normal, the same setup with `"nmt": "summary"`; NMT read by the runner's
`jcmd` within 15 s of each point; `nmt.txt` in the artifact):

| MB | after crew 1 | after crew 2 | after crew 3 | 10 min at rest |
|---|---|---|---|---|
| private | 909 | 996 | 953 | 945 |
| the live set | 80 | 80 | 80 | 80 |
| **the JVM's own, by NMT** | 486 | 518 | 512 | 513 |
| — the Java heap (committed) | 250 | 288 | 280 | 280 |
| — metaspace, class space and compiled code | 130 | 134 | 137 | 137 |
| — the rest of the JVM's (GC 46–47, symbols 36, arenas, threads, NMT) | 106 | 96 | 95 | 96 |
| **not the JVM's** (private less NMT's total: Skia, WARP, fonts, AWT, the C runtime) | 423 | 478 | 441 | 432 |
| NMT itself | 4.9 | 5.0 | 5.0 | 5.0 |

- **The JVM's own native memory does not grow with crews.** Beyond the heap and its metadata it holds at 95–106 MB: no
  threads left behind (2 MB of stacks), no direct buffers, no arenas kept.
- **What moves is outside the JVM, and collections free it.** Within the crews the minute line's rest rose while the panel drew
  streamed answers (to 622 MB at 15:24:49). Each large fall came with a collection, since G1 resizes the heap only at one:
  622 → 506 as the heap committed went 270 → 304, 618 → 591 as it went 288 → 280, and 602 → 524 as it went 290 → 312 →
  288. After the last crew, what is not the JVM's stood at 432 MB, near where crew 1 left it (423). With 48077019605's drop
  after its forced collection, two runs now show that **the drawn native memory is held by Java objects and freed when they
  are collected**. Which library owns it NMT cannot say, since it tracks only the JVM's own. Skia's wrappers stay the likely
  holders, an inference.
- **NMT's cost is small here**: about 5 MB of its own. Private bytes stayed within the spread of the run without it (909, 996,
  953, 945 against 876, 965, 1,014, 926). In this run the forced collection after crew 3 gave back only 8 MB (953 → 945),
  because collections during the crew had already freed most of it.

**The give-back, built behind a switch** (the lead's go of 2026-12-08, on kai's handing over; measuring only until its soak
says so). `perf/RestGiveBack.kt` (desktop) waits for Ambient's rest. Once the rest has held two minutes
(`RestGiveBackPlan.HOLD_MS`), it sets the JVM's own `MinHeapFreeRatio` 10, `MaxHeapFreeRatio` 30 and `G1PeriodicGCInterval`
five minutes through `HotSpotDiagnosticMXBean`, in the order the JVM accepts (`RestGiveBackPlan.steps`, held by
`RestGiveBackPlanTest` over every pair of settings). On the next input it puts back what the JVM started with. G1 alone. It
was on only with `-Dneue.restGiveBack=true` (the soak's `"giveBack"`) when it was built; **since kai's word of 2026-12-09
it is on by default**, turned off by the device-only preference `restGiveBack` (Settings › Diagnostics › Memory at rest),
and turned off at rest it puts back what the JVM started with at once. A soak's `"giveBack"` of `"true"` or `"false"`
decides it for the whole run over the preference (`-Dneue.restGiveBack=…`); left out, the app's own default stands. It
says each change in the log ("rest give-back: at
rest … / awake, as started", and "off (Settings › Diagnostics)" or "turned off at rest, as started" when the switch turns it
off). The soak's `"wake"` reads the rest, then wakes the app with one more crew and says the first
minute's cost: its frames' drawing (`WindowFrames.drawingSince`: Compose's own work and the recording, not the GPU's) and the
collections in it. The lead's rule for shipping it: on by default at a checkpoint, with a preference to turn it off, only if
private bytes come back at rest with no frame-time cost on waking and the same pixels.

**The give-back's soak** (48167558243 on 8b3bb77c, 2026-12-08; `windows-latest`, so WARP; seeded as kai-crews-chessy-builder;
two crews of four legs, ten minutes of rest, then a wake: input and one more crew; no forced collection, no NMT; one run of
each, read from the app's own lines). The give-back went on 2 minutes into the first crew, since the app rests while crews
run with nobody there, and came off at the wake.

| MB, or as said | window, off | window, on | minimised, off | minimised, on |
|---|---|---|---|---|
| private at the first leg's end | 807 | 791 | 655 | 755 |
| private at rest, 10 min after the last crew | 933 | **790** | 732 | **699** |
| — change from the first leg's end | +126 | **−1** | +77 | **−56** |
| heap committed at rest (after the last collection) | 280 (119) | 142 (85) | 232 (97) | 150 (84) |
| the collector, start to the second crew's end: young, concurrent, full (ms) | 104, 76, 13 (1,196) | 259, 180, 12 (1,833) | 155, 190, 0 (675) | 204, 184, 0 (928) |
| the wake's minute: frames, median / p95 / worst drawing | 2,098: 1.1 / 3.6 / 17.1 ms | 1,928: 1.2 / 4.1 / 32.5 ms | none (minimised) | none |
| the wake's minute: collections (ms) | 3 (66) | 17 (110) | 8 (15) | 12 (29) |

- **It gives memory back.** At rest with the window, 790 MB against 933: 143 MB less. Against each run's own start, about 130
  MB less in either window state (−1 against +126, −56 against +77). The heap committed holds at 142–150 MB over a live set of
  85, instead of 232–280 over 97–119.
- **It costs collections.** During the crews the app is at rest, so the give-back is on there too, and the collector ran
  about twice as often: 637 ms more by the second crew's end with the window (about 0.06 % of 17 minutes), 253 ms more
  minimised. On
  waking the heap grows back: 17 collections in the first minute against 3, 110 ms against 66. The frames' drawing in that
  minute was p95 4.1 ms against 3.6 and worst 32.5 ms against 17.1. That is one run of each on WARP, so it is not yet known
  how much of the worst frame is the give-back and how much is the run.
- **The same pixels.** Nothing that draws changed, and Studio's shots on the push's build (48167467924) passed with the switch
  off. With it on, only the collector's settings change.
- **Seen in passing**: the windowed runs, off and on alike, made 12–13 full collections by the second crew's end (G1 Old
  Generation, 699–740 ms) while drawing, where the minimised made none. Something asks for them while the window draws on
  WARP. It is not the give-back, and it is not looked into here.

**What the soak adds** (measuring only; built 2026-12-08 on the orchestrator's word, the give-back variant left to kai):
- **A crew is counted as a crew** (`perf/SoakCrews.kt`): it is over when its crew is (`CrewSnapshot.over`, or a limit), each
  leg's end and the crew's are said with the crew's id ("soak: crew 1 leg 2 ended · crew <id> · …", "soak: crew 1 ended ·
  crew <id>, 4 legs · …"), and a refused start is said and waited out. The summary lists private bytes leg by leg.
- **The live set**: a run's `"gc": "true"` puts `-Dneue.soak.gc=true` in the soak's `.cfg` alone. One full collection follows
  each crew's minute-after line, and another follows ten minutes of rest after the last crew, each with its line ("soak: the
  live set after crew 1, after a full collection · …"). The minute line's heap after the last collection is then the live set.
- **The rest, split**: a run's `"nmt": "summary"` puts `-XX:NativeMemoryTracking=summary` in the soak's `.cfg` alone. At each
  of those points the app says "soak: NMT read here, <point>" and holds still 15 s, and the runner's own `jcmd` reads NMT's
  summary from the app's JVM into `nmt.txt`. The app cannot read it from inside: its jlink'd runtime's DiagnosticCommand bean
  offers `JFR.configure` alone (measured on a runtime of the same modules: one operation, against 49 in the JDK), so the first
  run (48077019605) read none. The summary gives the JVM's own committed total and its kinds; private bytes less that total is
  what is not the JVM's, and NMT's own kind is what tracking costs.
- **A run named apart**: `"as"` names the artifact and the job, and skips the entry's verdict, so one entry's state (`"id"`,
  seeded as kai's) can be measured with another window or another flag without being held to that entry's budget.
- **The give-back variant** (`G1PeriodicGCInterval` with `MaxHeapFreeRatio=30`) is kai's to decide; the table above goes to kai.
- **The minute line** says the heap in use after the last collection: "heap committed C MB (after the last collection L MB)"
  (`DiagnosticSystem`, `com.sun.management.GarbageCollectorMXBean.getLastGcInfo`). It is a cheaper stand-in for the live set on
  kai's PC, with no forced collection, and it reaches kai only with a later release.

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

### 2.5b The class archive, on Windows (checkpoint 3)

The design (accepted 2026-12-08, Windows only):

- **The base archive** is dumped into the runtime the installer carries. jlink's own `--generate-cds-archive` needs the `java`
  launcher the image is stripped of, so the build JDK's launcher goes in for the dump and comes out again
  (`app/neue/build.gradle.kts`, the jlink task's last step; the build stops without it).
- **The launcher's options** (the package tasks only, never `run`): `-XX:SharedArchiveFile=$APPDIR/neue-<version>.jsa
  -XX:+AutoCreateSharedArchive`. The version in the name makes an update start from an absent file, the case the JVM handles
  itself: it writes the archive as that version's first run ends.
- **The app's care at every start** (`ClassArchiveCare`, core's `ClassArchive`): what the JVM did is read off its own flags,
  since it turns `AutoCreateSharedArchive` off once it has mapped the archive and sets `ArchiveClassesAtExit` when it will
  write one ("sharing" in `java.vm.info` alone is the base archive). Another version's archive is deleted; so is this
  version's when the JVM could not use it (its header garbage turns class sharing off altogether and AutoCreate with it; one
  made for other jars is passed over and never rewritten). The log says it once a start: "class archive: loaded (… MB)",
  "absent, written as this run ends", "not loaded, deleted (…)", "off (…)".
- **The way off, without a new build**: `<data>/class-archive-off`, or `-Dneue.classArchive=off` for one start (through
  `JAVA_TOOL_OPTIONS`). The app puts a *folder* at the archive's path; the JVM then neither reads nor writes one, and the app
  runs with no class sharing, as before. A mapped archive cannot be deleted on Windows, so it is set aside under another name
  and deleted at the next start. Taking the switch away removes the folder; the run after writes the archive again.
- Mac and Linux are left as they were: their launchers name no folder the app may write.

What the JVM decides, it decides at start (measured on Linux with JDK 21, and to be shown on Windows by the proof):

- **The write cannot be skipped from inside.** An exit that writes the archive cannot be told not to, by `System.exit` or by
  `Runtime.halt`. The writing exit took 2.2–2.5 s (a 77 MB archive) and 4.3 s (95 MB, after every page was visited) here,
  against 0.05 s for an exit that does not write. Every update and restart script waits for the old process (up to 60 s).
  The "closed" line is written before the write begins, so a write killed part-way (a shutdown) leaves the log reading as a
  clean end, and no crash is invented; the next start finds the file cut short (the JVM writes it again) or garbage (the app
  deletes it, and the start after writes it).
- **A folder that cannot be written.** The JVM does the dump's work at every exit and then ends with code 1, whatever the app
  does; nothing outside `$APPDIR` changes what it decides at start. The app checks the folder once an archive and says it;
  the per-user installer puts the app in `%LOCALAPPDATA%\NeueMasterTool`, the person's own.
- **A start that turns it off while the JVM is writing** ends that run with the write failing (code 1, said in the line),
  once: the folder of the way off already stands at the path.

Measured on Linux (the packaged app under Xvfb, 4 cores, software drawing; the base archive 13 MB):

| | first frame after the process began | anonymous memory 20 s after it |
|---|---|---|
| no archive (the base alone), the Builder with a deck, three starts | 3.66–4.92 s | 425–450 MB |
| the app's archive mapped, three starts | **1.74–2.07 s** | 425–431 MB |

The proof on Windows is `class-archive.yml` (dispatch `build-app.yml` with `soak: class-archive`): installers A and B, about
twenty starts, the writing exit after a crew, the update A→B through kai's own Update script (`Unattended.windowsManual`) with
A's exit a writing one, a garbage archive, a writing exit killed part-way, the folder denied, and what the upgrade and the
uninstall leave.

**The first proof proved nothing, and said why** (47994252740, on 5ede062f, green as a job; read 2026-12-08):

- **The installers carried no options.** Compose sets the package tasks' `launcherJvmArgs` with `set(…)` in each task's own
  configuration, which runs after any `configureEach`, so the `addAll` there was replaced: no `-XX` line in the installed
  `.cfg`, no archive written, no "class archive:" line (the care says nothing with none configured). The base archive was
  dumped (11 MB). Fixed: the options are added once the task graph is ready, and each package task refuses to run without
  them. Shown on Linux with `-Pneue.classArchive=true` (`createDistributable`: both `java-options` lines in the `.cfg`).
- **The proof acted on the launcher, not the app.** jpackage's launcher runs the app as a second process: the launcher read
  1 MB private and had no window; the app's log named another pid (A's update start: the script waited on 17204, the app was
  18032). No close reached an app, each was left after 180 s, and 27 ran side by side writing one log; their timings and
  memory are not measurements, and the "unclean end" entries were written while they still ran. The update script waited
  for the launcher, which never ended, so B was never installed (the uninstall's 1605). The proof now finds the app by the pid
  its log names, closes, measures, kills and waits on it, ends anything left from a start before the next (said in its
  notes), and hands kai's own Update the app's pid, as the app does.

**The second proof, a real one** (48017205923, on 40f65772; read 2026-12-08). The launcher carries both options, the runtime
its 12 MB base; 33 starts, each closed by its window (code 0, "closed" written) but the cases meant otherwise, and **no crash
entry in any**. A→B through kai's own Update script waited on the app's own pid (7620, as A's log names it; the launcher was
another), installed B, and B wrote and then loaded its own archive (A's gone with the upgrade). The writing exit took
3.4–5.7 s (an ordinary one 0.8 s), well inside the 60 s every script waits; a kill 300 or 1200 ms after "closed" left no
crash entry and the next start wrote the archive again; the folder denied ended each run with code 1 and no crash entry, as
foreseen; the uninstall left nothing. On this runner (WARP, so the first frame includes WARP's own start):

| start | first frame | private |
|---|---|---|
| no archive (the way off; 1.2.21 as it is) | 6.3–7.0 s | 757–771 MB |
| the archive loaded | 3.0–4.9 s | 888–905 MB |
| **the start that writes it** (none yet: the first start of every version) | **23.2–23.8 s** | 780–915 MB |

So it saves about 2.5 s on an ordinary start, **costs about 16.5 s on the first start after every update**, and **about 140 MB
private on every run**. The slow start is the JVM's dynamic-dump mode, everything in that run about 3.4 times slower (from
the log to the renderer 5 s against 1); the memory is the archive held privately (on Windows with the relocation JDK 21 does
by default, a reading not yet measured apart). For kai, who updates often, leaves the app open for hours, and whose 1.2.18
died of native memory, that is likely a loss as built. Measured next if it goes on: `-XX:ArchiveRelocationMode=0` (does the
archive map shared, and the 140 MB go?), and the archive written outside kai's first start (the update script running the
new build once, before starting it for kai).

Three defects it found, for that work: HotSpot writes the archive read-only, and Windows refuses to delete a read-only file,
so every delete the care makes fails (AccessDeniedException; the way off's set-aside 87 MB stayed until the upgrade); the
proof's garbage case could not write its garbage for the same reason and tested nothing; and once a folder is marked
unwritable, the start's line keeps saying so after it is writable again (`ClassArchiveCare` never probes it a second time).

**Rejected for checkpoint 3 (the orchestrator, 2026-12-08), and off unless a build asks for it (`-Pneue.classArchive=true`).**
It comes back only if a variant measures with no memory cost and no slow start. The first variant, measured by its proof:

| `-XX:ArchiveRelocationMode=0` (48030399016, on 890da73b) | first frame | private |
|---|---|---|
| no archive (the way off) | 6.8–7.2 s | 762–774 MB |
| the archive loaded | 3.9–5.2 s | 891–911 MB |
| the start that writes it | 24.0–24.1 s | 766–953 MB |

The same as without it: about 130 MB more on every run, the slow first start unchanged. The JVM took the option (it refuses
to start on one it does not know); whether Windows let the archive map where it was dumped, or it was relocated anyway, the
report cannot say, and it makes no difference to the bar. The other variant (the update script writing the archive before
kai's start) can move the slow start to where nobody waits, an overnight update by the operator, but it does nothing for the
memory, so it cannot meet the bar either and was not run.

### 2.7 Where the memory goes (kai's 1.2.21, and the same configuration measured on Linux)

**kai's PC, 1.2.21** (logs/neue.log through Claude at your desk, read by the orchestrating session, 2026-12-08; Windows 11,
Direct3D, the Builder, Chessy at 132 and 168 dp): at its start 365 MB private; a minute in, **1,090 MB private** (working set
735) with the JVM's heap committed 206 MB and non-heap 132 MB, 104 threads, 2,399 frames that minute; then 1,085 MB and **0
frames a minute** at rest, 41 threads. So about 750 MB private is not the Java heap or its metadata.

**The same configuration on Linux** (`tools/perf/memory-linux.sh`: the packaged app under Xvfb at 2560×1380, kai-desk-idle
seeded as the soaks seed it, the JVM's Native Memory Tracking on; 2026-12-08, this container, software drawing):

| 60 s after the start | MB |
|---|---|
| anonymous resident (the process's own memory) | 563 |
| the JVM's own, by NMT (committed) | **358** |
| — the Java heap | 148 |
| — metaspace and class space | 81 |
| — GC structures (G1's remembered sets, bitmaps) | 45 |
| — symbols | 34 |
| — compiled code | 27 |
| — thread stacks (110 threads) | 10 |
| — the rest (compiler, internal, arenas, NMT itself) | 11 |
| **native, not the JVM's** (Skia: its surfaces at 2560×1380, glyph caches, decoded card art; fonts; the C library's arenas) | **≈205** |

Three minutes in: 558 MB anonymous, 0 frames a minute, 44 threads. The JVM's numbers line up with kai's (heap 206 against
148, non-heap 132 against 114, which is metaspace, class space and code). **So on kai's PC about 440 MB is the JVM's, and
about 650 MB is native outside it, against about 205 on Linux in software: roughly 450 MB more sits with the Direct3D path**
(the driver's own pools, Skia's GPU context and its resource cache, the swap chain's buffers, uploads of card art). That
last figure is an inference from two machines, not a reading of kai's; nothing on Windows says how it splits.

What would settle it, cheapest first:
1. **kai's desk once in software drawing** (`NeuePreferences.renderer`, Settings or the operator; a restart, two minute lines,
   then back): the difference in private bytes is the Direct3D path's share on kai's own machine and driver.
2. The Windows soak with `-XX:NativeMemoryTracking=summary` and a `jcmd` at each sample: the JVM's part exactly. A hosted
   runner's Direct3D is WARP, a software rasterizer inside the process, so the rest there is WARP's, not a GPU driver's.

Two things in the code bear on it:
- **Decoded card art** goes through Coil (`NeueCard`'s `AsyncImage`) into Skia bitmaps, outside the Java heap. Its memory
  cache is `maxSizePercent(0.25)` (`builder/…/ImageLoading.kt`), which on the desktop is a quarter of the JVM's maximum heap:
  about 1 GB on kai's 4,096 MB. The Builder at rest holds far less than that (each card's art decoded at its drawn size), but
  nothing stops it growing to that as pages and decks are visited.
- **G1 keeps the heap it grew to.** Without `G1PeriodicGCInterval` (JEP 346: off unless set), an idle G1 returns committed heap
  only when a collection happens to shrink it, so a spike (a crew, a download, a search) stays in private bytes at rest. That
  fits the crews' growth "partly released after" (§2.2d). **A periodic collection alone does not give it back** (measured in
  §2.2j): a collection shrinks the heap only when more than `MaxHeapFreeRatio` (70 %) of it is free, so it needs that ratio
  lowered too. It changes no pixels, but it is a JVM behaviour that wants a soak before and after.

**The updater does not hold a download in memory.** Both the bar's Update and the operator's `desk_update` (the kept installer
and the new one, `h.updates.fetch`) go through `NeueUpdates.download` → `httpDownload`, which streams the body into
`<installer>.part` in 64 KB pieces (`platform/Download.jvm.kt`, `java.net.http` with `BodyHandlers.ofInputStream()`; Android's
`HttpURLConnection` the same way) and renames it when whole. The 1,485 → 1,642 MB on 1.2.20 while about 190 MB came down is
therefore not the file. Read beside it: whether the heap committed rose by as much in the same minute lines (the HTTP client
allocates a buffer per chunk read; G1 grows the heap for that garbage and keeps it, as above), and what else ran while it
waited for work to settle.

### 2.6 What was fixed in Part 2, and what remains

| | State |
|---|---|
| F1: the deck no longer recomposes whole while a card is carried | Fixed; the same pixels (§2.3) |
| Start-up lines in the log: "first frame drawn, N ms after the process began", "the pool on screen, N ms after the log began" | Added, so kai's own start can be read |
| The screen count for Present polled every 5 s on every page; the desk's Wi-Fi check every 30 s | Fixed: counted only while Present is open or slides are up; the desk's network looked at once. Measured again at rest: the UI thread wakes 6 times a minute (was 18), Swing's timer thread 4 (was 24); no change on screen |
| A class-data archive for starts (halves a start in a measured run) | Built for Windows and proven to work (§2.5b); it costs 16.5 s on each version's first start and 130–140 MB on every run, with or without `ArchiveRelocationMode=0`, so it was rejected for checkpoint 3 and is off unless a build asks (`-Pneue.classArchive=true`, 419d90b2) |
| Where the ~750 MB private beyond the JVM goes on kai's 1.2.21 | Measured on Linux in kai's configuration (§2.7): about 205 MB native there, so roughly 450 MB more with Direct3D on kai's PC; kai's desk in software for one restart would split it |
| Chessy's takeover asked for every vsync while its question waited | Fixed: the loop stops at the clock's end; the law reads loops without braces (§2.2e) |
| The studio's rest settle opened inside a slide's crossfade or the lean on a slow runner | Fixed: bounded in the studio's frames (§2.2f) |
| ~320 frames a minute at rest on a first install | Fixed: the HD art sweep's ticker waits for someone present (§2.2g) |
| Chessy fell asleep and typed her line at rest (her mind's beat ran on the wall clock) | Fixed: her mind holds with her room and takes up where she was (§2.2h) |
| The walk's camera rule failed healthy takes on a quiet emulator | Fixed: held to what an emulator can tell; the CPU's share is kai's PC's question (§2.2i) |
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

## 3. The language question (the decision's material, 2026-12-08)

The full study is `docs/perf/LANGUAGE.md`: the engine in Kotlin and in Rust, the collector's pauses, every option. This
section is the material for kai's decision in one place, with what has been measured since. **m** = measured (the run or test
is named), **e** = estimated (how is said).

### 3.1 What was measured, and what the language caused

| Problem | Measured | Cause | The language's part |
|---|---|---|---|
| 1.2.18 grew to 52 GB and died 17 times | m: 6.0 MB a second at rest on kai's PC; `ChessyMeshLeakTest`: 84,288 KB for 2,000 `drawVertices` calls, none since the fix | a leak in Skia's C++ under a Java call (Skiko 0.144.6) | **none**: native drawing code; anything that draws through Skia can have it |
| Frames with nobody there | m: 33+ a second on 1.2.18, about 235 a second on 1.2.20 (the cursor); 0 a minute at rest on 1.2.21 (kai's minute lines) | loops that never rested, the cursor's clock | **none**: app design, fixed |
| Memory a crew leaves | m: 70–90 MB a crew on kai's PC (1.2.20). On the runner the live set is flat at 80–81 MB after every crew, the heap G1 keeps is 256–294 MB, and native memory held by dead objects goes at a collection (§2.2j: 48077019605, 48089193633) | the collector keeps committed heap; Java objects hold native drawing memory until they are collected | **yes, the runtime's**: a collected runtime frees late, Rust frees when a value is dropped. The JVM's own settings answer most of it (§2.2j's proposal: about 260 MB back at rest on the runner after crews, e from the measured parts) |
| The memory floor | m: beyond the heap, the JVM's native memory is 95–106 MB, and its metadata and code 130–137 MB (NMT, 48089193633). The engine benchmark's process is 453–578 MB for a job Rust does in 34–36 MB (`LANGUAGE.md` §8) | the JVM itself | **yes**: about 230 MB the JVM carries whatever the app does (m), plus the heap it keeps |
| Searches bog the PC down | m: 44 KB allocated an engine move, the text key 45 % of a search. The structural key: 1.56 times the moves a second, half the allocation (1fb9a04) | the algorithm | **mostly not**: the same key costs the same in Rust (m). Rust's physics is 1.1–1.9 times as fast (m) |
| Pauses during a search | m: G1, 34 pauses in 24 searches, median 17.9 ms, worst 40.3 ms. Generational ZGC: worst 0.05 ms, at about three times the heap | the collector | **yes, the runtime's**. A JVM flag answers it, at a memory cost |
| Cards stutter | m: Compose's own work 14 ms crossing onto a card (the inspector) and 10.7 ms carrying one (F1: 1.8 ms); the inspector's lookup of a new card 8.8 → 4.5 ms median (7d727b3). kai's PC drew about 235 whole frames a second on 1.2.20, so a frame there costs at most about 4 ms (m, an upper bound from the count) | screens recomposing too much; every frame repaints the whole window, by Compose's design | **no** for the spikes (app code). The whole-window repaint is the toolkit's, and cheap on kai's card |
| Opening is slow | m: first frame 3.3–3.5 s (Linux, packaged), 6.3–7.2 s on a Windows runner (WARP's own start included). About half is class loading: with an archive, 1.5–2.1 s on Linux and 3.0–5.2 s on Windows | the JVM loading and checking classes | **yes, the runtime's**: about 2 s of a start (m, Linux). The archive that removes it cost 16.5 s on each version's first start and 130–140 MB on every run (m, §2.5b), so it was rejected |

**So the JVM caused four measured things:**
- a floor of about 230 MB;
- the heap it keeps and native memory it frees late, about 260 MB at rest after crews on the runner (e);
- collector pauses of 18–40 ms during searches;
- about 2 s of each start.

It caused none of the crash, the frames at rest, or the stutter's spikes.

### 3.2 The three options

The UI toolkit assumed for a full rewrite is **Slint**. It is the one Rust toolkit that today covers Neue's three places: the
desktop, Android and the browser (WebAssembly). It has its own renderers, Skia among them. It was not measured here.

| | A. Kotlin and Compose, with the fixes | B. Kotlin with a Rust engine and search | C. A full Rust rewrite on Slint |
|---|---|---|---|
| **Memory at rest** | m: about 1,230–1,255 MB private on kai's PC (1.2.21, Settings, two Chessy faces). §2.2j's proposal would give back about 260 MB after crews (e, from the runner's parts; kai's yes needed). The floor of about 230 MB stays (m) | e: unchanged. The engine does not run at rest; the floor, the kept heap and the drawing memory are the window's and Ai's, which stay Kotlin | e: about 700–750 MB on kai's PC instead of 1,255. That is today's private less the JVM's heap (288, m), its metadata and code (148, m) and its other native memory (about 100, m on the runner). The drawing memory (Skia, the driver, decoded card art) stays |
| **Frame cost** | m: a frame costs at most about 4 ms on kai's card. The spikes are fixed screen by screen (F1, the inspector's lookup) | e: unchanged; fewer collector pauses while a search runs | Not measured. The pixels to paint are the same, and Slint's renderer replaces Compose's composition. With a frame already under about 4 ms on kai's card (m), there is little to win there |
| **Start-up** | m: 3.3–3.5 s (Linux). e: JDK 25's ahead-of-time cache (JEP 483, JEP 515) is the next way to cut class loading. It needs a JDK upgrade and a proof like the archive's, with its first-start and memory costs measured | e: unchanged, plus loading a native library | e: a native start of a fraction of a second, plus reading the pool and preferences as today |
| **The engine's speed** | m: 50,524 engine moves a second. The next ceiling is the interpreter's allocation (m, the profile) | m: the ported slice 1.1–1.9 times (physics) and 1.9 times (the structural key). e: a whole search 1.4–2 times, since the effects interpreter is not ported (Amdahl on the measured shares) | e: about twice, from the slice's ratios |
| **What it costs** | Changes one at a time; nothing rewritten | The engine is `core/duel`: 40,549 lines (m), with 19,841 lines and 887 tests of its own (m). What a search needs is about 25,000–30,000 of them (e). Also a JNI or FFM boundary with a call back for every choice the engine asks (`Chooser`, the Shortcut window), and native builds for Windows, two Macs, Linux and three Android ABIs | Everything: about 308,600 lines of program (m: `:core` 163,373, `:neue` 117,652, `:table` 16,736, `:studio` 6,511, `:builder` 2,798, `:guest` 774, `:androidApp` 736) and about 114,400 lines of tests, 5,436 tests (m). Every library replaced: Compose and its Android host, the foil's Skia shaders, CameraX, ZXing, Rhino, JavaCV and FFmpeg, ONNX Runtime, the Anthropic SDK, Ktor, SQLDelight, kotlinx.serialization, whisper-jni. The Android app (`androidMain` 3,096 lines) and the browser's table (`:table`) rebuilt on Slint's Android and WebAssembly backends |
| **Risk to stored data** | Lowest: every change is held by the existing tests and `OldDataTest` | The duel log, replays, puzzles, maps and combos get a second reader and writer, in another language | Highest. About 744 `@Serializable` declarations (m, a count), the SQLite schema at 4, the `.ydkx` payload kept as equal JSON, and the 117 `OldDataTest` cases of older shapes (m), all read again by new serializers whose defaults and unknown keys behave differently. A mistake is kai's progress lost on an update |
| **Risk to the three platforms** | None new | The browser (the Lounge's guest) keeps the Kotlin physics, because the Lounge allows no npm or bundler. So **two engines must agree for ever**: every rule change made twice and proven equal. The trace harness shows it can be done (11,959 tables equal, m), not that it stays done. The law tests do not read Rust | Slint's Android and web backends are younger than its desktop (e). Master UI's law tests, the family cursor, the foil, Chessy's mesh and the duel table's portability would all be built and proven again |

### 3.3 The recommendation, judged on the finished program over years

**A: stay with Kotlin and Compose, keep fixing what is measured, and use the JVM's own levers for the four things the
runtime causes:**
- **The memory it keeps:** §2.2j's rest proposal, a periodic collection and a lower free ratio at rest, on kai's yes.
- **The pauses:** ZGC behind a preference on kai's PC, its memory read first.
- **The start:** JDK 25 LTS and its ahead-of-time cache, proven as the class archive was, its costs measured before it ships.

**Why:**
- **What only a rewrite buys:** a floor of about 230 MB and about 2 s of each start (both measured), and probably most of the
  kept heap.
- **What it costs:** every line, every test and every reader of kai's stored data written again. Over years that is the
  largest risk there is to what kai has built up in the app.
- **B** buys engine speed, about twice on its measured slice, at the price of two engines for ever, because the browser
  keeps Kotlin's. It does nothing for memory at rest, frames or start-up.

**Reopen the question if any of these is measured on kai's machines:**
1. **The engine.** A Rust port of the engine as it then stands, with the structural key in both, does **three times**
   Kotlin's engine moves a second or more.
2. **The window.** With F1, F2 and Settings fixed, *Show frame times* puts Compose's own work above **one frame of kai's
   display** (4.2 ms at 240 Hz) at the 95th percentile while hovering or carrying.
3. **Memory.** With the rest proposal shipped, private bytes **still rise for days** at rest.

## 4. A night of the Rust app

What the rewrite is for is a night like the one of §1 that ends as it began. `tools/soak/night.py` gives the Rust app one: the program
as it ships, opened on a folder of its own with a made-up pool of 14,000 cards, every card's picture kept there, a deck, and no network.

- **In every quarter of an hour** the pages are turned for five minutes with the system's own keys, pointer and wheel, each moved over,
  scrolled and searched, and then nobody is there. Chessy is in Ai's panel in one round, Ai in the next, and the panel is shut in the third.
  Every key is sent only once the app's window is seen in front, and the night ends where it will not come.
- **For the third hour** a crew works against a made-up model on the same computer (`tools/soak/model.py`), begun through Claude's door,
  and another where one ends. The panel is shut then: with the keys in Ai's box an Escape is a person's own Stop, which ended the crews
  of the first nights within seconds.
- **For the last hour** the app stands behind another window and nothing is done at all. Then it is closed.

A night is 300 minutes, and a shorter one is the same made smaller. Everything is read from the app's own minute lines, and it **fails**:

| When | Why so |
| --- | --- |
| Private memory rises more than 30 MB over the second half, by a line through the minutes at rest | On Linux it rose by 4 there. Kotlin's leak at rest was 6 MB a second: 54,000 MB. One of 12 MB an hour is found |
| It rises more than 10 MB in the last part | Nothing is done then, so nothing should be kept. On Linux it rose by nothing |
| It climbs more than 12 MB an hour while the app is used: a line through the last minute of each round's rest, before the crew and again after it, that comes to more than 10 MB | A leak only of what is used is flattened by the still last hour. On Linux the last six rounds before the crew all ended on 173 MB |
| The crews leave more than 36 MB behind | Five on Linux left 21: 16 came with the first, and about 1 with each after it, so ten in an hour should come to some 26. 40 MB never let go in the crews' hour is told |
| A frame is drawn at rest | From 130 seconds after the last touch: the app is awake for a minute, and a line counts the minute before it. While a crew works its words are drawn, so those minutes are not counted. World is never left on show, for its clock is drawn as each minute begins |
| The log does not end in "closed", or the app ended by itself | |
| The log misses a single minute, or a minute does not say its frames | It writes one each 60 seconds, to the second, in all of the nights here. A hang writes nothing, and what is not said is not nought |
| A round showed another page than was turned to or drew nothing, the crews asked the model less than once in ten seconds, a task of theirs failed or was cut off, fewer than one a minute was done, something was refused, or nothing stood in front of it | A night in which nothing happened proves nothing |

`tools/soak/night-linux.sh` runs it here, and `rust-soak.yml` on Windows or Linux, started by hand. `tools/soak/test_night.py` has what the
reading passes and refuses.

**Linux, 24 December 2026** (four processors, 1600 by 900, drawn by the processor):

| Minutes | Private MB: first, most, last | Rise in the second half, and in the last part | Crews, and what they left | Frames at rest | Frames in the busiest minute |
| --- | --- | --- | --- | --- | --- |
| 30 | 165, 179, 179 | 10 and 0 MB | 2, 12 MB | 0 in 3 minutes | 3,822 |
| 120 | 168, 192, 192 | 3 and 0 MB | 5, 21 MB | 0 in 30 minutes | 4,122 |

The longer one gained 1 MB in use before the crews and nothing after them. It failed all the same: four of 46 tasks were cut off by the
night's own Escape, in the two rounds in which it opened Ai's panel over a crew at work. It leaves it shut now.
With no leak and 15 MB of chance in each round, the line through its use fails about one night in eight (the review's count). If Windows
shows such a spread, compare like rounds with like.

Windows ran it for five hours on 25 December and passed: [what each system held](release/NIGHT.md). A runner has no graphics card. The Rust app draws by the processor on every desk, so that is how it draws
on kai's too.
