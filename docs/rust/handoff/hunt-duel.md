# hunt/duel: bugs in the duel engine and the table

Brief: `docs/harness/briefs/hunt-duel.md`. Numbers B200 to B299; the next free one is **B213**.

- **Found.** B200, B205 to B211 (in both, or in Kotlin alone), B202 and B204 (Rust's, mended with their
  tests), B203 (Rust's, open). B201 and B212 went to the lead by message, as
  FLEET asks of a fault one player could use on another; they are not in the list.
- **Kotlin against Rust, no difference.** `ParityStir` now also makes long walks for `duel-rules`, `duel-log` and `duel-view`
  (160 moves, undone and redone at random), forks along them, tables wandered to at random for the lanes of words and verbs,
  each beside its twin, and strewn tables for the engine, the search, the mapper, the stress tests and the puzzles. CI makes
  0 to 199 of each; tried by hand: 5000-5399 and 10000-10799 of the table's (8,432 cases), 3000-4199 of the rest (3,354).
  One case differed, and it was the exporter: a search key written through a Double loses its bits when they are a NaN's.
- **The real window** runs under Xvfb with `--scene fixtures/ui/builder`; it needs `libxkbcommon-x11-0`, and `xdotool` drives it.
  A storm of keys and drags, the window made 60 by 40 mid-drag and put away with a key held: it goes on, at 0 % at rest.
- **Looked at, nothing found.** Random hands on the table's page (mouse, fingers, keys, lines, verbs, replays, a window of any
  size, 1 by 1 included): about 90 seeds of 350 steps. A guest's messages, made up or spoiled: 2,300. A host's, spoiled: 140
  that read. A duel's file and a replay, spoiled: 160 that read. No panic, the kept file always level with the log, no name a
  seat had not seen.
- **Known and left.** A table that holds one card twice, which only a damaged file or message makes, never stops drawing.
- **Read, with nothing more found.** The Lounge's rules and server (Kotlin's; no server in Rust yet), Ai at a room's table, the
  match's score, the records and the ledger, the simulated series and their reading.
- **Mended since, a commit each, Kotlin and Rust:** B205, B207, B200, B208, and the host's own Deck laid open at a table of two,
  which the log now says and which is shuffled after. A table that was left, and lines of several moves, are with reviewer B.
- **Next.** R7.10c, the Lounge (`docs/harness/briefs/r710c.md`). Its browser trial works: Skia and Rust in WebAssembly, 2.0 MB sent,
  0.24 s to the first picture. It needs the target `wasm32-unknown-emscripten`, emsdk 4.0.23, and a linker script that drops
  `-fwasm-exceptions`, adds `-sSUPPORT_LONGJMP=emscripten` and an object naming `__cpp_exception`, with `panic = "abort"`.
- **Checked on the last tree.** The workspace's tests (1,353, none failing), clippy, `deps`, `stored --check`, the committed
  fixtures both ways, and every lane that takes random inputs, 0-199 (92,759 cases). Not run: Kotlin's `:core` tests outside
  the parity folder, which this branch does not touch, `cargo mutants`, and the workflows.
- **Stopped.** The last pass, over the twins' differences, brought nothing new.
- **Decided.** Maven refuses many requests at once (429): run Gradle again until it has all it needs. A debug build of the
  workspace's tests fills the container's disk: build with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0`.
