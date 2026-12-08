# Should Neue be rewritten in another language?

kai, 2026-12-07: "Is this something we can change by switching to a different coding language? I'm open to Rust if it means
the program will run better for the long term. I plan on using this for a very long time." And later: "the time to
production should not hinder the decisions on quality of the final product."

This is the answer. It is judged on the quality of the finished program over many years, not on how long the work takes.
Every number says how it was measured and can be measured again (§7).

## 1. The answer

**Stay with Kotlin and Compose. Fix what was measured.** A rewrite in Rust would not remove any of the three things kai
feels:

- **The PC bogs down.** That came from a leak in one library's native code (Skiko's `drawVertices`, C++ behind a Java call),
  from frames drawn at rest by the app's own ambient motion, and from engine work that allocates about a gigabyte a second.
  The first two are already fixed (1.2.19), and the third is the engine's algorithm.
- **Cards stutter.** Every pointer move repaints the whole window, and on top of that two of Neue's own screens recompose far
  more than they need to: the deck while a card is carried, and the inspector while the pointer hovers.
- **Opening is slow.** More than half of a start is the JVM loading the app's classes for the first time; the JVM's own
  class-data archive halved it in a measured run (§2.3).

None of these is caused by the language itself, and each has a fix that keeps every pixel and every stored file as it is.

The engine is where Rust is genuinely faster. A faithful port of the duel's physics (§3) ran **1.1 to 2 times as fast** as
the Kotlin. It used **a tenth of the memory or less** for the same small job, its typical move took half the time, and its rare
slowest moves were usually far shorter.
That is real, but it is a percentage on part of the work. The biggest single cost in the search (45 % of its time, 56 % of
what it allocates) is building a text key for every table it visits. Built the same way in Rust it is **no faster**. Built
field by field instead of as text, it is **3.5 times as fast in Kotlin**, and Rust adds about two times on top of that.

So the gains are found by changing what the program does, in the language it is in, and keeping the ~400,000 lines and
5,112 tests that hold kai's data and rules true.

## 2. What kai feels, and where it comes from

### 2.1 "The whole PC bogs down"

| Cause | Measured | The language's part |
|---|---|---|
| Neue 1.2.18 grew 6 MB a second at rest, to 52 GB, and died 17 times | Skiko 0.144.6 leaks 2 bytes an index on every `drawVertices`. Chessy's face drew through it every step. `ChessyMeshLeakTest`: 84,288 KB for 2,000 calls, none after the fix | None. It is a bug in C++ code under a Java call; any UI library with native code can have one. Fixed in 1.2.19 |
| The window drew 33+ frames a second all night | The faces' and breathing squares' loops never rested | None. App design; fixed in 1.2.19 (`Ambient`) |
| Zen draws every frame for ever, focused or not | Studio: one waiter at every vsync; at rest, unfocused or minimised alike | None. App design; a fix is proposed (`PERFORMANCE.md` §2.2) |
| A search allocates 44 KB an engine move, about 1 GB a second | `EngineProfileTest`: 53 GB allocated in 24 searches. 56 % of it is the text key | Algorithm. The same text key is as costly in Rust (§3) |
| The collector stops every thread, the window's too, for 20–40 ms during a search | JFR: 67 pauses, median 22.9 ms, worst 39.6 ms (G1) | Partly. The JVM's other collector (generational ZGC) removes them: worst 0.05 ms (§4) |

### 2.2 "Cards stutter"

Measured in the studio at 1920×1080, in kai's look (`PERFORMANCE.md` §2.3).

- **Every pointer move repaints the whole window.** Compose Desktop has no partial redraw. Even a move over blank paper,
  where nothing recomposes, costs a whole repaint. Most GPU interfaces draw whole frames too; browsers are the exception,
  with layers and damage tracking. A Rust interface would not escape this by being Rust.
- **On top of that, Compose's own work spikes.** Most moves cost 0.5–1.8 ms of composition and layout. Crossing onto a new
  card while hovering costs 14 ms (53 ms worst), because the inspector rebuilds. A carried card crossing into a new cell
  cost 11 ms, because every card in the deck recomposed. At 144 Hz a frame has 6.9 ms. These spikes are the stutter, and
  they come from how two screens are put together, not from Kotlin: the carry's is fixed (F1, 6 ms at worst now) by
  changing which composables a change reaches, in Kotlin, with the same pixels.

### 2.3 "Opening things is slow"

Measured in `PERFORMANCE.md` §2.5. The packaged app shows its first frame 3.3–3.5 s after the process begins (Linux, Xvfb).
With an archive of the app's classes made once and mapped at each start (AppCDS, on a full JDK), the same start takes
1.5 s. So more than half of a start is the JVM loading and checking classes for the first time. That is the JVM's real cost,
and the JVM's own remedy halves it while keeping the program exactly as it is. JDK 24 and 25 add an AOT cache that goes
further (JEP 483, JEP 515). The engine also takes about six seconds to reach full speed (`EngineWarmup`).

A native program starts in a fraction of that. Of everything here, this is where a rewrite would be felt most: perhaps a
second at each start, after the archive is in place.

## 3. The benchmark: the engine in Kotlin and in Rust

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
answers to it. The last two are a second engine. The sentence that answers the question: **the engine's cost is in what it
does, not in the language it is written in**, and Rust's real but modest edge on top of a good algorithm is about two times.

## 4. Pauses: the JVM's own answer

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

ZGC removes the pauses at a cost of about 5 % throughput and a much larger heap while the engine runs. Allocating less (§3)
helps both collectors. The choice is a launcher flag, tried and measured on kai's PC before it is shipped.

## 5. Every real option, judged on the finished program

| Option | What kai would feel | Memory over days | Risk to correctness and stored data | What is lost |
|---|---|---|---|---|
| **A. Kotlin and Compose, fix what is measured** (recommended) | Rest is quiet (1.2.19). The carry's spike is gone (F1); the hover's can go (F2). Zen rests. Searches without pauses (ZGC) and with half the allocation (structural key). Start-up faster with an AOT cache | Bounded heap; native memory flat since the leak was fixed (to be proven on kai's PC). A floor of a few hundred MB stays | Lowest. Each change is small, keeps the same pixels and is held by the existing 5,112 tests and `OldDataTest` | Nothing |
| **B. Kotlin with a Rust engine through JNI/FFM** | Searches 1.4–2× faster at best (§3), no engine pauses. The window, its frames and opening unchanged | A smaller engine heap. The JVM floor stays | High. Two engines while it is ported, or one big switch. Every decision the engine asks (`Chooser`) becomes a call back across the boundary. The engine's tables, scripts and facts must be marshalled or kept in Rust. The Ai harness, the Shortcut window and thousands of tests read the engine's Kotlin types | A single language; simple debugging across the boundary |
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

## 6. What would change this answer

- **The window still stutters on kai's PC once F1, F2 and the zen fix ship,** and "Show frame times" shows the time is in
  Compose's own work and not the GPU's. Then the question is the UI toolkit, and Slint or a Skia-in-Rust shell would be
  measured against it on kai's machine.
- **kai wants searches the engine cannot reach** after the structural key and the allocation fixes, and a faithful Rust
  port of the *redesigned* engine shows three times or more on the same trace. Then B, for the engine only, desktop and
  Android, with the browser keeping its views from the host.
- **The JVM's memory floor matters on kai's machines.** For example, a smaller laptop, or memory pressure measured while
  crews run overnight. Then E's start-up and memory would be weighed against its risk, or a smaller heap with ZGC.

## 7. Measuring it again

- The search's profile: `NEUE_PERF_ENGINE=30 java -Xmx4g -cp <core's test classpath> com.kaiharimoto.mastertool.core.perf.PerfMain profile`
  writes `turnsearch.txt` and `turnsearch.jfr` (`jfr view hot-methods`). Add `-XX:+UseZGC -XX:+ZGenerational` for §4.
- The trace and Kotlin's replay: `NEUE_PERF_TRACE=<dir> … PerfMain trace` writes `trace.jsonl` and `kotlin.txt`.
- Rust: `cd tools/perf/duel-physics && cargo build --release && ./target/release/duel-physics <dir>/trace.jsonl 20`.
  `--features count` counts allocations, and `--features mimalloc` swaps the allocator.
- The test classpath: `./gradlew -q -I <init script printing kotlin.targets.jvm.compilations.test.runtimeDependencyFiles> :core:printTestClasspath`
  (`docs/perf/HANDOFF.md` §7 has the script).
