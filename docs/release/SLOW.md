# Neue on a slow computer

The Rust app runs on one core, two gigabytes and no graphics card. The builder scrolls at about 27 frames a second there, with every card in foil, and
its memory never passed 250 MB. The Mapper is the one part that makes a person wait. No real old computer or phone has been
tried yet.

## What was measured

One core of a cloud server's processor, memory limited to 2 GB with a program past it ended, a window of 1920 by 1080 drawn on
the processor, 14,000 made-up cards, each picture a JPEG of the web's own size. The least of three runs, 23 December 2026.

| | Measured | Budget |
| --- | --- | --- |
| The app and its cards read | 81 ms | 400 |
| The first drawing | 95 ms | 500 |
| The first drawing with every picture | 190 ms | 800 |
| A turn of the wheel over the pool, new pictures opened | 26 ms | 70 |
| The same, 19 turns in 20 | 28 ms | 100 |
| A letter typed into the search | 51 ms | 150 |
| A change on the duel's table | 4 ms | 25 |
| The same, 19 in 20 | 6 ms | 40 |
| The builder on a phone's screen, first | 171 ms | 800 |
| The same laid out again | 2 ms | 8 |
| The same drawn again | 6 ms | 25 |
| The Mapper, a hand | 1.4 s | 4.5 s |
| The most memory held | 181 MB | 300 MB |

**With the foil, 24 December.** The cards shine and have their names stamped now, which the table above was measured without. A turn of the wheel
is 37 ms (61 for 19 in 20), a letter in the search 87, a change on the duel's table 6, the builder on a phone's screen 273 at first and 4 to draw
again, the first drawing with every picture 335. All are within the budget. The switch's trial caught it before that: every card on the page was
shaded again at each turn of the wheel, and a frame took 240 ms. A card is kept as it was drawn while nothing on it moves, but was let go of when
the page was laid out three times, painted or not; and one that an edge cuts, as the duel's hands are, was never kept. `neue-pages/tests/foil.rs`
holds both. **The first drawing of each card is still the dear part**: about 2 to 4 ms here.

The real program, on the same one core with a virtual screen and the real list of 14,752 cards, had its window in 0.16
seconds (0.29 the first time) and held 90 MB. The most was 242 MB, once, while it read that list for the first time.

For comparison, the Kotlin app's builder takes 263 ms to draw once on CI's machine in software, with several cores
(`tools/budgets.json`).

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
