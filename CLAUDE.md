# CLAUDE.md

For whoever opens this repository to change the app. It is the whole of what you need to begin; each area has
[a short page of its own](docs/areas/) with how to add the usual thing to it. What was, and why, is in `docs/`.

## What this is

**Neue Master Tool** is a Yu-Gi-Oh! deck builder and tournament preparation tool, by kai. It runs on Windows, macOS, Linux and Android, and
friends duel at a person's tables from a browser. It is written in Rust and drawn with Skia: one window, no web view, no toolkit's widgets.
Ai, the assistant in it, uses the same pages through tools of its own. The app was Kotlin until 2.0.0. A comment that names a `.kt` file says
where a rule came from, and the Rust is the truth now.

**While `app/` is still in the tree, it is the way back, and nobody touches it.** The last Kotlin app is built from it if 2.0.0 has to be taken back.
Until kai closes that way, at least 30 days after the switch, the Rust app stores nothing the Kotlin one cannot live with:
[the rules](docs/areas/storage.md#while-the-way-back-is-open).

## Where a thing goes

Everything is in `rust/crates/`. A rule goes as far down this list as it can.

| Crate | Holds | Never |
| --- | --- | --- |
| `neue-core` | Every rule and every format: decks, search, the duel and its engine, Ai's catalogue and memory, sync, Present, the World | Draws, opens a file, reads a clock, reaches a network |
| `neue-kit` | The look: type, colour tokens, layout, the controls | Knows a page |
| `neue-pages` | Every page and dialog, what is held behind them, what Ai's tools do | Opens a socket, talks to a model |
| `neue-host` | What any window needs of the app: input, saving, the log, the memory guard | Knows which system it is on |
| `neue-app`, `neue-android` | The window on a desk, the activity and APK on Android | Hold a rule somebody could test without a window |
| `neue-runs`, `neue-ai` | Ai at work: the panel's run, crews, schedules; the providers and their wire | Draw |
| `neue-store`, `neue-profile` | The database, files, keys, backups; the one way into the data folder | |
| `neue-net` | Every socket | |
| `neue-operator` | Claude at your desk: a server on this computer, off until the person turns it on | Shares a tool with Ai |
| `neue-guest` | The Lounge's page in a browser (WebAssembly), over `neue-pages` | |
| `neue-script`, `neue-prior`, `neue-foil`, `neue-takes`, `neue-sound`, `neue-devices` | The World's JavaScript; the Mapper's network; the foil without a graphics chip; recording a talk; sound | |
| `neue-lanes`, `neue-parity`, `neue-specimen`, `xtask` | What holds the rest: the answers, the pictures, the workspace's commands | Ship |

| Area | Its page |
| --- | --- |
| Builder, Decks, Siding, Format, Prep, Shootout, Settings; the frame round every page; **a key**, a setting's row and a page, wherever they are | [builder](docs/areas/builder.md) |
| The look and its controls | [kit](docs/areas/kit.md) |
| Duel, the effects engine, the search, Gameplay Mapper | [duel](docs/areas/duel.md) |
| Ai: the panel, tools, memory, providers | [ai](docs/areas/ai.md) |
| Crews, schedules, Sleep, Heavy Swarm, the phone remote | [crews](docs/areas/crews.md) |
| A night's work on a deck: its goals, the tray *Your yes or no*, the rules made of Ai's mistakes, the morning report, what is weak | [nights](docs/areas/nights.md) |
| The guide's book, its reader and its exports | [guide](docs/areas/guide.md) |
| Present | [present](docs/areas/present.md) |
| Ai World | [world](docs/areas/world.md) |
| Settings documents, files, backups, sync | [storage](docs/areas/storage.md) |
| The Lounge and two devices at a table | [lounge](docs/areas/lounge.md) |
| Android | [android](docs/areas/android.md) |
| Claude at your desk | [operator](docs/areas/operator.md) |
| A release: the numbers and names that can never change | [release](docs/areas/release.md) |
| What kai decided, that no test says | [decisions](docs/areas/decisions.md) |

## Build, run, test, see

From `rust/`. The toolchain is pinned in `rust-toolchain.toml`. On Debian or Ubuntu:
`apt-get install clang cmake libfreetype-dev libfontconfig1-dev libasound2-dev`.

```bash
cargo run -p neue-app                                  # the app, on a data folder apart from the real one
NEUE_RS_DATA_DIR=/some/empty/folder cargo run -p neue-app
cargo run -p neue-app -- --scene ../fixtures/ui/builder  # a made-up pool and deck; nothing is kept, nobody is asked
cargo test -p neue-pages --test settings               # one file of tests; most work needs two or three
cargo test -p neue-core                                # the rules
cargo xtask parity                                     # every kept answer: three to twelve minutes; --lane <name> asks one
cargo fmt --all && cargo clippy --workspace --all-targets --locked -- -D warnings
```

- **Never build with `--features switched` to try something.** That is the app itself: it opens the person's real data folder.
- **Set both for the whole session, before the first build**: `export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`. They save the memory and most of
  the disk: seven test programs took 23 GB without the second. One shell that forgot them builds everything again, large.
- **Building everything takes memory.** On four cores and 16 GB use `-j 3`. `cargo test -p neue-lanes`
  takes tens of minutes: name the test files you want of it. `cargo run --release -p xtask -- parity` answers every lane in a few minutes,
  after a long first build. Ask by lane while you work, and the whole before you push.
- **The folder `target` fills a disk** all the same after some days. What may always go is
  `target/debug/incremental` and the test programs (files without an ending in `target/debug/deps`).
- **`cargo test` stops at the first program that fails**, and the rest are then not run: with several, or after a red one, add `--no-fail-fast`.
- **Every test at once** is `tools/release/every-test.py`. `cargo test --workspace` builds 90 GB of programs before it runs one; this needs 15.
  An ordinary change does not need it here: `rust.yml` runs them all.
- **Look at what you drew.** Every picture test draws without a screen. `NEUE_SHOTS_OUT=/tmp/shots cargo test -p neue-pages --test zen_shots`
  writes what it drew; the page's states are listed in `fixtures/ui/<page>/shots.json`. For a state of your own, `Window` in
  `neue-pages/tests/common/window.rs` opens the app, clicks by name (`w.click("…")`), asks whether a name can be pressed (`w.has("…")`), reads what is said (`w.says("…")`) and draws.
  A test begins `use neue_pages_common as common;`: that folder is built once, as a crate, and a new file in it is a `pub mod` of its `mod.rs`.
- **Written, tested and called by nothing** is a fault no test here sees: five were found on 31 December 2026, a whole seat of a swarm among them.
  `tools/release/uncalled.sh` names what no program reaches, and `tools/release/uncalled-android.sh` what the desk reaches and the phone does not, by what the
  linker keeps, on Linux, in ten minutes each. Ask after a large piece of work. A name that is new there is one to look at.
- **On Android** `rust/crates/neue-android/README.md` builds the APK and `walk.sh` walks it on an emulator.

## The kept answers

**Ask them before you change anything**: `cargo xtask parity`, and the picture, tool and `_asked` tests of your area, on the commit you begin from. What is red
then is not yours: write it down, tell kai, and write none of it with your own. Asked afterwards, nobody can tell the two apart, and `--write` keeps both.

`fixtures/parity/` holds some four hundred files of questions and answers, a **lane** each, and `rust/crates/neue-lanes` asks them of the
code. They were written from the Kotlin app; now they are what the app does today. A lane that differs means one of two things:

- **You did not mean it.** The code is wrong. This is why they are kept.
- **You meant it.** `cargo xtask parity --write --lane <name>,<name>` writes the new answers, and prints each kind of change once with how
  many answers it moved. Read that, then the diff of `fixtures/parity/`: every changed line is a changed behaviour, and the commit says why.
  A lane that agrees is left as it is.

Unsure whether it was red before? Ask it on the commit before yours, in a worktree with a build folder of its own: a shared one reads the other tree's answers.

**Run the whole of `cargo xtask parity` once your change is written**: it names the lanes that moved, and they are seldom the ones you would
guess. One setting moves five, one key two or three, one tool of Ai's three or four. Then write those, by name. It reads files of the tree as it goes,
so change, stash and switch nothing until it is done. A lane that differs prints its cases first, with the kept answer as "Kotlin": the summary
is at the end.

- **Put a new row at the end of its list** (a key, a tool). Some lanes ask by place in the list, so a row in the middle moves every answer
  after it, and nobody can read what changed.
- **Some answers are a sum in place of the words** (`"sha256"`): `stored-docs` nearly all, a tool's words in `ai-catalogue`. Keep their words
  first, on the commit before your change, which takes three to ten minutes: `cargo xtask parity --words --lane stored-docs`. They go beside the build, and from then on a
  difference and `--write` both say what changed in words.
- **To ask something new**, add a line to the lane's file with `"expect":null`, then `--write --lane` that one first: until then the file does
  not fit the manifest, and the whole of parity refuses it.

**The pictures, Ai's conversations and the pages' steps** (`fixtures/ui/`, `fixtures/tools/`, `fixtures/pages/` and `fixtures/builder/`) are kept the same
way, and the test that holds them writes them.
**Run it first without writing**: it writes whatever differs, also what was wrong before you came.

```bash
NEUE_ANSWERS_WRITE=1 cargo test -p neue-pages --test settings_shots   # only the pictures that differ, with the words on them
NEUE_ANSWERS_WRITE=1 cargo test -p neue-pages --test tools            # only the calls that are answered otherwise
NEUE_ANSWERS_WRITE=1 cargo test -p neue-pages --test shootout_asked   # only the steps that say or leave something else
```

Which test holds a page's pictures: `grep -l '"shootout"' rust/crates/neue-pages/tests/*.rs`, by the page's folder in `fixtures/ui/`; a part of
a page may have a folder of its own (`takes` is Present's). The steps of
Decks, Format, Prep, Present, Shootout, Siding and World are in the page's `_asked`; the builder's in `cargo test -p neue-pages --lib builder_asked`. A step
presses by place ("the third there is"), so a new thing to press moves the presses after it, and the script goes another way from there: read whether
it still does something worth keeping, and where a place is no more, give the step another number in the file by hand.

Run the test again without it: it has to pass. (While a state that was never drawn is written, the test that asks for every state's picture
may be red once. `--test every_picture` asks it of every folder, in a moment.) **Look at every picture written, beside the old one**, before you commit it. A new state of a page is
a line in its `shots.json`, most often with a flag of its own that `neue-pages/tests/common/<page>.rs` reads to bring the page there; and a new call a line in the conversation's file with its `tool` and `input` alone; the same command draws and
answers them. A picture written here is held to every word and every pixel's bound. An older one, drawn by the Kotlin app, is allowed what
`tests/common/compare.rs` names. Never widen a bound or drop a state to pass.

**Whole crews** are kept too: `fixtures/crews/`, asked by `cargo test -p neue-runs crews_played` in some eight minutes. What you meant is written by `NEUE_ANSWERS_WRITE=1 cargo test -p neue-runs --lib crews_played`. A tool that
a crew is offered and Kotlin never had is a line in `TOOLS` of `neue-ai/tests/common/only_here.rs`, and is then left out of what is compared.

**A new public function of `neue-core` or `neue-store` is asked by a lane**, or `neue-lanes/tests/coverage.rs` is red. Most often one line more in the
lane's runner does it, and `--write`. What an asked function reaches may stand in `THROUGH` there instead, with the reason, but only if `neue-core` or a
file listed under `users` calls it. A file that has no Kotlin before it stands in `OWN`, with the test that asks all it offers.
`neue-lanes/src/mutants/` lists wrong versions of the code that a lane must notice. If you change a line one of them names,
`neue-lanes --test stale` says so: move it to the line as it reads now, never delete it to pass.

## How a change is made

[In which order, where each part goes and how long each check takes](docs/areas/new-feature.md), for whoever begins a new feature.

1. [Ask the kept answers](#the-kept-answers) first, and say so if one is red already. Then write the rule in `neue-core` with a test, and what draws it or calls it.
2. Run fmt, clippy over the workspace, the tests your area's page names, the whole of `cargo xtask parity`, and
   `cargo test -p neue-lanes --test coverage --test stale --test rest_law`.
3. Look at a picture of it on a desk and on a phone, in Light and Dark.
4. Commit in British spelling: one plain sentence for a subject. No model's name in the message's own words or in
   the files, but where the app itself lists models; the attribution line at the end stays as it is given to you.
5. Push to a `claude/**` branch. `rust.yml` runs it on Linux, Windows and both kinds of Mac, `rust-android.yml` on a tablet and a phone.
   `rust.yml` runs every test of the workspace in one step and names none, so a test you do not find by name there is run all the same.
   A path's separator and a key's name (`Ctrl` or `⌘`) differ there: a test that says one says both.

**"mt".** A prompt of kai's that begins with `mt` or `mt:` asks for a team: leave those letters out, break the task into two to four parts, start two
or three agents on them, bring their work together, and report back.

**Ship every change.** kai judges the app on their own machines, so finished work is a release, not a branch. Standing permission is given.

1. Every job green on the commit, and the two trials that few pushes or none start, by hand: `rust-switch-trial.yml`, and
   `rust-release.yml` without `publish`. A test that failed once is a no for that commit, green or not when it is started again: the mend is a new commit.
2. `docs/releases/<version>.md`: what a person will notice, and any change to what is stored. A crash that is mended is named:
   `Fixes crash <id>`. Written before, or on top of the tested commit as words alone, which its tests then stand for.
3. `python3 -I tools/release/passed.py <sha>` says yes. Fast-forward `main` to that commit: `git push origin <sha>:main`.
4. `gh workflow run rust-release.yml --ref main -f version=<version> -f commit=<sha> -f publish=true`. It asks the same again and publishes
   nothing else. Without `publish` it builds, installs and starts all five packages and releases nothing. The version is one above the newest
   of both tracks; raise the minor only when asked. A tag, a package's name or a code that installed apps go by [never changes](docs/areas/release.md).
5. Read back that `neue-v<version>` has four files and `v<version>` has the APK. "Started" is not "shipped".

A change to documents or tests alone needs no release: say so. How the workflow works: `docs/release/rust-release.md`.

## Stored data outlives every version

People's decks, guides and settings were written by older builds, and other devices still run them. All of it is in
[storage](docs/areas/storage.md); the rules:

- **A stored field is only ever added**, with a default. Never renamed, never removed, never given another meaning. An older build skips what
  it does not know, **but for the few files that are read strictly**: see how a thing is read before you add to it, and where it is strict put the
  new thing [beside it](docs/areas/storage.md#while-the-way-back-is-open). Held by `neue-store/tests/old_shapes.rs`: when a shape changes, add the old one to
  `fixtures/old/documents.json` in the same commit.
- **What cannot be read is left alone and said**, never written over. Held by `neue-host/tests/faults.rs`.
- **A document that is a bare list stays a bare list.** Wrapped in an object, an older device reads nothing and writes its own over it.
- **The database's schema rises by a new migration**; one that shipped is never edited. Held by `neue-store/src/schema/tests.rs`.
- **What the last release stores, this one reads**: `cargo xtask kept <its tag>`, run by `rust.yml` and by the release.
- **Every setting is sorted**: does it travel to the person's other devices, or stay? Held by `neue-core/tests/sync.rs`.
- **Every old backup restores.** Held by `neue-store/tests/kotlin_backups.rs`. None is ever removed.

## The repository is public

- **Made-up cards, decks, names and art only**, in tests, pictures and documents: ids from 900000001 up, "Made-up Dragon". Never a real
  card's picture, nobody's deck or words, no key, address or token. `neue-parity` refuses a lane's file that looks private.
- **A fault that could be used against people is told to kai privately** until it is mended.
- **What a person sends us holds none of their words**: a log line, a crash report and the diagnostics file name kinds and counts. Held by
  `neue-host/tests/planted.rs`.

## The laws

A law is a rule a test holds. When one fails, it is telling you what the app promises: change the code, not the list, unless what you add is
truly the exception, and then write why beside it.

**The look** ([kit](docs/areas/kit.md))

| Law | Test |
| --- | --- |
| Paper and ink: no box, line, icon, shadow, gradient, rounded corner, capitals or colour in the app's own parts. One family, two weights, three sizes. Content (cards, charts, slides) is named file by file | `neue-kit --test law` |
| Words can be read over their ground in every look | the same |
| Everything that can be pressed has a name and a state, and does something or says why not | `neue-pages --test screen_reader`, `--test every_press` |
| Nothing is cut off at the largest text on the smallest phone | `--test large_letters` |
| A page painted again only where it changed is the page painted whole | `neue-pages --test partly` |
| All the work can be done by the keyboard and what is said | `--test by_keys` |
| With nobody there, the app draws nothing | `neue-host --test rest`; what may wake it: `neue-lanes --test rest_law` |

**People's own hands**

| Law | Test |
| --- | --- |
| Ai's `run_action` never does what is the person's alone (`DeskAction::person_only`) | `neue-core --test ai_tools`, `neue-pages --test tools_law` |
| Every tool offered is answered, and judged by every tier it needs | `neue-pages --test tools_law` |
| Only the person starts, keeps, undoes and answers for a crew or a schedule | `neue-ai --test person_law`, `neue-pages --test crews_law` |
| Only the person answers what Ai asks, and turns a rule made of its mistakes on or off | `neue-pages --test tray`, `--test lint` |
| Only the person's click puts a guide on their site, or takes it down | `neue-lanes --test site_law` |
| Only the person turns the operator on; it shares no tool with Ai | `neue-operator --test law` |
| Ai can neither start, read nor grade the lab's trials | `neue-pages --test lab_law` |
| What was set apart for an exam is never read by what is being examined | `neue-lanes --test insight_law` |
| A crew brought by sync is shown and never read by Ai | `neue-ai --test crew_history_law` |

**Secrets**

| Law | Test |
| --- | --- |
| A hidden card stays hidden: from the other player, from Ai, from the search, over the network, in a refusal's words | `neue-lanes --test hidden_law`, `--test hidden_net`; two Ais at one table: `neue-core --test ai_vs_ai` |
| A stored name goes into Ai's words on one line, so that none can speak as the app | `neue-lanes --test names_law` |
| The app calls nobody by a name they did not give | `neue-lanes --test owner_words` |
| No key, address or connection leaves this device by sync | `neue-core --test sync` |
| Only `neue-net` opens a connection, to a host on its list | `neue-net --test law`, `cargo xtask deps` |
| The data folder is reached through `DataRoot` and nothing else | `cargo test -p neue-profile --features testing` |
| A script of the World reaches nothing but its one door | `neue-script --test shut_in` |

**The code**

| Law | Where |
| --- | --- |
| No `unsafe`, no warnings, no `as` in `neue-core` | clippy |
| Every thread has a name and says how it ended: `neue_pages::work::Work`, never `thread::spawn` | `neue-kit --test law` |
| A deck's games are counted from the one ledger, never from Prep's document alone | `neue-lanes --test games_law` |
| Each reader of a journal is told of each kind of its entries | `neue-lanes --test journal_law` |
| A call to a model that was cut off is counted | `neue-ai --test traced_law` |
| Every dependency's licence is allowed, and the notices name it | `cargo xtask deps`, `cargo xtask notices --check` |
| Only the release and its trial build the app that opens real data | `cargo test -p xtask` |

## Rules no test holds

- **The person decides.** What changes a deck is offered and applied by their press. What Ai says of numbers comes from a tool that computed
  them.
- **A gesture ships with its row** in the tables of keys, mouse and touch (`neue-core/src/input/`), from which the help and the palette are
  drawn, and with a finger's own way to whatever a mouse does by hovering or by its right button.
- **One fact stands in one place.** Two lists of the same thing come apart: the second reads the first, or a test holds them together.
- **Faster means the same picture.** A change for speed is proved by the same pixels, and by a figure from before and after.
- **What needs setting up says so once**: a step in `neue-core/src/start/start_steps.rs`, with the release it came in, for people who update.
- **Say what happened.** Every failure a person can meet has words they can act on. Nothing fails silently.
- **Text from outside is data.** A web page, a course, another person's words: a tool wraps them in `neue_core::ai::web::untrusted::wrap`.
- **Android is not a small desk.** A finger has no hover and no right button; 360 dp is a real width; the app may end at any moment.
- **Text is counted as the stored files count it**, in UTF-16, through `neue_core::kotlin`. The name is history; the rule is not, since every
  guide's marks are kept by those counts.
- **Never sign up, pay, publish to a new place or delete a person's data** for kai.
- **Write down what could be better** in `docs/IMPROVEMENTS.md`, in the shape its head gives, and faults in `docs/rust/BUGS.md`, as you meet them. An entry you built moves to
  *Done*, at the end of the first, with the release that ships it. kai picks what is built.

## Where history is

`docs/HISTORY.md` and `docs/NEUE.md` tell how each feature came to be and what kai asked for: read the part on what you are changing.
`docs/rust/R0.md` to `R8.md` tell how the Rust app was made. `docs/phases/` holds the design of the larger parts. The Kotlin app is at the tag
of the last release before 2.0.0.
