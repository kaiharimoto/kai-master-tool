# The Rust rewrite: the plan (draft for kai)

kai's word, 2026-12-09: "Stay on Kotlin but full Rust rewrite next week." The lead advised against a full rewrite
(`docs/PERFORMANCE.md` §3.3, `LANGUAGE.md` §7). This is how to do it so kai's progress is never at risk. Nothing here is
built until kai reads it and answers §7.

## 1. The rules that hold the whole way

- **Kotlin keeps shipping.** Neue on `neue-v*` and the APK on `v*` carry on, patches and fixes included, until the Rust app
  has replaced every page kai uses. No freeze.
- **The Rust app never writes kai's data until it reads all of it.** Until it passes §3's gate it opens a copy of the data
  folder, read-only to the original.
- **One rule source.** Every behaviour the Kotlin app has a test for gets the same test in Rust, from the same fixtures:
  `OldDataTest`'s 117 stored shapes, the `.ydk`/`.ydkx`/`.ydkw` and Base45 QR fixtures, the engine's trace tables (11,959
  equal today, `LANGUAGE.md` §8), the hand-odds answers. A fixture is exported once from Kotlin into `fixtures/`, and both
  test suites read it.
- **Its own track.** The Rust app is a new installer, "Neue (Rust preview)", with its own upgrade id and tag shape
  (`neue-rs-v*`, pre-release), until it replaces Neue. It never touches `/releases/latest`, the APK's `versionCode` or
  Neue's `windows.upgradeUuid`.
- **Same pixels, same law.** Neue UI's rules (no boxes or lines in chrome, Instrument Sans, the grid, the three looks, the
  colour exceptions) are ported as tests before the first screen is drawn.

## 2. The order

Each stage ends with its tests green in CI on Windows, both Macs and Linux, plus Android from R5.

| Stage | What | Proven by |
|---|---|---|
| **R0** | The workspace: a Cargo workspace beside `app/`, CI jobs, the fixture exporter in Kotlin, Slint chosen and pinned, a window drawing Instrument Sans on the three looks | A shot compared with the studio's |
| **R1** | The model and formats: cards (YGOPRODeck v7), decks, groups, `.ydk`/`.ydkx`/`.ydkw`, `ydke://`, the QR codes, `CardIdentity`, legality and banlists, hand odds | Every format fixture round-trips equal as JSON (not bytes, `docs/formats/README.md`); hand odds equal |
| **R2** | Storage: SQLite at schema 4 with the same migrations; `NeuePreferences`, `AiPrefs` and every document read with unknown keys kept and defaults as Kotlin's | All 117 `OldDataTest` shapes read; a backup from every shipped version restores; **the gate in §3** |
| **R3** | The builder: the deck, pool, search and filters, the inspector, groups (pieces, Fitted, Separate), the keyboard and mouse tables, undo | The studio's builder shots match; `DeskShortcuts`, `DeskMouse` and `DeskTouch` tables equal |
| **R4** | The engine and the search: `core/duel`, the effects interpreter, `TurnSearch`, the Mapper, Shootout's fit | The trace harness on every reference table; the ladder's players play the same moves on the same seeds |
| **R5** | Android: the same app through Slint's Android backend, the crash reporter, camera scanning | The emulator walk (`android-smoke.yml`) on the Rust APK |
| **R6** | Ai: the harness (`AgentLoop`, the tools, memory, the evidence ledger), the providers over HTTP (no official Anthropic SDK for Rust), the CLIs and the app's MCP servers, the operator | `AiToolsTest`'s catalogue equal; the operator's law tests |
| **R7** | The rest of the pages: Decks, Siding, Format, Prep, Present (with recording), Duel, World, Shootout, Mapper, the reader's guide, Sync, the Lounge's host | Each page's tests and shots |
| **R8** | The switch: the Rust app installs over Neue on the same data, and the Kotlin app retires | A week on kai's PC with every page used, and private memory read every minute |

## 3. The gate before the Rust app writes kai's data (end of R2)

1. A copy of kai's real data folder opens with nothing lost: every deck, group, siding plan, guide, playbook, ledger,
   replay, record and setting is read and written back equal as data.
2. Kotlin reads what Rust wrote, and Rust reads what Kotlin wrote, both ways, on every shape.
3. A backup made by each shipped Kotlin version restores into Rust.

Until all three pass, the Rust app works on a copy.

## 4. What it is expected to buy (from the measurements)

- Memory at rest about 700–750 MB instead of about 1,255 MB on kai's PC (an estimate, `PERFORMANCE.md` §3.2). The drawing
  memory (Skia, the driver, card art) stays.
- A start of a fraction of a second, against 3.3 s.
- Searches about twice as fast; no collector pauses.
- Not expected: smoother frames. A frame already costs at most about 4 ms on kai's card.

## 5. What has no ready Rust counterpart (each needs a decision when its stage comes)

The foil's Skia shaders (Slint has a Skia renderer; custom shaders are not public API), CameraX scanning on Android, Rhino
for World's JavaScript (a Rust JS engine such as Boa, or QuickJS), JavaCV and FFmpeg for recording, ONNX Runtime (has Rust
bindings), Whisper (has Rust bindings), the browser Lounge's guest (Slint's WebAssembly backend, with no npm or bundler).

## 6. Sessions and releases

- One build session at a time per stage, on `claude/rust-r<n>`, reporting once per stage; the lead reviews and merges.
- Releases of the Rust preview only at R3 (the builder usable), R5 (on the tablet), R7 (every page), and R8 (the switch).
- Kotlin releases go on as now, on their own checkpoints.

## 7. kai's answers needed before R0

1. **The toolkit.** Slint, the one Rust toolkit that covers the desktop, Android and the browser. Yes?
2. **The preview's data.** It works on a copy of your data folder until §3's gate passes. Yes?
3. **Scope.** The whole app, including World, Present's recording and the Lounge? Or stop after the pages you use most and
   keep the rest in Kotlin?
4. **Size.** About 309,000 lines and 5,400 tests. At the pace of the last weeks this is months of sessions. Is that the
   budget you want to spend, given your seven-day usage limit?
