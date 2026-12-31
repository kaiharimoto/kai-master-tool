# Is the joined tree slower or heavier than the week's?

By r76b, 31 December 2026. The week's is `fc173d07f9`, the joined tree `3903b9609f` with the mend below. Both as they ship, on one computer (two cores of a 2.1 GHz
server for the app, no graphics card), 1920 by 1080, a made-up library of 14,000 cards with their pictures: `tools/perf/two_builds.py`, five rounds in turn, the same
hand for each. Milliseconds the window's thread ran, by the system's own count; the middle of the rounds. **Apart** is where the most of one is under the least of the other.

| | The week's | The joined tree | |
|---|---|---|---|
| A start: a window (by the clock) | 192 | 197 | the same |
| A start: all of it, after 8 s | 273 | 294 | the same: 253 to 346 and 268 to 360 |
| A search: seven letters | 164 | 121 | a quarter less, apart |
| The wheel over the pool, 30 notches | 572 | 475 | a sixth less, apart |
| The pointer over the deck, 120 moves | 1,875 | 1,851 | the same |
| The wheel over the deck, 30 notches | 3,832 | 3,854 | the same |
| Turned to Prep, Present, Duel, Format | 4.7 to 6.8 | 3.4 to 3.9 | a third less |
| Turned to Decks, Siding, Builder | 7.1, 5.5, 10.4 | 7.5, 5.1, 11.8 | the same |
| **Turned to World, Shootout, the Mapper** | 6.3, 5.8, 5.8 | 7.5, 7.6, 7.1 | **1 to 2 ms more** |
| 30 s at rest | 0 | 0 | |
| Memory once opened, MB | 91 | 82 | |
| Memory after use, at rest | 119 | 112 | |

**What had been lost, and is given back: memory.** Before the mend the joined tree held 20 MB more once opened and 29 more after use. It was the sheet that a part of a
frame is painted on: as large as the window, let go of and made again as a hand comes and rests, which taught Linux's allocator to keep blocks of that size. With the
allocator's threshold held still both builds weighed the same, to 1.5 MB. The sheet is the system's own memory now (`shown.rs`). Whether Windows or a Mac kept it too was not looked at.

Two things the tool had wrong at first, so that nobody trusts a first run of it: the pointer stood over the deck for the first app alone, whose cards leaned (it said
490 ms for 12); and it counted the program's own file, which is in memory as the system pleases.
