# Neue on a slow computer

The Rust app runs on one core, two gigabytes and no graphics card. The builder scrolls at about 40 frames a second there, and
its memory never passed 250 MB. The Mapper is the one part that makes a person wait. No real old computer or phone has been
tried yet.

## What was measured

One core of a cloud server's processor, memory limited to 2 GB with a program past it ended, a window of 1920 by 1080 drawn on
the processor, 14,000 made-up cards, each picture a JPEG of the web's own size. The least of three runs, 24 December 2026, with
the foil on the cards. *Before* is the same machine on the same day, with each card already kept as it was drawn and the foil still run
by Skia (below).

| | Before | Measured | Budget |
| --- | --- | --- | --- |
| The app and its cards read | 98 ms | 94 ms | 400 |
| The first drawing | 119 ms | 112 ms | 500 |
| The first drawing with every picture | 396 ms | 273 ms | 800 |
| A turn of the wheel over the pool, new pictures opened | 33 ms | 26 ms | 70 |
| The same, 19 turns in 20 | 41 ms | 34 ms | 100 |
| A letter typed into the search | 81 ms | 54 ms | 150 |
| A change on the duel's table | 4 ms | 4 ms | 25 |
| The same, 19 in 20 | 7 ms | 7 ms | 40 |
| The builder on a phone's screen, first | 307 ms | 233 ms | 800 |
| The same laid out again | 2 ms | 2 ms | 8 |
| The same drawn again | 2 ms | 2 ms | 25 |
| The Mapper, a hand | 1.9 s | 1.7 s | 4.5 s |
| The most memory held | 192 MB | 201 MB | 300 MB |

**Compare by instructions, not by the clock**, when the question is whether a change made something slower: this machine's own
speed moves by half within two hours, and one unchanged program read 7.7 and then 11.5 ms for the duel's row. `valgrind
--tool=callgrind` counts the same each time (`--toggle-collect` for the part that is asked about; `neue-pages/tests/laid_once.rs`
says how for a page).

The real program, on the same one core with a virtual screen and the real list of 14,752 cards, had its window in 0.16
seconds (0.29 the first time) and held 90 MB. The most was 242 MB, once, while it read that list for the first time.

For comparison, the Kotlin app's builder takes 263 ms to draw once on CI's machine in software, with several cores
(`tools/budgets.json`).

## Large screens

The window is drawn on the processor on every desk, so a larger screen costs more. Four cores of the same machine, though one
does nearly all of the work; the middle frame, and the one that 19 in 20 are under, in milliseconds. The least of
three runs before and three after, taken in turn: the machine's own speed moves these by a third from one run to the next.

| | 2560 by 1440, before | after | 3840 by 2160 at 150 %, before | after |
| --- | --- | --- | --- | --- |
| The builder drawn again at rest | 6 / 7 | 5 / 7 | 15 / 18 | 11 / 13 |
| A turn of the wheel over the pool | 46 / 60 | 32 / 40 | 72 / 102 | 71 / 74 |
| The pointer moving over the deck | 69 / 84 | 35 / 53 | 129 / 197 | 67 / 89 |
| Deep zen, the whole deck afloat | 96 / 146 | 90 / 95 | 258 / 265 | 139 / 205 |

The builder at rest draws nothing at all: that row is what one frame costs when something asks for it. **Deep zen on a
3840 by 2160 screen is five to seven frames a second**, which is not smooth. Most of it is seventy pictures turned in
perspective and the shadows under them, and no longer the foil. The most memory held was 219 MB on the smaller screen and 324
on the larger, 7 and 21 more than before.

`cargo build --release --locked -p neue-host --example large`, then `target/release/examples/large`.

### What made it slow

Two things, both the foil's:

- **The cards kept were thrown away**, which cost the most and was mended first: a turn of the wheel took 176 ms on this
  machine. A card is kept as it was drawn while nothing on it moves, but was let go of when the page was laid out three times,
  painted or not, and one that an edge cuts, as the duel's hands are, was never kept. They go by paintings now, at most 64 MB
  of them and never one that is on the page, and one that is raised or turned is kept as well.
  `neue-pages/tests/foil.rs` holds it.
- **Skia interprets the shader on a processor**, about 400 nanoseconds a pixel, two or three milliseconds a card. `neue-foil`
  is the same arithmetic compiled, some ten times quicker. A graphics chip still runs the shader.

The picture is the same: no colour of the foil is more than 2 of 255 from the shader's, still, leaning or held, which
`foil.rs` in `neue-pages` holds, and the Kotlin app's own pictures are matched as closely as before.

## What is not measured

- **A real slow computer.** This core is a server's. A cheap laptop's from 2019 is perhaps three or four times slower: the
  wheel would then show 10 to 13 frames a second, which feels rough but works, and everything else but the Mapper stays
  under a quarter of a second. That is an estimate. The week's build on one old laptop would settle it.
- **A real old phone.** A phone draws with its graphics chip and lays out with its processor. The laying out is 2 ms here, so
  even ten times slower it leaves the drawing the most of the time. CI's emulator can be held to 2 GB and one core with
  `ram-size: 2048M` and `cores: 1` beside `profile` in `rust-android.yml`, which is the lead's file.
- Ai, sync, the pages not ported yet, and a slow disk.

## What is fair to ask

| | The least | Why |
| --- | --- | --- |
| Memory | 2 GB, 4 GB to be comfortable | The system itself needs most of 2 GB. Neue needs 300 MB |
| Processor | Any 64-bit one | |
| Graphics | None | The desk draws on the processor |
| Windows | 10, 64-bit | What Rust itself supports |
| Mac | macOS 11 | `Info.plist` |
| Linux | Ubuntu 22.04 or Debian 12, 64-bit | The C library the package is built on |
| Android | 8.0, 64-bit, 2 GB | `minSdk` 26. The Kotlin APK runs on 32-bit phones, and this one does not |

On one slow core the Mapper should say how long it will take before it begins: a hundred hands are more than two minutes here,
and several times that on an old laptop.

## The budget

`rust/budgets.json`, about three times what was measured, since CI's machines differ by nearly that. `tools/rewrite/slow.sh`
holds the app to it in under a minute, and the switch's trial runs it. It is worth a job of its own in `rust.yml` once the
lead agrees:

```
cd rust && cargo build --release --locked -p neue-host --example slow
tools/rewrite/slow.sh
```

`NEUE_SLOW_PICTURES=<folder>` keeps a picture of each page as it was measured.
