# Neue on a slow computer

The Rust app runs on one slow core, two gigabytes of memory and no graphics card. With a library as large as a year's use makes it, its window
is there in a second and no page takes half of one. The Kotlin app takes eight on the same machine. Its downloads are about 40 % of
Kotlin's on a desk. No real old computer or phone has been tried yet.

## The whole app, beside Kotlin's

24 December 2026, Rust at `a5fa1a057` built as the app itself, the starts, the pages and the pool again at `57e16dce7`, Kotlin's 1.3.5. One core of a cloud server, memory limited to 2 GB, a window
of 1920 by 1080 drawn on the processor, no network. The library is made up: 200 decks, 40 guides with books of 420 kB, 300 replays, 14,000 cards without
pictures, 500 conversations and a World. Seconds from the press until the screen had stopped changing, the least of three runs where it says so.

| | Rust | Kotlin |
| --- | --- | --- |
| The first start of the switched app, everything copied first \* | 1.0 | |
| An ordinary start | 0.3 | 8.0 \* |
| Decks, first opened \* | 0.20 | 0.83 |
| Siding, Format, Prep, Present, Duel, World, Shootout, Mapper, Settings \* | 0.05 to 0.07 | 0.35 to 0.64 |
| Back to the builder \* | 0.05 | 0.67 |
| The list of 300 replays: there, and filled \* | 0.08, 0.35 | 2.1 |
| A guide with a book, opened \* | 0.31 | 0.58 |
| A turn of the wheel over the pool \* | 0.11 | 0.32 |
| The first letter typed in the pool \* | 0.28 | 1.00 |
| Ai's panel \* | 0.09 | 0.34 |
| A message sent, its first words back \* | 0.11 | 0.36 |
| Another page while the answer streams \* | 0.13 | 0.40 |
| A duel dealt | 0.1 | 2.8 |
| A card drawn, moving included | 0.1 to 0.3 | 0.6 to 1.8 |
| The first sync's 1,390 files in a folder, after the start | 5 | 23 |
| A backup whole, after the start | 6 | 15 |
| Closing \* | 0.1 | 0.2 |
| The most memory, over all of it | 174 MB | 446 to 589 MB |
| The same during the first sync | 228 MB | 421 MB |

\* The least of three. The others are one or two runs. With 4 GB instead of 2 the numbers are the same: neither app comes near 2. The machine's own
speed moves a number by half from one run to the next, so small differences between two of them mean nothing.

Two pages were slow because they read a whole library on the window's own thread. Both read it away from the window now, and it stands meanwhile:

- **The list of replays** read all 300, 0.43 seconds in which nothing could be pressed, and it was the one place slower than Kotlin.
- **Decks** read every guide's book to say how many chapters it has: 17 MB, again after each deck saved. It counts a book once now, until
  its file changes. The reader of a deck with no guide did the same.

## A slow disk

The folder and the program both on a disk held to 80 reads and 80 writes a second, as an old laptop's drive, with nothing of either in memory. One core.

| | Rust | Kotlin |
| --- | --- | --- |
| The first start of the switched app, 988 files | 31, 18 before the disk was waited for | |
| The same with 5,988 files | 80 before the disk was waited for | |
| An ordinary start | 5 to 6 | 37 |
| Decks, first opened | 0.2 to 0.3 | 2.3 to 2.5 |

**The copy takes one read a file**, 12 or 13 seconds for every thousand, and as long again until the disk has it, which is waited for 45 seconds
at most. The operator's update waits 120 seconds for the new app, so on such a disk it is put back when the folder holds more than about 6,000
files (worked out, not run). Nothing is lost then: the copy is not whole, so it is thrown away, and the old app opens the data as it was. But
each such update would end the same way. On a fast disk 10,100 files take 2.7 seconds, and a solid state drive is far nearer to that.

**What a person sees meanwhile**: a window that says a copy of their data is being made and counts the files, once it has taken a second (two here,
the program itself loaded from that disk). Closed after 358 of 987 files, and again as the copy was being checked, it was gone at once, the program ended
within a third of a second, and every file of the folder was as it had been. The next start made the whole copy and opened. Between that window and the app's first picture lie three
seconds more here. The day the switch comes, the update is pressed by the person and not by the operator.

The limit holds back what the program reads and what it waits for as it writes, not what the system writes later by itself.

`tools/rewrite/year.py` makes the library and `tools/rewrite/hands.py` drives either app through its window.

## The downloads

Megabytes, from the switch's trial of 24 December (51663019711) and Kotlin's 1.3.5 and 1.5.11.

| | Rust | Kotlin |
| --- | --- | --- |
| Windows, `.msi` | 79 | 205 |
| Mac, Apple silicon | 73 | 211 |
| Mac, Intel | 82 | 203 |
| Linux, `.deb` | 61 | 196 |
| Android, `.apk` | 84 | 35 |

The APK carries its library twice, once for each kind of processor, and had neither packed: 173 MB. The one CI built at `bb350779e` with both
packed is 84,245,747 bytes. It is the preview's; the app's own is built the same way. Both stay in it, so what the emulator tries is what is published.
Whether a phone starts it as quickly has not been measured: Android unpacks the library as it installs, so it should.

## Each part by itself

What `slow.sh` measures and CI holds, without a window, earlier the same day.

### What was measured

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
| A finger drawing the phone's pool, a move, 19 in 20 ‡ | | 19 ms | 60 |
| A card opened large on the phone, its wait for a second tap left out ‡ | | 17 ms | 60 |
| The slowest of the phone's tabs ‡ | | 37 ms | 120 |
| A deck opened from Decks on the phone, 201 decks there ‡ | | 67 ms | 200 |
| A card carried over the deck, a move, 19 in 20 † | | 11 ms | 35 |
| A card carried over the duel's table, a move, 19 in 20 † | | 7 ms | 20 |
| The builder's window resized, a step, 19 in 20 † | | 60 ms | 180 |
| The duel's window resized, a step, 19 in 20 † | | 11 ms | 35 |
| A turn of the wheel over a script of 2,000 lines, three windows open in the World, 19 in 20 † | | 11 ms | 35 |
| The Mapper, a hand | 1.9 s | 1.7 s | 4.5 s |
| The most memory held (**255 MB on GitHub's Linux**, 25 December) | 192 MB | 201 MB | 300 MB |
| kai's window (2,560 by 1,380 at 1.25, the app at 1.25, Dark, Chessy docked), drawn whole † | | 23 ms | 75 |
| The same, 19 in 20 † | | 24 to 49 ms | 150 |
| The most memory held with that window, a program of its own † | | 179 MB | 250 MB |

† Measured on 25 December, painting included. The Kotlin app took 166 to 284 ms for kai's window on CI's machines, and was held to 570. The builder resized is the dear one, about 17 steps a second on one slow core: every
card has a new size, so each is drawn again. With the World's row the most memory held in the run is 258 MB, from 221 that day:
the words set lately are kept, up to a number, and 2,400 more turns of the wheel took no more.

‡ Measured on 26 December, with 14,000 cards and every picture opened. Kotlin's, with none opened, took 40, 36, 43 and 66 ms once
warm and 43, 84, 114 and 92 the first time (`--perf=thumb`, the studio). Drawn on the processor: a phone's graphics chip draws
faster, and what a real one takes has not been measured.

**Compare by instructions, not by the clock**, when the question is whether a change made something slower: this machine's own
speed moves by half within two hours, and one unchanged program read 7.7 and then 11.5 ms for the duel's row. `valgrind
--tool=callgrind` counts the same each time (`--toggle-collect` for the part that is asked about; `neue-pages/tests/laid_once.rs`
says how for a page).

The real program, on the same one core with a virtual screen and the real list of 14,752 cards, had its window in 0.16
seconds (0.29 the first time) and held 90 MB. The most was 242 MB, once, while it read that list for the first time.

For comparison, the Kotlin app's builder takes 263 ms to draw once on CI's machine in software, with several cores
(`tools/budgets.json`).

### Large screens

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
- A model running on the same slow computer: the one here only sent made-up words, from another core.

## What is fair to ask

| | The least | Why |
| --- | --- | --- |
| Memory | 2 GB, 4 GB to be comfortable | The system itself needs most of 2 GB. Neue needs 300 MB |
| Disk | 500 MB, and twice your data for the first start over the Kotlin app | The program, and the copy that is kept. Card pictures in full are 2 GB more, if they are wanted |
| Processor | Any 64-bit one | |
| Graphics | None | The desk draws on the processor |
| Windows | 10, 64-bit | What Rust itself supports |
| Mac | macOS 11 | `Info.plist` |
| Linux | Ubuntu 22.04 or Debian 12, 64-bit | The C library the package is built on |
| Android | 8.0, 64-bit, 2 GB | `minSdk` 26. The Kotlin APK runs on 32-bit phones, and this one does not |

On one slow core the Mapper should say how long it will take before it begins: a hundred hands are more than two minutes here,
and several times that on an old laptop.

## The budget

`rust/budgets.json`, about three times what was measured, since CI's machines differ by nearly that. **A bound is only ever made tighter.** The three
of kai's window (`kaisMs`, `kaisP95Ms`, `kaisPeakMb`) come from this machine alone and are not proved yet: the first run of `rust.yml` on
GitHub's Linux says its numbers in the step *On a slow computer*. Write them here, and bring the bounds down to three times those where
that is less. The three of a year's library (`year…`: two hundred decks opened for the first time, and the pool's wheel turned while
each is given its first version, B1225) stood at 94 ms, 19 ms and 161 MB on this machine, and are three times that, the memory apart.
`tools/rewrite/slow.sh`
holds the app to it in under two minutes, and `rust.yml` runs it at every push, on Linux:

```
cd rust && cargo build --release --locked -p neue-host --example slow
tools/rewrite/slow.sh
```

`NEUE_SLOW_PICTURES=<folder>` keeps a picture of each page as it was measured.

## The Lounge, full, for an evening

1 January 2027, Rust at 8a6c809e28 with this branch's commits on it, built for release, on four cores of a cloud server. Eight rooms and fifteen friends, as many as it takes, speaking the page's own wire, for four hours hurried into twelve minutes, twice. Six duels at a time, whoever does not play goes from room to room and watches. Each friend's line is good for some minutes, then slow, dead without a word, cut, held by a phone that sleeps, or gone for a quarter of an hour.

| | The first evening | The second |
| --- | --- | --- |
| Duels ended, and written down | 151, 151 | 156, 156 |
| Lines opened | 748 | 641 |
| Memory before anybody came | 21.2 MB | 21.2 MB |
| After one, two, three and four hours | 27.0, 32.0, 32.1, 32.1 MB | 27.4, 32.6, 32.6, 32.6 MB |
| Once everybody had gone: memory, threads, files | 31.8 MB, 24, 17 | 32.3 MB, 24, 17 |
| Threads and files before anybody came | 24, 17 | 24, 17 |

Nobody was sent a card, a hand or a word that is not theirs, and after each duel everybody in the room had the same table. Ten mistakes planted in the host are each noticed. The friends are no browsers; those play the evening of `tools/lounge/evening.py`, an hour of which went well again at the same time. Pages of 1.3.9 and of the week's own commit play at the new door, lose the line and come back.
