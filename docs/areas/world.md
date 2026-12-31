# Ai World

Paths are under `rust/crates/`. The design: `docs/world/DESKTOP.md`.

**What it does.** Ai's own computer, watched: a desktop with files, an editor and a terminal, where it runs JavaScript over the app's cards and
decks, pins charts, and makes small apps. On a desk the person may allow Python too.

## The files that matter

| File | What |
| --- | --- |
| `neue-core/src/world/world.rs`, `world_codec.rs`, `world_show.rs` | A world, its file, its boards |
| `neue-core/src/world/world_api.rs` | **The one door**: what a script may ask, a name and a JSON object in, JSON out. It only reads |
| `neue-core/src/world/prelude/` | What a script finds ready: `ygo.*` |
| `neue-core/src/world/instruments.rs`, and `hand_instruments.rs`, `deck_instruments.rs` beside it | Studies built once, tested, run in one step |
| `neue-core/src/world/desk/` | The desktop: one reducer moves every window |
| `neue-script/` | The engine that runs the scripts, shut in |
| `neue-pages/src/world/`, `neue-pages/src/pages/world/` | The worlds held; the desktop drawn |

## Add an instrument

When Ai keeps writing the same script, or gets it wrong, it should be an instrument.

1. A function in the file of its subject that takes a JSON object and gives lines, boards and an answer; its row in `instruments.rs` with its
   name, one line of what it is for, and its input. The World's window and Ai's `world_tool` and `run_instrument` offer it from there.
2. **A refusal teaches**: it says what to ask instead.
3. Tests against numbers worked out another way (by hand, or counted whole). A chance that was sampled is given with its range.
4. Its numbers count as proof in a guide, so a wrong one is worse here than anywhere.

## Add to what a script may ask

A name in `world_api.rs`, its binding in `prelude/world.js` and `prelude/world.py`, its line in `prelude/guide.md`. It may read cards, decks
and results. It may never write, reach a file or a network, or say what is hidden at a table.

## What breaks when done wrong

- **A second door.** A script has `ygo.*` and `print`. `neue-script --test shut_in` tries the ways out.
- **A script on the window's thread**, or one that cannot be stopped.
- **A script written where an instrument answers.** Ai is told to look for one first; a number only a script printed is said to be a script's, and
  is no proof.
- **The worlds read on the window's thread.** Each is a file, and a slow disk holds the page: they are read in `neue-pages/src/world/reading.rs`, and the
  page says so meanwhile.
- **A window moved past the reducer**: the desk's file and the screen part.
- **Python switched on by anything but the person.** It has the whole disk.

Its tests: `neue-script/tests/`, `neue-pages/tests/world*`, `neue-core/tests/world_*`, the lanes that start `world-`.
