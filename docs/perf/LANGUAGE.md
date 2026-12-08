# Should Neue be rewritten in another language?

kai, 2026-12-07: "Is this something we can change by switching to a different coding language? I'm open to Rust if it means
the program will run better for the long term. I plan on using this for a very long time." And later: "the time to
production should not hinder the decisions on quality of the final product."

This is the answer. It is judged on the quality of the finished program over many years, not on how long the work takes.
Every number says how it was measured and can be measured again (§11). Answers (a)–(d) are §3–§6; the recommendation and
what would reopen it, §7.

## 1. The answer

**Stay with Kotlin and Compose, and keep fixing what is measured. Do not rewrite Neue in Rust, and do not port the engine
to Rust now.**

Every one of kai's three complaints was traced to a cause, and each cause is in what the program does, not in the language
it is written in. Each is fixed, or has a measured fix next, keeping every pixel and every stored file as it was:

- **The PC bogging down** was a leak in native drawing code (fixed in 1.2.19) and frames drawn with nobody there (the faces
  in 1.2.19; zen, four ambient loops, Chessy's copies and an open gift since). At rest Neue now asks for no frames, and the
  studio holds every page to that in CI.
- **Searches** allocated a gigabyte a second, half of it to build a text key for every table. Built field by field instead,
  in Kotlin, a search is 1.56 times as fast and allocates half as much (§8). A faithful Rust port of the old algorithm was
  not faster at that step at all.
- **Cards stuttering** is every frame repainting the whole window, plus two screens that recomposed far more than they
  needed. The carry's spike is gone (F1). The hover's is next (F2). A Rust interface would repaint whole frames too.
- **Opening** is mostly the JVM loading classes for the first time. Its own class archive halved a start in a measured run
  (3.3 s to 1.5 s). A native program would start faster still, by about a second.

Rust's real edge is about two times on the engine's own work (§8), and a smaller memory floor. Against that, Rust for the
engine means two engines that must agree for ever, one of them out of reach of the law tests and the stored-data rule (§6).
Judged on the finished program over years, that is the larger risk to quality.

**What would reopen it** is in §7: three things measured on kai's own machines, each with a number.

## 2. What kai feels, and where it comes from

### 2.1 "The whole PC bogs down"

| Cause | Measured | The language's part | State |
|---|---|---|---|
| Neue 1.2.18 grew 6 MB a second at rest, to 52 GB, and died 17 times | Skiko 0.144.6 leaks 2 bytes an index on every `drawVertices`. Chessy's face drew through it every step. `ChessyMeshLeakTest`: 88 MB for 2,000 calls, none after the fix | None. A bug in C++ under a Java call; any toolkit with native code can have one | Fixed (1.2.19) |
| The window drew 33+ frames a second all night | The faces' and breathing squares' loops never rested | None. App design | Fixed (1.2.19, `Ambient`) |
| Zen, four ambient loops, Chessy's copies and an open gift still drew with nobody there | Studio: zen at every vsync, minimised or not; a gift with a picture at every vsync | None. App design | Fixed and held at 0 by the studio (`PERFORMANCE.md` §2.2) |
| A search allocated 44 KB an engine move, about 1 GB a second | `EngineProfileTest`. 56 % of it was the text key | Algorithm. The same text key costs the same in Rust (§8) | Halved: 22 KB a move (the structural key) |
| The collector stops every thread, the window's too, during a search | G1: 67 pauses in 24 searches before, median 22.9 ms, worst 39.6 ms; 34 now, median 17.9 ms, worst 40.3 ms | Partly. Generational ZGC removes them (worst 0.05 ms) at a large memory cost (`PERFORMANCE.md` §2.4a) | Fewer; the worst stays until a collector is chosen |

### 2.2 "Cards stutter"

Measured in the studio at 1920×1080, in kai's look (`PERFORMANCE.md` §2.3).

- **Every frame repaints the whole window.** Compose Desktop has no partial redraw. Even a pointer move over blank paper,
  where nothing recomposes, costs a whole repaint. On kai's PC Skia paints with the graphics card (Direct3D); how long that
  takes there is not yet measured (the minute line now carries frames drawn, and *Show frame times* each frame's time).
  Most GPU interfaces draw whole frames too; browsers are the exception, with layers and damage tracking.
- **Compose's own work spiked on top.** Most pointer moves cost 0.5–2 ms of composition and layout. Crossing onto a new card
  while hovering costs 14 ms (53 ms worst), because the inspector rebuilds (F2, next). A carried card crossing into a new
  cell cost 11 ms, because every card recomposed; F1 made it 1.8 ms, 6 ms at worst. Ai's face asked for every frame as the
  pointer moved (IMPROVEMENTS #41): fixed, 120 frames in a 2 s sweep down to 41.

### 2.3 "Opening things is slow"

Measured in `PERFORMANCE.md` §2.5. The packaged app shows its first frame 3.3–3.5 s after the process begins (Linux, Xvfb).
With an archive of the app's classes made once and mapped at each start (AppCDS, on a full JDK), the same start takes
1.5 s. So more than half of a start is the JVM loading and checking classes for the first time. The packaged runtime needs
a build step before it can use one (`PERFORMANCE.md` §2.5); it is the next start-up change, proved on Windows first. JDK 24
and 25 add an AOT cache that goes further (JEP 483, JEP 515). Settings, the slowest page to open, builds 6,748 composables at
once; it will build a section when it is first shown.

## 3. (a) A full Rust rewrite, complaint by complaint

| Complaint | What a rewrite would improve, measured | What it would not |
|---|---|---|
| **The PC bogs down** | The engine's own work about twice as fast at best (§8): today's 992 ms median search would be about 500 ms. A memory floor of tens of MB for the engine where the JVM holds 450–580 MB (§8). No collector pauses | The leak that killed 1.2.18 was native drawing code; a Rust interface on Skia or a GPU driver can leak the same way. Frames at rest were app design, already fixed. The search's algorithm: the structural key gave 1.56 times in Kotlin, as much as the Rust physics port gave |
| **Cards stutter** | Nothing measured. Compose's spikes come from how screens are composed, and are fixed in Kotlin (F1: 10.7 → 1.8 ms) | Whole-window repaints: Rust's GPU toolkits (Slint, iced, egui) repaint the window each frame too, and the pixels to paint are the same |
| **Opening is slow** | A native start: a fraction of a second, against 3.3 s today and about 1.5 s with a class archive. So about a second a start | The data a start reads (the pool, the art library, preferences) is the same work in any language |

And what it would cost the program itself: about 294,000 lines and 105,000 lines of tests written again, every library
replaced (Compose and the Android toolkit, Skia shaders for the foil, CameraX, ZXing, Rhino, JavaCV, ONNX Runtime, the
Anthropic SDK), and every stored shape read again by new code (§6).

## 4. (b) A Rust engine only, where Neue runs

The engine (`DuelRules`, `FxEngine` and its interpreter, `TurnSearch`, the Mapper) would be Rust; the window, Ai and the
pages stay Kotlin.

| Where | What would improve | What it costs |
|---|---|---|
| **Desktop** (Windows, two Macs, Linux) | Searches about twice as fast at best: the physics 1.1–1.9 times (§8), the structural key 1.9 times; the interpreter is not ported and not measured. Fewer allocations, so fewer pauses from the engine | A library per platform in each installer, called through JNI or the Foreign Function & Memory API. Every decision the engine asks (`Chooser`, the Shortcut window) becomes a call back across the boundary. The engine's tables, scripts and facts are marshalled or kept in Rust. The window, its frames and opening are unchanged; the JVM floor stays |
| **Android** | The same engine work, through the NDK | A `.so` per ABI (arm64-v8a, armeabi-v7a, x86_64) built by `cargo-ndk`. ART's collector and compiler differ from the desk's JVM; the gain there is not measured |
| **The browser** (the Lounge's guest) | Nothing it needs: the guest draws views the host sends | The guest runs Kotlin compiled to WebAssembly and uses the physics for its views. A Rust engine there is a second WebAssembly module joined through JavaScript, and the Lounge forbids npm modules and bundlers. Or the browser keeps the Kotlin physics, and two engines must agree for ever |

## 5. (c) Kotlin's ceiling after the fixes, and what to measure later

| | Before Part 2 | Now, or once the change is made | Measured how |
|---|---|---|---|
| Frames at rest | Zen, ambient loops, copies, gifts at every vsync | 0 on every studio page | `tools/budgets.json`, CI |
| A turn search (reference table, 50,000 moves) | 23,308 moves a second (JFR on), 44 KB a move | 45,361 a second (JFR on), 22 KB a move; 50,524 without JFR | `EngineProfileTest` |
| Collector pauses in 24 searches | 67, worst 39.6 ms | 34, worst 40.3 ms; ZGC would make them 0.05 ms for about three times the heap | JFR |
| A carried card crossing a cell | 10.7 ms of Compose's own work | 1.8 ms, 6 ms worst | studio `--perf=pointer` |
| The hover crossing onto a card | 14 ms | F2 is next | studio `--perf=pointer` |
| A cold start to the first frame | 3.3–3.5 s | about 1.5 s with a class archive, once shipped | `starts-linux.sh`, the log's first-frame line |

Where a search's time goes now: the key about 17 % (it was 45 %), and the rest the effects interpreter, the physics and the
maps and lists they copy (`IntTable.slot`, `HashMap.putVal` and `putMapEntries` lead the profile). That is Kotlin's next
ceiling, and it is again about what the code allocates, not about the language.

What to measure later, on kai's own machines, to know whether the ceiling is reached:

1. **The minute line** (`logs/neue.log`, `desk_status`): private bytes over days with the app open and nothing running
   (flat, or rising), and frames drawn in a minute at rest (0).
2. **Show frame times** while hovering and carrying across the deck, once F2 ships: Compose's own work at the 95th
   percentile against the display's frame (6.9 ms at 144 Hz).
3. **The first-frame line** of each start, once the class archive ships.
4. **Engine moves a second** in a Mapper run and a Search seat, with the collector's pauses beside them.

## 6. (d) The cost that is about quality, not time

- **Two engines kept identical, for ever.** The browser keeps the Kotlin physics, so a Rust engine on the desk and Android
  would be a second engine, not a replacement. This study had to build the harness that keeps two engines honest: the same
  11,959 tables replayed by both, every one hashed equal. Every rule change, every new card's effect, every fix would be
  made twice and proven equal each time. A difference between them is a duel that plays one way on the host and another
  in a guest's view.
- **The law tests.** Fourteen law tests read the Kotlin sources and hold the app to its rules: what the UI may draw, how
  loops rest (`AmbientLoopLawTest`), where Ai may act, what the operator may touch, how the browser build stays portable.
  Code in Rust is outside every one of them unless each is rewritten as a Rust lint.
- **The stored-data rule.** Every shape an older build wrote must be read by every later build (`core/compat/OldDataTest`).
  A Rust engine reads and writes the duel log, replays, puzzles, maps and combos: each format would have a second reader and
  writer, held to the first by tests across the two languages. A full rewrite would read every stored shape again, from
  scratch.
- **The tests themselves.** 5,125 tests hold kai's data and rules true. A rewrite starts without them.

## 7. The recommendation, and what would reopen it

**Kotlin and Compose, fixing what is measured**, in the order the measurements give: the structural key (done), the
inspector (F2), Settings built a section at a time, the class archive on Windows, and a collector chosen on kai's PC behind
a preference once the leak is confirmed gone. No Rust engine.

Reopen the question if any of these is measured:

1. **The engine.** A Rust port of the engine as it then stands, the structural key in both, run on the same searches with
   the same engine moves and tables asserted equal, is **three times** Kotlin's engine moves a second or more. Then a Rust
   engine for the desk and Android, the browser keeping its views from the host.
2. **The window.** On kai's PC, with F1, F2 and the rest fixes shipped, *Show frame times* shows Compose's own work (not
   the GPU's) over **6.9 ms at the 95th percentile** while hovering or carrying. Then the toolkit is the question, and Slint
   or a Skia shell would be measured against Compose on kai's machine.
3. **Memory.** On kai's PC the minute line's private bytes **rise for days** with the app open and nothing running, after
   the leak fix and with the collector chosen. Then the JVM's floor is the question: a smaller heap first, then a native
   image of the desktop app (option E).

## 8. The benchmark: the engine in Kotlin and in Rust

### What was compared

The duel search (`TurnSearch`) on the reference table (`FxRef.full`) spends its time like this. These are JFR samples over 24
searches of 50,000 engine moves each, the JIT warmed for 30 s first (`EngineProfileTest`):

| Part | Share of search time |
|---|---|
| The memo key: a canonical text of the table, hashed (`TableKey`) | 39 % (45 % with what it calls) |
| The effects interpreter (`FxChain`, `FxSteps`, `FxFilters`, `FxRules`) | 30 % |
| The physics: the table's model and its rules (`DuelRules`, `DuelState`, `CardMap`) | 17 % |
| Choices, inert cards, the search itself, the fold, move lists, the value | 14 % |

The search ran 23,308 engine moves a second and kept 10,952 tables a second.

The slice ported to Rust is **the physics and the key**: more than half the search's time. The physics is ported line for
line, about 1,200 lines of Kotlin in `DuelRules`, `DuelState` and `CardMap`, as about 1,500 lines of Rust
(`tools/perf/duel-physics`). It keeps the same design as the Kotlin:

- Tables are immutable values that share what a move leaves alone. Kotlin's `copy` keeps each unchanged field; Rust's clones
  the field's `Rc`.
- Each table carries a place index, built from the table it was made from. It is compared by identity where Kotlin uses `===`.
- Cards sit in the same `CardMap` with the same slots.
- Kotlin's `Random(seed)` is reproduced bit for bit, so a shuffle deals the same cards.
- The key is the same canonical text, hashed the same way.

The work is the same in both. `EngineTraceTest` records 400 seeded walks of the engine over the reference table: 11,959
engine moves and 28,638 actions of 15 kinds, with the table each walk starts from. Both languages replay every action from
the same tables.

**The port is faithful.** After every one of the 11,959 moves, the Rust table's canonical text hashes to the same 64 bits as
Kotlin's. Not one differs.

### Results

Machine: this container, 4 cores, Linux. Kotlin on OpenJDK 21.0.13 with G1, warmed for 20 s on each measure. Rust 1.97 in
release mode, with LTO. Medians of 20 passes, in three alternating rounds; the machine is a shared VM and its speed drifts,
so ranges are given.

| Measure | Kotlin (JVM) | Rust, system allocator | Rust, mimalloc |
|---|---|---|---|
| Physics, actions a second (median of the rounds; all rounds) | 865,000 (594,000–1,019,000) | 934,000 (898,000–1,442,000) | 1,650,000 (1,124,000–1,853,000) |
| Bytes allocated an action | 1,784 | 1,170, in 13.9 allocations | — |
| Keys, the same text, a second | 83,000 (79,000–88,000) | 76,000 (66,000–79,000) | 73,000 (72,000–78,000) |
| Keys, integers written by hand, a second | — | 135,000 (110,000–156,000) | 115,000 (106,000–157,000) |
| Bytes allocated a key | 9,259 | 4,454 | — |
| One engine move's physics: median / p99 / p99.9 | 2.3–2.8 / 18–22 / 43–48 µs | 1.1–1.3 / 8–11 / 20–31 µs | 1.0–1.6 / 6–11 / 18–38 µs |
| The slowest move of 239,000 | 2.0–11.3 ms | 0.10–1.1 ms | 1.0–6.9 ms |
| Resident memory of the whole process | 453–578 MB (heap committed 413–520 MB) | 34–36 MB | 42 MB |

What it says:

- **Physics: Rust is 1.1–1.9 times as fast** with the system allocator and up to about twice with mimalloc. The gap comes
  from boxing (a Kotlin `List<Int>` holds objects), from the JVM's bookkeeping, and from mimalloc's speed with many small
  allocations.
- **Keys: the same algorithm is the same speed.** Rust's general formatting (`write!`) is a little slower than the JVM's
  `StringBuilder`. Hand-written integer formatting makes Rust 1.6 times as fast. That is a rewrite of the algorithm's inner
  loop, and Kotlin can be taught the same trick.
- **Tails.** The JVM's slowest moves are its collector and its compiler at work, 2–11 ms. Rust's slowest are allocator page
  faults, 0.1–7 ms. Both are far apart from the median, and both are far below a frame.
- **Memory.** The JVM carries hundreds of megabytes of committed heap and runtime for a job that needs 34 MB. That is the
  real, permanent difference: a floor the JVM keeps, not a leak.

### The key built differently, in both languages

The same table hashed field by field, with no text built: the same fields as the text, in the same order, mixed a word at a
time into 64 bits (`EngineTraceTest.structural`, and the same function in Rust). On this trace it tells apart exactly the
tables the text tells apart: no two texts share a structural key, and no text has two. Rust computes the same 64 bits as
Kotlin for every one of the 11,959 tables.

| Key | Kotlin | Rust |
|---|---|---|
| The text, as `TableKey` builds it | 95,000 a second, 8,312 bytes each | 83,000 a second |
| The text, integers written by hand | — | 163,000 a second |
| **Structural** | **329,000 a second, 1,391 bytes each** | **631,000 a second** |

The same run's physics: Kotlin 992,000 actions a second, Rust 1,628,000.

**In Kotlin the structural key is 3.5 times as fast as the text key and allocates a sixth as much.** Rust with the old
algorithm is slower than Kotlin. Rust with the new one is 1.9 times Kotlin with the new one.

### What it would mean for a whole search

On Amdahl's arithmetic, with the key 45 % of the search:

- The structural key in Kotlin, the key 3.5 times as fast: a 2.1 s turn search takes about 1.4 s. The allocation that the
  collector chases falls by about half.
- The physics and the key both twice as fast in Rust, with the old algorithm otherwise: about 1.5 s.
- The whole engine in Rust at its best measured ratio, about twice as fast everywhere: about 1.1 s.
- The structural key in Rust as well: about 0.7 s.

The first line is a change of about a hundred lines in one file (`TableKey`), and the existing tests hold the search's
answers to it. **It is done, and measured on whole searches** (1fb9a04, `EngineProfileTest.theTwoKeysOnTheSameSearches`):
the same 24 searches on each key, alternated, each pair held to the same engine moves, the same tables kept and the same
answer before any time was compared. 32,357 engine moves a second on the text, 50,524 on the structure (1.56 times); the
median search 1,536 ms against 992 ms; 43,870 bytes allocated a move against 21,677. `TableKeyTest` proves the two keys
partition tables alike: the 11,959 engine moves of the trace, read with and without Deck order, give 22,840 distinct texts
and 22,840 distinct structural keys, and 18 maps, 4 turn searches and 24 stress searches find the same with either. The last two are a second engine. The sentence that answers the question: **the engine's cost is in what it
does, not in the language it is written in**, and Rust's real but modest edge on top of a good algorithm is about two times.

## 9. Pauses: the JVM's own answer

The default collector (G1) stops every thread, the window's included, for each young collection. During a turn search those
pauses were a median of 22.9 ms and at worst 39.6 ms: 67 of them in 51 s. A search runs off the frame thread, but a pause
stops the frame thread too. While the Mapper, a Search seat or a Shootout fit is working, the window can drop two or three
frames at a time.

The same searches on generational ZGC (`-XX:+UseZGC -XX:+ZGenerational`, JDK 21) gave:

| | G1 (as shipped) | Generational ZGC |
|---|---|---|
| Pauses | 67, median 22.9 ms, worst 39.6 ms | 153, median 0.02 ms, worst 0.05 ms |
| Engine moves a second | 23,308 | 22,031 (−5.5 %) |
| Heap committed at the end | 1,375 MB | 4,127 MB |

ZGC removes the pauses at a cost of about 5 % throughput and a much larger heap while the engine runs. Allocating less (§8)
helps both collectors: with the structural key the same 24 searches made 34 G1 pauses (median 17.9 ms) instead of 67, but
the worst was still 40.3 ms. The choice is a launcher flag, tried on kai's PC behind a preference once the leak is
confirmed gone, its memory read from the minute line (`PERFORMANCE.md` §2.4a); never a default before that.

## 10. Every real option, judged on the finished program

| Option | What kai would feel | Memory over days | Risk to correctness and stored data | What is lost |
|---|---|---|---|---|
| **A. Kotlin and Compose, fix what is measured** (recommended) | Rest is quiet (1.2.19, and zen, the ambient loops, Chessy's copies, an open gift since). The carry's spike is gone (F1); the hover's can go (F2). Searches 1.56 times as fast with half the allocation (the structural key, done); without pauses with ZGC, at a memory cost. Start-up about halved with a class archive | Bounded heap; native memory flat since the leak was fixed (to be proven on kai's PC). A floor of a few hundred MB stays | Lowest. Each change is small, keeps the same pixels and is held by the existing 5,112 tests and `OldDataTest` | Nothing |
| **B. Kotlin with a Rust engine through JNI/FFM** | Searches 1.4–2× faster at best (§8), no engine pauses. The window, its frames and opening unchanged | A smaller engine heap. The JVM floor stays | High. Two engines while it is ported, or one big switch. Every decision the engine asks (`Chooser`) becomes a call back across the boundary. The engine's tables, scripts and facts must be marshalled or kept in Rust. The Ai harness, the Shortcut window and thousands of tests read the engine's Kotlin types | A single language; simple debugging across the boundary |
| **C. A full Rust rewrite** | After years: a lower memory floor and a faster start. Frames are the GPU's either way | A floor of tens to a couple of hundred MB plus the GPU driver's | Very high. About 294,000 lines of program and 105,000 of tests to write again. Every stored shape older builds wrote must be read again, by new code | Compose, and the Android app's toolkit with it (Rust's UI kits are young: Slint is the most complete on desktop, Android and the web; Iced and egui do not cover Android well). The libraries the app leans on: Skia shaders for the foil, CameraX, ZXing, Rhino, JavaCV, ONNX Runtime, the Anthropic SDK. Each has a Rust counterpart of uneven maturity or none |
| **D. Kotlin/Native** | Not available: Compose Multiplatform does not draw a native Windows or Linux desktop window | — | — | Windows, where kai works |
| **E. GraalVM native image of the desktop app** | Start-up in a fraction of a second, and lower memory at rest (not measured here). The engine slower than the warmed JIT unless profile-guided | Lower | High for a desktop app with JNI libraries (Skiko, SQLite, whisper, ONNX, FFmpeg) and reflection (Rhino, serialization). A missing setting fails at run time, on kai's PC | Fast iteration; some libraries may not work |
| **F. A different renderer** | Skiko already offers Direct3D, OpenGL and software (Settings › Diagnostics › Drawing, 1.2.19). Compose's whole-window frame is the same on each | Driver-dependent | Low (a setting) | Nothing; worth an A/B on kai's PC |

### How each would work across the three places Neue runs (for B)

- **Desktop**: JNI today (JDK 21), or the Foreign Function & Memory API (final in JDK 22). A Rust library is built per
  platform and bundled in each installer: Windows, two Macs, Linux.
- **Android**: JNI through the NDK. `cargo-ndk` builds a `.so` per ABI (arm64-v8a, armeabi-v7a, x86_64) into the APK.
- **The browser (the Lounge's guest)**: the guest runs Kotlin compiled to WebAssembly, and the table there uses the same
  physics (`DuelRules` is in `:table`'s reach). A Rust engine would be a second WebAssembly module joined through JavaScript,
  and the Lounge forbids npm and bundlers. Otherwise the browser keeps the Kotlin physics, so two engines must agree for
  ever. That is the strongest technical reason against B.

## 11. Measuring it again

- The search's profile: `NEUE_PERF_ENGINE=30 java -Xmx4g -cp <core's test classpath> com.kaiharimoto.mastertool.core.perf.PerfMain profile`
  writes `turnsearch.txt` and `turnsearch.jfr` (`jfr view hot-methods`). Add `-XX:+UseZGC -XX:+ZGenerational` for §9. `NEUE_PERF_KEYS=20 … PerfMain keys` times the two keys on the same searches.
- The trace and Kotlin's replay: `NEUE_PERF_TRACE=<dir> … PerfMain trace` writes `trace.jsonl` and `kotlin.txt`.
- Rust: `cd tools/perf/duel-physics && cargo build --release && ./target/release/duel-physics <dir>/trace.jsonl 20`.
  `--features count` counts allocations, and `--features mimalloc` swaps the allocator.
- The test classpath: `./gradlew -q -I <init script printing kotlin.targets.jvm.compilations.test.runtimeDependencyFiles> :core:printTestClasspath`
  (`docs/perf/HANDOFF.md` §7 has the script).
