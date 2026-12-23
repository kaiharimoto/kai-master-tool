# Handoff: `rust-work/r76b`

Slice R7.6b, the World's scripts, desktop and programs ([the brief](../../harness/briefs/r76b.md)).

- **Done**: all six pieces. `neue-script` runs JavaScript (QuickJS) and the desk's Python. `neue-pages/src/world` is the holder:
  files, runs, Ai's arrivals and its avatar's loop. `neue-pages/src/pages/world` is what is drawn: the desktop, its windows, the
  launcher, the taskbar, the phone, Files, the Editor, the Terminal and the boards.
- **Not here, and said so in its window** (R7.6c): the Browser, the Library, Thoughts, Instruments, the Effects app and the apps
  Ai makes. They come in at one place, `pages/world/apps.rs`. The boards of words, cards, a field and a line are the chat's
  blocks and Ai's face is Ai's (R7.8). The place for the face is kept.
- **Python stays off**: its switch is a row of Settings › Agents, which is R7.8's. A World's Python says so.

## Decided

- A script's thread builds its own `WorldApi`, so the app is handed over as an `Arc` of plain values. `self_cell` holds the two
  together without `unsafe` of ours.
- Steps are counted by the engine's own look (every 10,000 turns of a loop or calls). Rhino counted instructions, so a script
  gets further here for the same number.
- Each call of an app has an engine of its own. Kotlin seals one scope. What an app changes is gone either way.
- Python lives in `neue-script` and not in a page: it is a process, and nothing in it draws.
- A window appearing and one fading back are not faded here, as no page of the rewrite fades yet.
- Asking Ai from the desktop says that Ai is not here yet and leaves the words in the box.
- A board that is no JSON says so in words. Kotlin shows its reader's exception.
- Closing the app writes the editor's text (`Host::closing`), as leaving the editor does. A setting changed does not.

## What JavaScript reads otherwise

Rhino's own forms that this engine refuses, each said with what to write instead (`old.rs`): `for each (var x in list)`, and
the others listed there. Every answer that differs is in `neue-script/tests/scripts.rs` (`DIFFERENT`), with why. The ones a
person could meet: `sort` keeps equal ones in order, each turn of a loop has its own `let`, a `const` given another value is an
error, and look-behind and named groups are read.

## Held

- `neue-lanes/tests/world_pins.rs` pins the lines of the Kotlin files this follows, which have no lane. CI must watch them:
  `app/neue/src/*/kotlin/com/kaiharimoto/neue/world/**`.
- `fixtures/ui/world` is the studio's, drawn with `tools/rust/page_shots.py world`. Set aside, with why in
  `tests/common/decks.rs`: the clock, Ai's face, and the inside of Thoughts and the Library.
- `WorldScriptsFixtureTest` writes `fixtures/world/scripts.json` with `NEUE_PARITY_WRITE=1`.

## For the lead

- **CI must learn `LIBCLANG_PATH`** in `.github/workflows/rust-android.yml`, the step "Lint the Android code as Android builds
  it": `export LIBCLANG_PATH="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/musl/lib"`. The APK's own build sets it
  itself (`apk/build.gradle.kts`).

## Kotlin's faults found, kept as they are

- New file and Rename with a path a world refuses do nothing and say nothing (`desk/Launcher.kt`, `DeskDialogs`).
- The Terminal opened on more lines than fit shows its top, and follows nothing until it is scrolled to its end
  (`system/Opening.kt`, `FollowEnd`).
- An app's state written after the app is deleted makes its folder again, and a new app of that name begins with it
  (`AppStore.writeState`).
