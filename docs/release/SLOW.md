# Neue on a slow computer

The Rust app runs on one core, two gigabytes and no graphics card. The builder scrolls at about 40 frames a second there, and
its memory never passed 250 MB. The Mapper is the one part that makes a person wait. No real old computer or phone has been
tried yet.

## What was measured

One core of a cloud server's processor, memory limited to 2 GB with a program past it ended, a window of 1920 by 1080 drawn on
the processor, 14,000 made-up cards, each picture a JPEG of the web's own size. The least of three runs, 24 December 2026, with
the foil on the cards. *Before* is the same machine on the same day, with the foil drawn as it first was (below).

| | Before | Measured | Budget |
| --- | --- | --- | --- |
| The app and its cards read | 88 ms | 95 ms | 400 |
| The first drawing | 104 ms | 113 ms | 500 |
| The first drawing with every picture | 350 ms | 259 ms | 800 |
| A turn of the wheel over the pool, new pictures opened | 176 ms | 24 ms | 70 |
| The same, 19 turns in 20 | 186 ms | 28 ms | 100 |
| A letter typed into the search | 197 ms | 57 ms | 150 |
| A change on the duel's table | 22 ms | 6 ms | 25 |
| The same, 19 in 20 | 24 ms | 6 ms | 40 |
| The builder on a phone's screen, first | 285 ms | 226 ms | 800 |
| The same laid out again | 2 ms | 2 ms | 8 |
| The same drawn again | 14 ms | 2 ms | 25 |
| The Mapper, a hand | 1.6 s | 1.7 s | 4.5 s |
| The most memory held | 196 MB | 212 MB | 300 MB |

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
| The builder drawn again at rest | 9 / 12 | 5 / 9 | 18 / 22 | 12 / 14 |
| A turn of the wheel over the pool | 328 / 442 | 30 / 44 | 553 / 807 | 58 / 77 |
| The pointer moving over the deck | 81 / 109 | 33 / 41 | 145 / 211 | 69 / 86 |
| Deep zen, the whole deck afloat | 99 / 122 | 70 / 104 | 215 / 273 | 156 / 199 |

The builder at rest draws nothing at all: that row is what one frame costs when something asks for it. **Deep zen on a
3840 by 2160 screen is five or six frames a second**, which is not smooth. Most of it is seventy pictures turned in
perspective and the shadows under them, and no longer the foil. The most memory held was 238 MB on the smaller screen and 343
on the larger, 22 and 33 more than before.

`cargo build --release --locked -p neue-host --example large`, then `target/release/examples/large`.

### What made it slow

Two things, both the foil's:

- **The cards kept were thrown away.** A card whose light stands still is kept as it came out and put down again. They were
  let go of by how often the page had been laid out, and a turn of the wheel lays it out several times between two drawings:
  the whole deck was shaded again at each. They go by drawings now, at most 64 MB of them. A card on the page is never let go,
  and one that is cut off or turned is kept as well.
- **Skia interprets the shader on a processor**, about 400 nanoseconds a pixel, two or three milliseconds a card. `neue-foil`
  is the same arithmetic compiled, some ten times quicker. A graphics chip still runs the shader.

The picture is the same: no colour of the foil is more than 2 of 255 from the shader's, still, leaning or held, which
`foil.rs` in `neue-pages` holds, and the Kotlin app's own pictures are matched as closely as before. A card cut off by the
edge of a list can differ by a little more in its artwork: Skia rounds a scaled picture by where on the page it stands, and
did so between one card and the next already.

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
