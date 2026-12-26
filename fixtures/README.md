# Fixtures

What the Kotlin app answers, written down so that other code can be held to it.

## `parity/`

Kotlin's answers for the Rust rewrite (`docs/perf/RUST-PLAN.md`, `docs/rust/R0.md`). Each file is a lane: one piece of
Kotlin behaviour, asked a list of questions.

- **Written only by Kotlin.** `ParityFixturesTest` (`app/core/src/jvmTest/.../core/parity/`) computes every answer by
  calling the Kotlin code. Never edit a file here by hand: the manifest holds each file's SHA-256, and the test
  compares the folder byte for byte with what Kotlin answers.
- **Synthetic only.** Every input is a value written in `ParityLanes.kt` or drawn from a seeded generator there. The
  exporter reads no file, no profile and no environment, and a test holds it to that. This repository is public:
  nobody's decks, guides, artwork or keys belong here.
- **Read by Rust.** `rust/crates/neue-lanes` answers every case from the ported code and compares
  (`cargo xtask parity`, from `rust/`), then asks the cases that agreed once more in reverse order, so a port that is
  right only in the file's order fails. A key given twice in any object makes a file unreadable.
- **Held by wrong ports, not by counts.** Each lane's floor (`rust/crates/neue-lanes/src/lib.rs`) is its count when it
  last changed: it says how many questions there are and not which. What holds a question is a wrong port that fails
  on it: `cargo xtask mutants` builds each one listed in `neue-lanes/src/mutants.rs` and requires its lane to fail. A
  case that is taken out lets its wrong port through, and the gate says so. A public function of the port that no lane
  asks fails `neue-lanes/tests/coverage.rs`.

To write them again after a deliberate change to Kotlin's behaviour:

```bash
cd app && NEUE_PARITY_WRITE=1 ./gradlew -Pmastertool.android=false :core:jvmTest --tests '*ParityFixturesTest' --rerun
```

Then port the change to `rust/` and commit the Kotlin change, the fixtures and the port together.

CI holds the port to the Kotlin of the same commit as well as to the files: it writes a fresh copy to a new folder and
compares the two (`cargo xtask parity --fresh <folder>`, which refuses the committed folder itself):

```bash
cd app && NEUE_PARITY_OUT="$PWD/../../parity-fresh" ./gradlew -Pmastertool.android=false :core:jvmTest --tests '*ParityFixturesTest'
```

With `NEUE_PARITY_WRITE` or `NEUE_PARITY_OUT` set the test always runs: Gradle never takes it as up to date or from
its cache, because a skipped test writes nothing. Setting both is refused.

## `duel-evening/`

`prints.txt`: a thousand whole duels between the app's own players, each a number and the print of its line: the first sixteen signs
of its SHA-256. A line says who won, how, in which turn, after how many cues and moves, the print of the log, how the same duel went at
a room's table, and every move a seat was refused. Kotlin plays them in `DuelEveningTest` (`app/core/src/jvmTest/.../core/duel/`; its head
says how), and `cargo run --release -p xtask -- duel-gate` plays them in Rust and compares. Two stand whole in `parity/duel-evening.json`.

`hands.txt`: the same of a thousand tables played by hand (`HandsEvening.kt`; `duel-gate --hands`): any row or key of a card's verbs on any
card, each move taken back and made again, the replay stepped, cut and branched, the record read back, and a match of three with
siding between. Eight stand whole in `parity/duel-hands.json`.

## `old/duels/`

Two duels of each of seven releases, 1.0.76 to 1.3.6, made up and written by that release's own code with everything it knew (tokens, locks,
attacks, dice, chains, moves put into the past, who made each move, the engine's marks, a fork's own table), and `told.txt`: the SHA-256 of
what this tree's Kotlin makes of each, the table and the words at every step. `neue-lanes/tests/long_ago.rs` holds the Rust to them.
`tools/rewrite/long-ago.py` writes hundreds more and says where the two part; the prints are its `.now` files'.

## `takes/`

A second of a made-up talk, recorded by each app for the other to make a video of (`docs/present/RECORDING.md`). `kotlin/` is written
by `TakeFixtureTest` in `app/neue` and rendered by `neue-pages/tests/present_render.rs`; `rust/` is written by the second and rendered by
the first. `NEUE_TAKES_WRITE=1` records either again. The Rust half needs FFmpeg beside it (`NEUE_FFMPEG=<its folder>`, `--ignored`).

## `ui/`

What Neue UI looks like in Kotlin, for the rewrite's rule "same pixels, same law" (`docs/perf/RUST-PLAN.md` §1,
`docs/rust/R0.md`). Sample words in the app's own fonts and the theme's own colours: nothing of anyone's.

### `ui/tokens.json`

The three looks, each standard and at High contrast, the type ramp, the two font files by size and hash, the grid and
the motion times, as `NuColors`, `NuType`, `NuGrid` and `NuMotion` answer them. `UiTokensFixtureTest`
(`app/neue/src/jvmTest/.../neue/`) holds the file byte for byte to what Kotlin answers, and writes it:

```bash
cd app && NEUE_UI_TOKENS_WRITE=1 ./gradlew -Pmastertool.android=true :neue:jvmTest --tests 'com.kaiharimoto.neue.UiTokensFixtureTest' --rerun
```

### `ui/specimen/`

The type specimen `r0`: eight lines of Instrument Sans and four swatches on a 640 × 360 dp page, in Light, Dark and
Material, each standard and at High contrast, at density 1 and 2. Twelve pictures, `specimen-<look>[-high]-<n>x.png`,
drawn by the app's own theme and kit in the headless studio (`SpecimenStudio.kt`), each beside a sidecar of what
Compose measured: every line's box, width and baseline, every swatch's colour, the tokens and styles in force, the
fonts by hash and the renderer's settings. `controls/` holds three pictures the studio drew wrong on purpose (the
other cut, another face, one token a step off), so that the comparison can be shown to notice each.

- **Written only by the studio.** `manifest.json` names every file by SHA-256 and every picture by the hash of its
  pixels, and a folder with a changed, missing or extra file does not read. To draw it again after a deliberate
  change to the theme, the kit, the fonts or Compose's version:

  ```bash
  tools/shoot.sh --specimen=r0 --commit="$(git rev-parse HEAD)" --out="$PWD/fixtures/ui/specimen"
  ```

  `commit` in the manifest is the tree the app was built from when it was shot. It is a note, and is not compared.
- **Drawn on Linux.** Skia hints text one way on Linux and another on Windows and the Mac, so these are Linux's
  pictures, from Skia's raster surface with no GPU. Five separate runs of the studio wrote the same bytes, and CI's
  `specimen` job (`rust.yml`) shoots again at every commit and demands the same pixels and the same measures.
- **Read by Rust.** `rust/crates/neue-specimen` reads the folder and compares a render with it, and
  `cargo xtask specimen` (from `rust/`) is the gate.

### `ui/kit/`

The kit's own specimen page (`tools/shoot.sh --kit=specimen`, `KitStudio.kt`): every component of Neue UI's kit on one
1920 × 1080 page, drawn by the app's theme and kit in the headless studio, in Light (`kit-light.png`) and Dark
(`kit-dark.png`), with made-up words where the studio's page names a real card (`--kit-words=made-up`).
`bounds.json` is where every element of the page was laid out, in pixels of the page, by a stable name
(`--kit-bounds=`); it is the same in both looks. The Rust kit draws the same page and is held to it: every element
where Kotlin's is, and the pixels within the raster bound (`docs/rust/R3.md`). Drawn on Linux, as the specimen is:

```bash
tools/shoot.sh --kit=specimen --kit-words=made-up --kit-bounds="$PWD/fixtures/ui/kit/bounds.json" --out="$PWD/fixtures/ui/kit" --name=kit-light
tools/shoot.sh --kit=specimen --theme=ink --kit-words=made-up --out="$PWD/fixtures/ui/kit" --name=kit-dark
```

### `ui/builder/`

The builder's made-up scene, the Rust rewrite's reference for the builder (`docs/rust/R3.md`): sixty made-up cards in
YGOPRODeck's shape (`pool.json`, every name "Made-up ...", every passcode in the 900000000s), a forty-card deck of
them with its Extra and Side Decks and five made-up groups reaching into both (`deck.ydkx`), and each card's small picture (`art/<passcode>.png`), shapes in its
frame's colour drawn from its passcode. Nothing in it is a real card or a real picture. `tools/rust/builder_scene.py`
writes it and, with `--check`, fails when the committed files are not what it writes. The studio seeds its pool and
imports its deck with `--scene=`, so a shot of the builder draws nothing from YGOPRODeck:

```
tools/shoot.sh --page=builder --scene="$PWD/fixtures/ui/builder" --data=<an empty folder> --ai-off=true
```

`shots/` holds the studio's pictures of that scene, the references the Rust builder (`rust/crates/neue-pages`) is held
to, each beside the Compose semantics tree the studio wrote with it (`--semantics=`): one JSON object a line, every
node's `bounds` (left, top, right, bottom, in pixels of the 1920 × 1080 page, clipped to what is on screen) and its
properties by name (`Text`, `ContentDescription`, a card face's name, `Role`, ...). `plain` is the builder in Light with
the groups off. Two shots into empty folders give the same picture byte for byte and the same nodes, bounds and
properties; a node's `id`, its order, and the names Java gives an action's lambda differ between runs, so the file is
read by its bounds and properties, never compared as bytes:

```
tools/shoot.sh --page=builder --scene="$PWD/fixtures/ui/builder" --data=<an empty folder> --ai-off=true \
  --out="$PWD/fixtures/ui/builder/shots" --name=plain --semantics="$PWD/fixtures/ui/builder/shots/plain.semantics.jsonl"
```

`groups-fitted`, `groups-as-is` and `groups-separate` are the same scene with the groups out in each arrangement
(`--groups=true --arrange=fitted|as_is|separate`, each into an empty folder; `fitted` is also what `--groups=true` alone
draws, the preference's default). They are the references for the builder's groups: `neue-pages/tests/bounds.rs` holds
every named element of each to its bounds, and `tests/pixels.rs` and `cargo xtask builder-page` hold each to R3's raster
bound, round every card too, where a group's outline and name tab are drawn.

`dark` is the plain builder in Dark (`--theme=ink`), shot the same way into an empty folder, with `--name=dark` and its
semantics tree; its named elements stand where the plain shot's do. `selected` is the plain builder with the Main Deck's
fourth card selected (`--select=main:3`): that card raised over its neighbours and framed, and the side column reading
it. A box in the raised card's layer is read where it is drawn, a fraction of a pixel off the grid, so its bounds in the
semantics tree are not whole pixels. Each was shot twice into empty folders, the same picture byte for byte and the same
named bounds both times.

### `ui/decks/`

The studio's pictures of the Decks page, a deck's versions, its History, its codes, its picture and the crop of a card's
own art, each with its semantics tree cut to what the Rust tests read. They show the made-up scene above.
`shots.json` lists the studio's flags for each. Draw them with no network, or a real set's name gets in. `neue-pages`'
`tests/decks_shots.rs` holds the Rust page to them.

### `ui/builder/gestures/`

The builder's gestures and keys as Kotlin answers them, played on the made-up scene: what the Rust builder's hands
(`rust/crates/neue-pages/src/desk.rs`) are held to. `scripts.json` lists each script by name, what it does in words, an
optional search typed first (`query`) and its steps (`gestures`), which the studio plays through the app's own handlers
(`--gestures=`, `app/studio/.../GestureStudio.kt`): `left`, `right`, `shift-right`, `left-hold`, `right-hold` at
fractions of the page; `drag@x,y>x,y`, pressed, moved in 16 steps a frame apart and let go; `key@ctrl+shift+z` through
the window's key handler; `move@x,y`; `leave@x,y`, the pointer moved there and out of the window; `wheel@x,y,dy` and
`shift-wheel@x,y,dy`, the pointer moved there and the wheel turned `dy` notches, down for a positive one, as a window
hands Compose a wheel (across the page with Shift held, one line a notch for an event with no AWT event behind it); and
`rest@ms`, frames drawn for that long by the wall's clock, so a note has gone and Auto save has written the deck before
the picture.
Every script but `cursor` ends with the pointer out of the window, so nothing is hovered and no pointer is drawn;
`cursor` leaves it resting on a pool card, for the triangle the studio draws there, the card's caption beside it and
the card read in the side column.

Beside each script the studio leaves `<name>.log`, the whole deck by passcode after every step with the selection, the
history, the search, the lens, the arrangement and whether the pool and the side column are out, and in a script that
turns the wheel the deck's size and the groups' gap as stored (`zoom=`, `gap=`); `<name>.png`, the page
at the end; and `<name>.semantics.jsonl`, its semantics tree, read as `shots/` reads one.
`neue-pages/tests/gestures.rs` plays every script through the Rust builder and requires the same log after every step
and every named element of the last page at the same bounds, and `tests/pixels.rs` its pixels within R3's bound.
`tools/rust/builder_gestures.py` shoots them, each into an empty data folder, and `--compare` holds two shootings to
each other (the same logs and pictures byte for byte, and the same semantics by bounds and properties). Two shootings
were the same before these were committed:

```
tools/rust/builder_gestures.py --out <scratch>/a && tools/rust/builder_gestures.py --out <scratch>/b
tools/rust/builder_gestures.py --compare <scratch>/a <scratch>/b
tools/rust/builder_gestures.py      # into this folder
```

### `builder/`

What the builder does with the deck in Kotlin, for the Rust builder (`rust/crates/neue-pages/src/builder_asked.rs`): scripts on
made-up cards and decks, each step played through the app's own `DeckBuilderState`, `NeueDrag` and `CardActions`, with what it
answered, what was said, and what it changed. `edits.json` is every change to the deck, its groups, sets and questions, with undo,
redo and History's words; `drops.json` a card carried and let go; `hands.json` presses on cards, their menus and the keys that act
on the card chosen; `kept.json` what becomes of a deck that is not saved when another takes its place, Auto save on and off;
`words.json` the questions, History's menu and the bands the groups stand in. `BuilderFixtureTest` (`:neue`) holds them to Kotlin, writes them with `NEUE_BUILDER_WRITE=1`, and draws as
many more as are asked for with `NEUE_BUILDER_STIR=<first>-<last>` and `NEUE_BUILDER_OUT=<folder>`, which the port is asked with
that folder in `NEUE_BUILDER_ASKED`:

```
NEUE_BUILDER_STIR=1000-1599 NEUE_BUILDER_OUT=<scratch> tools/rewrite/neue-tests.sh '*BuilderFixtureTest'
(cd rust && NEUE_BUILDER_ASKED=<scratch> cargo test -p neue-pages --lib builder_asked)
```

### `pages/`

What a person's steps on a page do in Kotlin, the page itself composed and its own controls pressed, for the Rust pages: after each
step everything the page says, in the order it is read, what is kept of it, and the note. `siding.json` is the Siding page
(`rust/crates/neue-pages/tests/siding_asked.rs`): copies sided and taken back, notes, opponents made, changed, linked and removed,
another deck sided, and plans that Ai or another device writes meanwhile. `prep.json` is Prep on its five tabs (`prep_asked.rs`):
the event's fields and choices, games and rounds logged and taken back, versions and sources, siding plans drilled, with the whole
document after each step; its days are written by how far off they are, and its moments and new ids as none in particular. `format.json` is Format
(`format_asked.rs`): webs and their decks, menus, files picked and handed out, the matchups and the event. `decks.json` is Decks (`decks_asked.rs`), and `shootout.json` Shootout (`shootout_asked.rs`): hands judged, one card against another, the results and the hands behind them, with every hand as it is kept. `present.json` is Present (`present_page_asked.rs`): presentations made, found, copied and deleted, and one made in the editor by its bar, list, panel, dialogs and keys, with the presentation as it stands. `world.json` is Ai World's desktop (`world_asked.rs`): icons, windows, the taskbar, the launcher, files, scripts run, pages and the studies, with the desk and every file of the worlds. A step's `words` are where they differ from those before,
how many went and what came; a card is `[its place in cards]`, a field's words stand after `=`. `PageFixtureTest` (`:neue`) holds
and writes them as `builder/` is, with the same variables. A script of 1000 or more, with `"phone":true`, is played on a phone: upright, or lying down for Present.

### `ui/frame/`

The window's frame round the builder on the made-up scene, in the states a person puts it in: what the Rust shell
(`rust/crates/neue-pages/src/shell/`) is held to. `shots.json` lists each shot by name with the studio's flags for it: the
looks (Light and Dark in High contrast, Material at both contrasts and under a menu and a dialog, its motion held still),
the index out over the page and pinned beside it, the command palette, the help, a menu, a dialog, a window 860 pixels
wide, a phone upright, lying down, at 360 dp and with its More open, and a tablet with its gestures. Beside the list stand the studio's picture of each
and its semantics tree, read as `ui/builder/shots/` are, with two things left out of it: what a node can do (a name Java
gives anew each run), and the rows a list keeps past its edge, which have no box to hold anything to.

`neue-pages/tests/frame.rs` holds every word of each to its place and the pixels to R3's bound. On a desk it reads the
whole window. The builder's page on a finger's screen is not Kotlin's yet, so there it reads the bar, the index and what
stands over the page (`tests/common/frame.rs`, `SHOTS`). `tools/rust/frame_shots.py` shoots them, each into an empty data
folder, and `--compare` holds two shootings to each other; the two before these were committed were the same but for
a few cards' pictures on the phone lying down, still loading in one of them, outside what is read there:

```
tools/rust/frame_shots.py --out <scratch>/a && tools/rust/frame_shots.py --out <scratch>/b
tools/rust/frame_shots.py --compare <scratch>/a <scratch>/b
tools/rust/frame_shots.py      # into this folder
```

### `ui/companion/`

The Duel Companion worked by the studio on the made-up scene, the reference for the Rust companion (`docs/rust/R5.md`,
R5.3). `phone.txt` and `lying.txt` are the scripts, a step a line, which the studio plays through the app's own controls by
the words on them (`--companion=`, `app/studio/.../CompanionStudio.kt`): `press <words>`, or the second that says them
with `#2`; `type <words>`; `shot <name>`. `phone/` and `lying/` hold each shot's picture and its semantics tree, read as
`ui/builder/shots/` are: the match board and its dialogs, the notes, Standby, and Cards from the gallery to a face with
its foil and its words. The round's clock is never started and a face is level, so nothing in a shot moves.
`neue-pages/tests/companion.rs` plays the same scripts through the Rust companion's own hands and holds every word to its
place and every pixel to a few levels. A shooting begins from an empty data folder and an empty `XDG_DATA_HOME`, where
the match is kept:

```
XDG_DATA_HOME=<an empty folder> tools/shoot.sh --page=builder --scene="$PWD/fixtures/ui/builder" --data=<an empty folder> \
  --ai-off=true --form=phone --touch=true --width=1080 --height=2201 --density=2.625 \
  --companion="$PWD/fixtures/ui/companion/phone.txt" --out="$PWD/fixtures/ui/companion/phone" --name=page
```

`lying` is the same with `--width=2201 --height=954` and its own script and folder. The studio also writes `page.png`, the page
as the script leaves it, which is not kept.

### `ui/bound/`

The two controls of R3's raster bound (`docs/rust/R3.md`, `--require bounded`), each twelve pictures and sidecars in
the specimen's shape: R0's skia trial drawn at Compose's own text settings (`compose-settings/`, the same bytes as the
trial's committed hashes, `rust/trials/skia/round-1/pictures.sha256`), and drawn at a text contrast of 0.3
(`contrast-0.3/`), the nearest wrong setting measured. `cargo xtask specimen` judges both on every run: the first must
be within the bound and the second outside it. Drawn on Ubuntu 24.04 with the system's FreeType 2.13.2.

A render is compared in four steps, and a picture has to get through each before the next means anything. The
tolerances are constants in `neue-specimen/src/lib.rs`, fixed before any toolkit was tried:

| Step | What has to hold | Room |
| --- | --- | --- |
| Presence | All twelve pictures and sidecars are there, read, are the reference's size and measure eight lines. A missing picture is that picture's failure, never one comparison fewer. | none |
| Tokens | The page's colour, and every pixel of every swatch. | none |
| Layout | Each line's ink is where the reference's is, read from the pixels (ink is more than 32 levels from the page). What the render's own layout measured for the line's width and baseline. The line's box height. Nothing but the page outside the lines and swatches. | 1 pixel for the ink's edges, 0.5 dp for the width and for the baseline, none for the rest |
| Raster | Inside the lines' bands, the largest difference of any pixel gives the class: `equal` (0), `eighth` (at most 32 levels of 255), `quarter` (at most 64), `beyond`. The counts over 0, 8, 32, 64 and 128 levels say how many pixels are near it. | stated by whoever asks: `--require <class>` has no default |

Beside the raster the report says how much ink each line holds against the reference's. The family's two cuts differ
by about a quarter on every line, so a ratio more than 0.12 from 1 reads as the other cut. It is a diagnosis and
decides nothing: a renderer's own text gamma moves it too, most of all in the dark looks.

A render never sees the answers. `cargo xtask specimen --brief <folder>` writes what to draw, one file a picture: the
page, the tokens, the styles with how each sets its line height, each line's words, style, colour and place, each
swatch's layers, and what Kotlin's picture was drawn with (`drawnWith`: the engine and its text settings). It holds
none of what Kotlin measured or drew. The render writes `<name>.png` (8 bits a channel, opaque) and `<name>.json`:

```json
{
  "name": "specimen-light-1x",
  "renderer": { "name": "…", "version": "…" },
  "settings": ["every setting changed from the toolkit's defaults, in words"],
  "lines": [{ "box": { "width": 130, "height": 16 }, "measured": { "width": 129.48, "baseline": 12.32 } }]
}
```

with one entry of `lines` for each line of the brief, in pixels, from the toolkit's own layout. A measure the toolkit
cannot give is left out or written as `null`: that line is then wrong at the layout step, and the picture's pixels
are still compared. `rust/trials/README.md` has the trials' protocol and what each toolkit is asked to reach. Then:

```bash
cd rust && cargo xtask specimen --candidate <folder> --require quarter --report report.json --differences <folder>
```

## `ai/`: a provider's bad days

`bad-days.json` is what a provider sends on them, byte for byte, written by `tools/rewrite/bad-days.py` alone; every name in it is
made up. `bad-days-told.json` is what came of each in the Kotlin app, written by `BadDaysTest` with `NEUE_BAD_DAYS_WRITE=1`. That
test and Rust's `bad_days_tests` (`neue-runs`) live every day over a connection of their own and are held to it.
