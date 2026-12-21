# Rust rewrite handoff

On 14 December 2026 kai confirmed the scope is the entire program. This updates the 9 December draft.
Use current `main` for the starting tree. The original planning branch predates the latest guide and builder changes.
Keep the stages below as a proposal. The UI framework and schedule remain open.

### Start with a reproducible baseline

1. Read [Neue](../NEUE.md), [the UI rules](../neue-ui/NEUE-UI.md), [formats](../formats/README.md)
   and [sync](../SYNC.md). Inventory all modules in `app/settings.gradle.kts`, including the Wasm guest and headless studio.
2. Record the starting commit. Set `NEUE_PERF_TRACE` to a fresh absolute directory. From `app/`, run
   `./gradlew -Pmastertool.android=false :core:jvmTest --tests '*EngineTraceTest' --rerun` with JDK 21.
   Check that the directory now contains `trace.jsonl` and `kotlin.txt`. Without this variable the test can return early.
3. From the repository root run
   `cargo run --release --locked --manifest-path tools/perf/duel-physics/Cargo.toml -- <trace.jsonl> 0`.
   Replace the placeholder with the path above. Require zero differing tables. The 14 December Windows run
   on `1d6305ce` covered 400 seeded walks, 11,959 moves and 28,638 actions. This checks the existing physics
   prototype only. Keep the effects interpreter, search, UI and persistence as separate tests.
4. Start R0 on a fresh branch. Export synthetic fixtures and compare new code with Kotlin. Keep real profiles,
   private review logs, artwork and device credentials out of Git and CI artifacts.

## 1. The rules that hold the whole way

- **Kotlin keeps shipping.** Neue on `neue-v*` and the APK on `v*` carry on, patches and fixes included, until the Rust app
  has replaced every page kai uses. No freeze.
- **The Rust app never writes kai's data until it reads all of it.** Until it passes §3's gate it opens a copy of the data
  folder, read-only to the original.
- **One rule source.** Use shared fixtures for the cases covered by `OldDataTest`, the deck formats, Base45 QR codes,
  the engine trace and the hand-odds answers. Take the inventory from the current tests as the app evolves.
- **Its own track.** The Rust app is a new installer, "Neue (Rust preview)", with its own upgrade id and tag shape
  (`neue-rs-v*`, pre-release), until it replaces Neue. It never touches `/releases/latest`, the APK's `versionCode` or
  Neue's `windows.upgradeUuid`.
- **Same pixels, same law.** Neue UI's rules (no boxes or lines in chrome, Instrument Sans, the grid, the three looks, the
  colour exceptions) are ported as tests before the first screen is drawn.

## 2. The order

Each stage ends with its tests green in CI on Windows, both Macs and Linux, plus Android from R5.
[What is left](../rust/REMAINING.md)
cuts the rest of R5, R6 and R7 into slices, with what each one needs first.

| Stage | What | Proven by |
|---|---|---|
| **R0** | Cargo workspace beside `app/`, CI jobs, Kotlin fixture exporter, a small UI trial of Instrument Sans and all three looks | Compare a render with Studio before committing to a toolkit |
| **R1** | The model and formats: cards (YGOPRODeck v7), decks, groups, `.ydk`/`.ydkx`/`.ydkw`, `ydke://`, the QR codes, `CardIdentity`, legality and banlists, hand odds | Every format fixture round-trips equal as JSON (not bytes, `docs/formats/README.md`); hand odds equal |
| **R2** | SQLite schema 4 and migrations, `NeuePreferences`, `AiPrefs`, document defaults and unknown fields | Current `OldDataTest` fixtures, backup restore and the checks in §3 |
| **R3** | The builder: the deck, pool, search and filters, the inspector, groups (pieces, Fitted, Separate), the keyboard and mouse tables, undo | The studio's builder shots match; `DeskShortcuts`, `DeskMouse` and `DeskTouch` tables equal |
| **R4** | The engine and the search: `core/duel`, the effects interpreter, `TurnSearch`, the Mapper, Shootout's fit | The trace harness on every reference table; the ladder's players play the same moves on the same seeds |
| **R5** | Android app, crash reporter, camera scanning, companion and launcher shortcut | Emulator walks on tablet and phone, plus device checks |
| **R6** | Ai harness, providers, tools, memory, evidence, CLIs, MCP servers and operator | Match the catalogue in `AiToolsTest` and run operator tests |
| **R7** | Decks, Siding, Format, Prep, Present with recording, Duel, World, Shootout, Mapper, Player’s guide, Review Center, Sync, Lounge host and guest | Each page's tests and shots |
| **R8** | The switch: the Rust app installs over Neue on the same data, and the Kotlin app retires | A week on kai's PC with every page used, and private memory read every minute |

## 3. The gate before the Rust app writes kai's data (end of R2)

1. A copy of kai's real data folder opens with nothing lost: every deck, group, siding plan, guide, playbook, ledger,
   replay, record and setting is read and written back equal as data.
2. Kotlin reads what Rust wrote, and Rust reads what Kotlin wrote, both ways, on every shape.
3. A backup made by each shipped Kotlin version restores into Rust.

Until all three pass, the Rust app works on a copy. The desktop defaults to the same live data location
even from a different checkout. Give the preview a separate data root with cloud writes disabled.

### Contracts added or changed since the first draft

- **Deck and sync.** Preserve stable IDs, copy order in Main, Extra and Side, and extended group data.
  Test independent edits, conflicting edits, recovery copies and unknown records with two isolated devices.
  Use `MigrationTest`, `GuideSyncTest`, `GuideDeviceSyncTest` and `GuideSyncFilesTest`.
- **Guide assets.** Keep every referenced `guide-art/<assetId>.zip` and verify its SHA-256.
  `BackupCenter` currently saves `custom-art` separately and omits `guide-art`. A stock backup alone
  cannot reproduce the custom covers. Exercise both HTML layouts and `tools/harness/guide-viewport.cjs`.
- **Guide cover pulse** (pull request 22, 2026-12-16).
  - **One renderer.** The preview, the HTML export and publishing render a custom home through one renderer, so the
    trusted `guide-cover-pulse` keyframes paint before the artwork arrives in all three. Keep them on one renderer.
  - **The guide's own look.** The artwork and its styling stay the guide's own: its pack, and its home CSS, which
    still may not define keyframes.
  - **The ready signal.** Only the illustration's frame is given it. The page accepts it only from that frame, sets a
    fixed marker, reads no data and stops listening after the first.
  - **The sandboxes.** Keep both artwork frames at `allow-scripts` alone with no referrer, each under its own policy,
    and the page's policy with no network.
  - **What holds this.** `rust/crates/neue-pages/tests/guide_pins.rs` holds the Kotlin lines, and
    `GuideHomePageTest.coverPulseReachesPreviewExportAndPublishing` holds the three paths.
- **Guide writing style.** Preserve the full private `writingStyle` across editing, sync and every writing prompt.
  Test an existing guide over 2,000 characters and a style larger than one connector response, including emoji.
  Reassemble `reader_guide` outline pages with `for="writing_style"` and `next_from`. Confirm the last line reaches
  the chapter pass and that no private examples reach evidence, search or shared exports. See [guide style](../guide/STYLE.md).
- **Review Center.** Follow [the review contract](../guide/REVIEW.md). Read and write private records through
  the `BookNotes` file codec. Keep only the optional public methodology in the shared edition. Preserve unknown
  entries, reopen stale decisions and test that an import never approves a passage.
  `GuideReview.hash` counts UTF-16 code units for each length prefix before hashing UTF-8. In Rust use
  `s.encode_utf16().count()`. The findings file instead hashes the exact original book bytes. Include a
  non-BMP character, a Side Deck edit and a whitespace-only book edit in regression tests.
- **Connector.** Start with `OperatorTools.CONTRACT` (12 on this baseline). Preserve `desk_hello`,
  request IDs, the phone preview, screenshot operations and the private boundaries of `reader_guide review_queue`.
- **Updates.** Use separate preview identities. Preserve both production update tracks and keep the existing
  Android signing identity, application ID and increasing version codes for eventual in-place upgrades.

## 4. What it is expected to buy (from the measurements)

- Memory at rest about 700–750 MB instead of about 1,255 MB on kai's PC (an estimate, `PERFORMANCE.md` §3.2). The drawing
  memory (Skia, the driver, card art) stays.
- A start of a fraction of a second, against 3.3 s.
- Searches about twice as fast; no collector pauses.
- Not expected: smoother frames. A frame already costs at most about 4 ms on kai's card.

## 5. Integrations to prototype

Test foil shaders, camera scanning on Android, JavaScript execution for World, audio and video recording,
ONNX Runtime, Whisper and the browser Lounge guest. Verify each on its target platform before retiring the existing path.

## 6. Sessions and releases

- One build session at a time per stage, on `claude/rust-r<n>`, reporting once per stage; the lead reviews and merges.
- No Rust release until the rewrite is finished end to end (kai, 2026-12-16; this replaces releases at R3, R5, R7 and
  R8). `neue-rs-v0.3.0`, at R3, was the only preview before it. The next Rust release is the finished app, for R8's
  week on kai's PC and then the switch.
- Kotlin releases go on as now, on their own checkpoints.

## 7. Decisions for the first session

The scope includes World, recording and the Lounge. Plan the first checkpoint around parity evidence.
Slint was the initial proposal. Before locking the UI stack, compare the builder grid, card effects,
text input, accessibility and browser support on the target platforms. Record the tradeoffs and time budget.
The earlier speed and memory estimates in §4 are hypotheses to measure on representative hardware.
