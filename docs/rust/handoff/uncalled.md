# What nothing in the Rust app calls

31 December, by r72a-decks, on the lead's line at dc9b48d358 with this branch's own on it. Made by `tools/rewrite/uncalled.sh`: the desk's program built without
inlining, as the preview and as the app itself, and the Lounge's page, and every function of our crates that the linker left out of all three. It
found the two already known by itself.

**What it cannot see.** Android's 210 are held by the text alone: its library cannot be built here. Some 400 of `neue-core`'s were judged by their names and
words, and not one by one. A function that is called, and called at the wrong moment, is not here either.

**1,118 are named**, and by a reading of the text some 76 more, generic ones no crate has made one of. The page in the browser has none of its own: all of
`lounge/guest.rs` and `guest_decks.rs` is reached there. `neue-pages/tests/seams.rs` already holds the seams a window has to fill, on both
systems; it cannot see what is not a seam, which each of these was.

## 1. Gaps

| What | Kotlin's place | What the person meets | Told |
| --- | --- | --- | --- |
| `operator/unattended.rs` `windows_manual`, with `mac_install::script` for it | `Download.jvm.kt` | The person's own update | Known before |
| `neue-ai/src/crews/outside.rs` `Outside::arrived` | `NeueSyncLocal.apply` | What another device's conversation read is not marked unknown here | Known before |
| `neue-pages/src/world/desk.rs` `Worlds::waiting`, with `world_notices::waiting` | `WorldPage.kt`, `LaunchedEffect(asking)` | Ai asks something on the World page: its figure does not walk to Thoughts, and the notice never comes. `world_pins.rs:105` pins Kotlin's line, which is not a caller | Gap 1, mended (B1458) |
| `neue-pages/src/present/stand.rs` `Stands::forget` | None: Compose draws again by itself | A card's picture changed, and Present's slides show the old one until something of the presentation is edited. Tried: ten slides of ten | Gap 2, mended (B1459): `forget` is gone, and a kept slide knows by itself whether its faces are still those |
| `neue-core/src/layout/deck_zoom.rs` `approach` | `DeckColumn.kt`, `ZoomGlide` | The wheel sizes the deck in jumps, where Kotlin's glides | Gap 3, mended (B1460) |
| `neue-ai/src/crews/seat.rs` `CrewSeat` | `DuelMatches.kt`, `players` | A seat of Ai vs Ai is no task of a crew: not in the crew's log nor `desk_runs`, in no lane. The match plays the same | Gap 4 |
| `neue-core/src/input/desk_touch.rs` `LABEL_LINGER_MS` | `Overlays.android.kt`, `PlatformTip` | On a phone or a tablet a finger held on a control names it no more: Kotlin shows the control's tip clear of the finger, the lift then clicks nothing, and the words stay a second and a half. `start/unnamed.txt:601` says Rust's half is in `neue-android`; there is none | Gap 5, by reading: no device here |

Gaps 1 to 3 are mended, each in a commit of its own. **Gap 4** is B1462 and **gap 5** B1465, both for after the switch:

- **Gap 4's form.** `matches.rs` `played` makes each model's seat. Wrapped in `CrewSeat::new(seat, crews, match's id, 0 or 1, ends)`, its cue is a `match-seat`
  task; `ends` is what the match's own Stop does to a cue. The crews come through the seam the tools have (`tools/crews.rs`), so a scene and a phone, which have none,
  leave the seat bare. A seat the app's search plays stays bare too. Kotlin's `CrewSeatTest` says what holds it; to add: a seat's words reach no
  log but its own conversation, and the crew's Stop ends the cue and not the match.
- **Gap 5's form.** Kotlin's `PlatformTip`: a finger or a pen held on what has a tip, for the platform's long press and with nothing moved past the slop, shows
  the tip over the control, 12 dp clear, or under it where there is no room. From then the press is the tip's: the lift clicks nothing, and the words stay
  `LABEL_LINGER_MS`. A pen that hovers shows it after 300 ms. The place for it is `fingers.rs` `tick`, beside the hold, with the caption the cursor
  draws. What has a hold of its own (a card, a row, a menu) keeps it. To be tried on a device by `rust-android`'s walks.

### What moves in Kotlin and jumps here

Every `animate…`, `Animatable`, `Crossfade` and `withFrame…` of `neue` and `table` was read and looked for. Nothing is lost by any of these, and the look at rest is the
same. NEUE-UI §5 asks chrome to change at once and leaves the page's crossfade to kai (`Nu.kt`), so the fades of the chrome are a question of kai's and no fault.

| Kotlin | What moves there | Here |
| --- | --- | --- |
| `DeckColumn.kt` `crack` | The groups' gaps open and close over 320 ms | At once |
| `NeueCard.kt` `raise` | A selected card stands up over 180 ms | At once |
| `CardViewer.kt` `shown` | The veil of a card opened large, 120 ms | At once, with Kotlin's line pinned |
| `NeueApp.kt` `page` | A page fades into the next, 100 ms | At once |
| `NeueApp.kt` `top`, `left` | The bar and the index come out over the page, 180 ms | At once |
| `WindowFrame.kt` | A window of the World appears and fades back | At once ([known](rust-work-r76b.md)) |
| `DeskAvatar.kt` `fade` | The plate beside Ai's figure | At once |
| `Overlays.kt` | A note's and a hint's fade, 120 ms | At once |
| `Palette.kt`, `CourseMonitor.kt` | The list glides to its row | It is there at once, with the palette's line pinned |
| Compose's own wheel | A notch scrolls a list over about a tenth of a second | At once |

There, and as in Kotlin: the deck's lean and lift, the press that rises, the card in the air, the light, a phone's dock, the wheel's size, all of zen, the
card shown whole, the duel's cards, the reader's lines, dice, faces. **There is no glide for a card moved in the deck**: R3.md names one, and Kotlin has none now.

### A pin of Kotlin's with nothing of ours behind it

`world_pins.rs:105` held Kotlin's `LaunchedEffect(asking)` while ours did nothing. The 80 pinned lines of the kind (an effect, an animation, a flow watched) were
each looked for in Rust. **Two more** are like it, both in the table above: `builder_pins.rs:185` and `:186`, the viewer's veil, and `frame_pins.rs:227`, the palette's
list, whose place is ours and whose glide is not. The other 14,700 pinned lines were not asked.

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

[What the app does by itself](../start/by-itself.md) has it already, for the app as a whole, with the test that holds each. It leaves out by its own word what
belongs to a page, and gap 1 stood there. So here the pages were read: 309 effects of Compose's (`LaunchedEffect`, `DisposableEffect`, `SideEffect`) in `neue`, `table` and
the desk's own half that do more than move a focus or a list. Read by their line, and looked for in Rust where they do something by themselves and it could not be seen at once that
ours does. Looked for and found:

- **The table**: the search's seat woken, its dice, who sits across, watches let go with a change of seat, what waits said on a phone, passes by themselves.
- **Present**: *Restyled* with its way back, the pointer away while it rests, a show's end told to a take.
- **The Builder and the rest**: the groups shown over the chat as one is drawn up, the dock after typing, the first words to a finger, the reader's look at sync.
- **After a sync and a restore**: `SyncCenter.reload` against `centre.rs` `reload`, and `BackupCenter.restore` against `backups.rs` `read_back`, folder by folder.

Missing: gap 1 (mended since), and two lines of the log that a person never sees: which faces are live, in the minute's line, and *the pool on screen*, with how long opening took.

**Constants** say what the linker cannot. 59 of ours are named by nothing but a lane. Most are a table's half or a number written again where it is used. `LABEL_LINGER_MS` was gap 5.
`PRESS_ECHO_MS` is a row's pressed look, held a moment after a quick tap (Decks, Format, Siding, the reader's margin): whether ours shows a press there
at all was not looked at.
