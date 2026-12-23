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
- Renaming the file in the editor keeps what is typed in it. Kotlin reads it again from the disk and loses that.
- A save that fails stops the run after it and says so. Kotlin runs what was on the disk.
- Closing the app writes the editor's text (`Host::closing`), as leaving the editor does. A setting changed does not.

## What JavaScript reads otherwise

Rhino's own forms that this engine refuses, each said with what to write instead (`old.rs`): `for each (var x in list)`, and
the others listed there. Every answer that differs is in `neue-script/tests/scripts.rs` (`DIFFERENT`), with why. The ones a
person could meet: `sort` keeps equal ones in order, each turn of a loop has its own `let`, a `const` given another value is an
error, and look-behind and named groups are read.

## Held

- `neue-lanes/tests/world_pins.rs` pins the lines of the Kotlin files this follows, which have no lane. CI watches them
  (`rust.yml`, `app/**`).
- `fixtures/ui/world` is the studio's, drawn with `tools/rust/page_shots.py world`. Set aside, with why in
  `tests/common/decks.rs`: the clock, Ai's face, and the inside of Thoughts and the Library.
- The studio draws scenes made for this: `--world-boards=<file>` (22 more boards, odd ones), `--world-desk=apps|large|bare` and
  `--world-over=launcher|tray|new|rename|delete|switcher`. A dialog with a field has no phone picture, because the rewrite puts
  a phone's tabs away with the keys and the studio has no keyboard.
- `fixtures/world/desk.json` holds the desktop's own behaviour: `WorldDeskFixtureTest` answers lists of steps in Kotlin, and
  `tests/world_desk.rs` takes the same steps and says the same lines. It is written with `NEUE_PARITY_WRITE=1`.
- The caret after the last letter of a one-line field was moved a pixel in `neue-kit`, for every page, to where Compose has it.
- `WorldScriptsFixtureTest` writes `fixtures/world/scripts.json` with `NEUE_PARITY_WRITE=1`.

- Small mistakes were planted over every file of the slice (`tools/mistakes`' instrumenter, over `neue-pages/src/world`,
  `neue-pages/src/pages/world` and `neue-script/src`), then counted twice. The second count caught 4,169 of 5,484 in the pages
  and 554 of 762 in the scripts. The tests written after it are not in the pages' number. What is left is mostly a default that is
  written over at once, a pixel of padding, a word of a tip, a frame more or fewer, or a line only Windows runs.

- The scripts were counted a third time after `neue-script/tests/shut_in.rs`: 616 of 762. No mistake left there loosens what
  shuts a script in here, but for the four on `taskkill`, which only Windows runs (`tests/python.rs` holds them there). The
  other 142 are words of a message, a thread's name, a limit one off its edge, a random seed's arithmetic, a value written over
  at once, a line only Windows runs, or a check with a second one behind it (a slug that leads out of its folder is refused by
  the data folder too; the clock ends what a dropped flag would have).

## For the lead

- `LIBCLANG_PATH` is in `rust-android.yml` already. CI needs nothing more: `rust.yml` watches `app/**`.
- `world-layout`, an older lane, differs at "a web 4" under `tools/rewrite/ulp.sh`. It is mended on `review/b`.

## Kotlin's faults found, kept as they are but where it says so

- New file and Rename with a path a world refuses do nothing and say nothing (`desk/Launcher.kt`, `DeskDialogs`).
- The Terminal opened on more lines than fit shows its top, and follows nothing until it is scrolled to its end
  (`system/Opening.kt`, `FollowEnd`).
- An app's state written after the app is deleted makes its folder again, and a new app of that name begins with it
  (`AppStore.writeState`). Here it is refused.
- Rename loses what was typed and not saved (`Worlds.kt`, `rename`). Here it is kept.
- "Needs Python allowed" beside Ai goes as soon as Ai arrives where the refused run was (`AvatarStatus.resolve`).
- The Terminal stops following its end once it holds its most lines, since its size stops changing (`FollowEnd`).
- A heat map with a gap in it says its scale runs from NaN to NaN, and all its squares are one colour (`WorldPaint.kt`).

## Rows for BUGS.md

| No. | What happens | Where | Fixed? |
| --- | --- | --- | --- |
| | In a World, renaming the file open in the Editor loses what was typed and not yet saved: the new file is written from the disk and the Editor then reads that. Read from the code. | `neue/world/Worlds.kt:425`, `:433` | Open in Kotlin. Rust keeps what was typed |
| | An app's state written after the app was deleted makes its folder again, with the state alone in it. The next app made under that name begins with the old one's state. It needs a write that is late: one already under way as the app is deleted, or its window closed after a sync took the app away. Read from the code. | `app/core/src/jvmMain/.../core/world/apps/AppStore.kt:99-102`; called at `neue/world/apps/WorldApps.kt:369`, `:377` | Open in Kotlin. Rust refuses the write |
