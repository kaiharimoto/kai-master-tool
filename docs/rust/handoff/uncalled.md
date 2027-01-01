# What nothing in the Rust app calls

31 December, by r72a-decks, on the lead's line at dc9b48d358 with this branch's own on it. Made by `tools/release/uncalled.sh`: the desk's program built without
inlining, as the preview and as the app itself, and the Lounge's page, and every function of our crates that the linker left out of all three. It
found the two already known by itself.

**What it cannot see.** Some 400 of `neue-core`'s were judged by their names and words, and not one by one. A function that is called, and called at the wrong
moment, is not here either. Android's library and the Lounge's page were asked afterwards, each alone: [part 5](#5-android-and-the-lounges-page-each-alone).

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
| `neue-ai/src/crews/seat.rs` `CrewSeat` | `DuelMatches.kt`, `players` | A seat of Ai vs Ai is no task of a crew: not in the crew's log nor `desk_runs`, in no lane. The match plays the same | Gap 4, mended for after the switch (B1462) |
| `neue-core/src/input/desk_touch.rs` `LABEL_LINGER_MS` | `Overlays.android.kt`, `PlatformTip` | On a phone or a tablet a finger held on a control names it no more: Kotlin shows the control's tip clear of the finger, the lift then clicks nothing, and the words stay a second and a half. `start/unnamed.txt:601` says Rust's half is in `neue-android`; there is none | Gap 5, by reading: no device here |

Gaps 1 to 4 are mended, each in a commit of its own; the fourth is for after the switch. **Gap 5** is B1465, left:

- **Gap 5's form.** Kotlin's `PlatformTip`: a finger or a pen held on what has a tip, for the platform's long press and with nothing moved past the slop, shows
  the tip over the control, 12 dp clear, or under it where there is no room. From then the press is the tip's: the lift clicks nothing, and the words stay
  `LABEL_LINGER_MS`. A pen that hovers shows it after 300 ms. The place for it is `fingers.rs` `tick`, beside the hold, with the caption the cursor
  draws. What has a hold of its own (a card, a row, a menu) keeps it. To be tried on a device by `rust-android`'s walks.

### What moves in Kotlin and jumps here

Every `animate…`, `Animatable`, `Crossfade` and `withFrame…` of `neue` and `table` was read and looked for. Nothing is lost by any of these, and the look at rest is the
same. NEUE-UI §5 asks chrome to change at once and leaves the page's crossfade to kai (`Nu.kt`), so the fades of the chrome are a question of kai's and no fault.

| Kotlin | What moves there | Here |
| --- | --- | --- |
| `DeckColumn.kt` `crack` | The groups' gaps open and close over 320 ms | As in Kotlin, since kai asked for it on 31 December (`opening.rs`) |
| `NeueCard.kt` `raise` | A selected card stands up over 180 ms | As in Kotlin, the same day (`lean.rs`) |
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

#### The form of the first two, as it was written before kai said yes

Both are built: `--test glides`. The other eight stay at once, by kai's word.

Each in a commit of its own, Rust alone, one after the other: the card first, for it is the smaller. At rest both are pixel for pixel as they are today, so no picture
is drawn again. Where the device asks for no motion both are there at once, and a page left ends them (`Desk::put_down`), as `sizing.rs` does.

- **The selected card stands up** (`NeueCard.kt`, `raiseState`; 180 ms on the family's ease).
  - *Where.* `lean.rs` has a card's rise under a press by its name already (`Lean::pressed`). Beside it, a `motion::Glide` a name for whoever is chosen, and for whoever
    was until it is down. `leaning` reads it where it now takes `SELECT_RAISE` or nothing; `Motion::follow` aims it from the selection, `step` and `moves` run it.
  - *As in Kotlin.* The line round the card and its place over its neighbours come and go at once; only the size glides. What is pressed is the card's own place and
    never the raised picture. Two cards move at a change of selection.
  - *Held by.* The one chosen grows and the one before shrinks, in frames, and both rest; no frame is asked for after; a press on a neighbour's edge meanwhile is the neighbour's.
- **The groups' gaps open** (`DeckColumn.kt`, `crack`; 320 ms on the same ease).
  - *Where.* `Pieces::of` in `builder.rs` sets `crack` to 1 or 0, and everything after it reads that number already: the fit, the places, the names' room. It becomes a
    `Glide` of the builder's own beside `sizing`, aimed at `groups_on`, stepped in `Desk::tick` and named in `Desk::moving`.
  - *What is more than a number.* As the groups are put away the cards have no groups any more, and the gaps would close at once. Kotlin keeps the pieces and
    the bands as they were last drawn until the gap is under a hundredth (`previous`, `keptBands`), unless a card came or went. So the last `Pieces` stay in the state for as long.
    The outlines and the name tabs are drawn by `crack` as well (`alphaOf`), and are gone below a hundredth.
  - *As in Kotlin.* A change between As is, Fitted and Separate does not glide. A card dropped meanwhile lands by the places at rest.
  - *What it costs.* The deck is fitted anew at each of some twenty frames, as under the wheel. `BandCache` has to answer for the bands: they are to be cut once for the
    whole way and not at each frame, which a count holds.
  - *Held by.* Out and in, in frames, monotone, and at rest equal to a deck opened that way; a card taken out on the way; the count of the bands' cuts; `gestures` and `zen` as they are.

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

## 5. Android and the Lounge's page, each alone

31 December. The list above is of what **no** program reaches; this is of what the desk does and one of the others does not.

**Android**, by `tools/release/uncalled-android.sh`, which builds the library to be read and never run, with neither SDK nor NDK. The desk reaches 27,017 of
our functions and the library 25,607. Of the phone's own code nothing is left unreached but `Lean::begin`, a second way to a fresh reading.

1,990 are reached on the desk alone. Read by name, all of them, and held to Kotlin's 57 Android files. By design they are the desk's: Claude at your desk, the Lounge's door, the
remote's desk end, the lab, Python, training, the browser of a study, FFmpeg, Whisper, the desk's own crash screen, the memory guard. **Three are not:**

| What | Kotlin's place | What the person meets |
| --- | --- | --- |
| `Ask::Show` for a take's video, let fall in `neue-android/src/asks.rs` | `Platform.android.kt` `openNow`; `file_paths.xml`, `present/` | *Play* on a finished video, and *Play* on the note that says it is made, do nothing and say nothing. *Share* works. **B1488**, being mended by the lead for before kai's week |
| `cursor::triangle_image` | `NeueCursor.android.kt` | With a mouse on a tablet the pointer is Android's arrow, not the triangle. **B1489**, after the switch |
| (a line of its own) | `MainActivity.kt`, `calm` | In deep zen a 90 or 120 Hz screen is not asked for 60: battery alone. **B1490**, after the switch |

**The Lounge's page**, by the program that stands for it on this machine (`uncalled.sh` makes it): 4,847 functions. What the desk and the phone reach of the duel's table, of `lounge`
and of the kit and the page does not was read beside `GuestApp.kt`, `GuestHost.kt` and `:table`. Nothing is missing: what it lacks is kai's computer's end of a room, saving, replays, Ai's
own table, voice, and the builder. A screen reader's press on a place of the table (`Hands::others`, `wiring::enter_at`) reaches no page, in Kotlin's either.
