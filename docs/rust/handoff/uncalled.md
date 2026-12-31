# What nothing in the Rust app calls

31 December, by r72a-decks, on the lead's line at dc9b48d358 with this branch's own on it. Made by `tools/rewrite/uncalled.sh`: the desk's program built without
inlining, as the preview and as the app itself, and the Lounge's page, and every function of our crates that the linker left out of all three. It
found the two already known by itself.

**1,118 are named**, and by a reading of the text some 76 more, generic ones no crate has made one of. The page in the browser has none of its own: all of
`lounge/guest.rs` and `guest_decks.rs` is reached there. `neue-pages/tests/seams.rs` already holds the seams a window has to fill, on both
systems; it cannot see what is not a seam, which each of these was.

## 1. Gaps

| What | Kotlin's place | What the person meets | Told |
| --- | --- | --- | --- |
| `operator/unattended.rs` `windows_manual`, with `mac_install::script` for it | `Download.jvm.kt` | The person's own update | Known before |
| `neue-ai/src/crews/outside.rs` `Outside::arrived` | `NeueSyncLocal.apply` | What another device's conversation read is not marked unknown here | Known before |
| `neue-pages/src/world/desk.rs` `Worlds::waiting`, with `world_notices::waiting` | `WorldPage.kt`, `LaunchedEffect(asking)` | Ai asks something on the World page: its figure does not walk to Thoughts, and the notice never comes. `world_pins.rs:105` pins Kotlin's line, which is not a caller | Gap 1 |
| `neue-pages/src/present/stand.rs` `Stands::forget` | None: Compose draws again by itself | A card's picture changed, and Present's slides show the old one until something of the presentation is edited. Tried: ten slides of ten | Gap 2 |
| `neue-core/src/layout/deck_zoom.rs` `approach` | `DeckColumn.kt`, `ZoomGlide` | The wheel sizes the deck in jumps, where Kotlin's glides | Gap 3 |
| `neue-ai/src/crews/seat.rs` `CrewSeat` | `DuelMatches.kt`, `players` | A seat of Ai vs Ai is no task of a crew: not in the crew's log nor `desk_runs`, in no lane. The match plays the same | Gap 4 |

Nothing here is mended: who does each is the lead's to say.

## 2. Nothing lost

- **Android's, about 210.** The phone's end of the remote (`phone_remote.rs`, `phone_link.rs`, `door_relay.rs`), the takes' `phone.rs` and `yuv420.rs`, `lent.rs` and `tree_place.rs`,
  `recognised.rs`, `Host`'s own for a phone, the tilt, Back's chain. **Held by the text alone**: `neue-android` names them, or names what leads to
  them. Its library cannot be built here. The same way works there, with the NDK's `llvm-nm` on the library `rust-android.yml` makes, against the
  crates' own; that wants a build without inlining.
- **A value's name and its reading, about 120.** `name`, `serial_name` and `kotlinx::encode` and `decode`, which macros write for every type.
- **A twin does it, or it is there to be looked at, about 610.** The four commonest:
  - A shorter form beside the one the app calls: `run` beside `run_telling`, `outline` beside `outline_of`, `pending` beside `pending_in`, `search` in `neue-ai/src/web.rs`
    beside the tool's own in `tools/rulings.rs`, `restart`'s scripts beside `Leaves::Again`, `kept_version` beside `installers::take`, which takes the older ones away.
  - A test's or a scene's way in: a clock, a pause, a picture stood up (`timed`, `stands_for`, `stand_at`, `demo_*`, `Backups::kept`).
  - What Kotlin has and its own app does not call: `RemoteServer.closeWindow`, `BrowserTabs.changed`, `WorldNotices.appFailed`, `DeckBuilderState.sortSection`, `advisorTrial`,
    `Advisor.refusal`, `GateLedger.called`, `TabFace.glyph` (made, and never drawn).
  - Switched off in both: `SealedExam` and `ThreeWay` (`ENABLED = false`).
- `PlaybookSeriesRecord.tried` and `prior_package::read`: a run by a package of Ai's code, which no page of Kotlin's offers (`playbook_series.rs` says so).
- `KeyboardLetGo`: Android's shell has its own rule for a keyboard put away (`shell.rs`, `let_go_of_keys`). They were not held to one another.

How far this was looked at: each name with the line over it was read. Where Kotlin's app calls the like by its object's name or uses its type, ours was looked
for in the code. The some 400 of `neue-core`'s that Kotlin's app does not name were judged by name and words alone.

## 3. Dead, and may go after the switch

Whole files, or all of a file but its types, that no program reaches and Kotlin's app does not either. Each still answers a lane, so its lane goes with it.

| File | Why it is there |
| --- | --- |
| `perf/class_archive.rs`, `perf/rest_give_back_plan.rs` | Java's runtime, which there is none of |
| `duel/mapper/elite_archive.rs`, `layout/grid_region.rs`, `deck/deck_grouping.rs`, `deck/deck_sorter.rs` | Kotlin keeps them and shows them nowhere |
| `ai/swarm/measure/three_way.rs`, `sealed_exam.rs`, `ai/swarm/rate/teach_back.rs`, `ai/swarm/effects_plan.rs` | Switched off, or never begun: ask kai before they go |
| `update/update_checker.rs` | The classic app's; `release_track.rs` is in use |
| `ai/web/redirect.rs` | Ktor's reading of an address; ours is `web.rs`' own, as the lead decided |
| `present/record/take_rate.rs` | A take's evenness measured by hand |
| `neue-ai/src/memory_room.rs`, but for what its tests hold | `tools/memory.rs` has the one in use |
| `ai/usage/plan_usage.rs`'s reader | Waits for a real capture of a plan's own meter: keep |

`shootout/sim/`, `duel/effects/fx_samples.rs`, `fx_ref.rs`'s own, `ai/eval/puzzles.rs` and `optimizations.rs` are the tests' tables and simulated judges: they stay, and `synthetic_camera.rs`, which
draws the scenes' camera. `yuv420.rs` is the phone's. Each file of the table was looked for by its name in every crate: beside the lanes, only `neue-ai/tests/swarm.rs`
asks for two of them.

## 4. The other way round

What Kotlin does of its own accord, and where ours does it. All found but the last two.

| When | Kotlin | Rust |
| --- | --- | --- |
| Start | `NeueEffects`: a deck to open with, regions over the pool, every deck a version, a backup for a new version, the setup, a look for an update | `neue-host/src/builder.rs`, `pool.rs`; `library.rs` `sweep_versions`; `backups.rs` `opened`; `start.rs` `offer`; `updates.rs` `check` |
| Start, with Ai on | Studies, schedules, crews and Heavy Swarm taken up | `study::goes_with_ai`, `ai::crews::goes_with_ai` |
| Ai turned off | Runs end, the remote's door shuts, Python stops | `ai/hands.rs`, `remote.rs` `shut`, `world::python_off` |
| An edit | What a cut breaks; Genesys keeps the region TCG | `cuts.rs`; `rules.rs` |
| A deck copied, a web gone, a game logged | Learning and measures go along; the web's notes go; the opponent's list is kept | `library.rs` `carry`; `webs.rs` `delete`; `prep.rs` `with_opponent_cards` |
| After a sync | `SyncCenter.reload` | `sync/centre.rs` `reload`, `kept_pages.rs` |
| After a restore | `BackupCenter.restore` | `backups.rs` `read_back`, `kept_pages.rs` |
| Rest | Java's memory given back, the search warmed up | Not needed: there is no such runtime |
| The minute's line in the log | Which faces are live | **Not there**, nobody but a reader of the log would know |
| Opening | *the pool on screen (…), … ms after the log began* | **Not there**, the same |

`NeueKeys` and the shell were not gone through line by line: their keys are held by the lanes `desk-shortcuts` and `desk-menu-bar`, and by `keyboard.rs`. Of
`OperatorCenter` only the names were read.
