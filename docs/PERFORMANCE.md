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
- **Held** awake past that while something shows work or plays by itself (`perf/AppWork.showsWork`):
  - Ai answering, a crew, Heavy Swarm, a study, an Ai vs Ai match;
  - talk mode, speech aloud, the microphone;
  - the takeover, Chessy's room.

  Held only until **ten minutes** after the last input. Crews run all night with nobody there.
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
