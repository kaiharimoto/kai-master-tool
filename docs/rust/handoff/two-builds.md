# Is the second tree slower or heavier than 1.90.3?

By r76b, 1 January 2027, as [below](#is-the-joined-tree-slower-or-heavier-than-the-weeks): 1.90.3 is `b670a5dabc`, the second tree `8f8cc70668` with the mend `c0003f6b8a`. Before the mend it was measured at `732f1b1b2f`, in
rounds of its own. Milliseconds of the window's thread, the middle of five rounds, Ai off.

| | 1.90.3 | The second tree | |
|---|---|---|---|
| A start: all of it, after 8 s | 238 | 249 | the same |
| **A search: seven letters** | 148 | 162 | the same; 175 and **238** before the mend |
| **The worst letter of them** | 28 | 66 | more, apart: the first card found stands up, 180 ms |
| The wheel over the pool, over the deck | 509, 3,839 | 476, 3,826 | the same |
| The pointer over the deck | 1,810 | 1,820 | the same |
| The ten pages turned to again, together | 61.8 | 57.1 | 8 % less. Decks and the Builder take 1.2 and 1.7 ms more, not apart |
| 30 s at rest | 0 | 0 | |
| Memory opened, and after use, MB | 84, 112 | 95, 123 | not apart (78 to 114, and 85 to 99) |
| Memory opened, the allocator's spare given back | 73 to 74 | 74 to 76 | the same |

**The search (B1699).** It was not the search. A card that is chosen stands up with a glide now, as kai asked, and the first card found is chosen. A glide asks for its next frame at once, and nothing held the desk back: it drew as
often as the processor could. It takes a step now for each frame the screen shows, sixty a second where the system does not say. What is left of it is some eleven frames over 180 ms.

**Held from here on** by `rust/budgets.json`: `letterMs` (51 measured on one slow core, three times that allowed) and `letterFrames`, the most frames drawn for one letter: 14, and 18 allowed. The
second is the one that would have noticed this, as it is nearly the same on any machine. Before the mend it was as many as the processor could draw.

**What 1.90.3 does** (the same code, unpaced): a glide is short, and nothing at rest. But **deep zen** floats its cards for as long as somebody was there in the last ten minutes: 94 % of a core in both builds here,
since a frame of it takes longer than a sixtieth of a second on this processor. On a faster one 1.90.3 still takes the whole core and draws frames nobody sees; the second tree takes what sixty of them cost. A mouse moving over the
deck took half a core in both, over *Decks* 7 to 8 %.

# Is the joined tree slower or heavier than the week's?

By r76b, 31 December 2026. The week's is `fc173d07f9`, the joined tree `3903b9609f` with the two mends below. Both as they ship, on one computer (two cores of a
2.1 GHz server for the app, no graphics card), 1920 by 1080, a made-up library of 14,000 cards with their pictures: `tools/perf/two_builds.py`, five rounds in turn, the
same hand for each, Ai off. Milliseconds the window's thread ran, by the system's own count; the middle of the rounds. "Apart" is where the most of one is under the
least of the other: chance alone hardly does that.

| | The week's | The joined tree | |
|---|---|---|---|
| A start: a window, by the clock | 192 | 192 | the same |
| A start: all of it, after 8 s | 272 | 280 | the same: 261 to 299 and 269 to 298 |
| A search: seven letters | 174 | 116 | a third less, apart |
| The wheel over the pool, 30 notches | 557 | 474 | 15 % less, and the rounds touch |
| The pointer over the deck, 120 moves | 1,895 | 1,872 | the same |
| The wheel over the deck, 30 notches | 3,830 | 3,851 | the same |
| The ten pages turned to again, together | 63.5 | 57.0 | a tenth less |
| of them Siding, Format, Prep, Present, Duel | 5.0 to 7.0 | 3.1 to 4.6 | a sixth to nearly a half less, apart |
| of them Decks, the Mapper, the Builder | 7.2, 6.4, 9.7 | 7.6, 7.0, 10.1 | 4 to 10 % more, not apart |
| **of them World, Shootout** | 6.0, 5.8 | 7.0, 6.6 | **1.0 and 0.8 ms more**; Shootout's is apart |
| 30 s at rest | 0 | 0 | |
| Memory once opened, MB | 87 | 89 | the same: a round is 79 to 97 |
| Memory after use, at rest, MB | 115 | 116 | the same: a round is 110 to 125 |

**Lost, and given back:**

- **Memory**: 20 MB more once opened and 29 after use, by the sheet that a part of a frame is painted on. As large as the window, let go of and made again as a hand comes
  and rests, it taught Linux's allocator to keep blocks of that size. It is the system's own memory now (`6fab101763`). Whether Windows or a Mac kept it too was not looked at.
- **Laying a page out**: a tenth to a sixth. Every box of a page held a place in memory for how far its words reach, and most have no words. The builder is laid out in
  1.55 ms where it took 1.78, and the week's takes 1.49 (`tests/page_turned.rs`, not as it ships).

**Not given back**: that millisecond of World's and Shootout's, and in turning to a page for the first time up to 2 ms (World 9.0 and 10.7, the Builder 9.4 and 11.4, neither
apart). I think it is the asking what of the window is another, which pays where little is and is lost where all of it is; that was not measured by itself. A frame has 16.7.

**Half an hour's night of each**, Ai on (before the second mend): both passed, no frame drawn at rest, and neither climbed with nobody there. The joined tree ended at 184 MB
and the week's at 169, 9 % more, and was 12 MB more from the second minute on. Opened, used for a minute and left with Ai on, they held 99 and 98; with what the allocator
keeps spare given back, 86 and 83. So it is not a leak; what the rest of the 12 is was not found.

Two things the tool had wrong at first, so that nobody trusts a first run of it: the pointer stood over the deck for the first app alone, whose cards leaned (it said
490 ms for 12); and it counted the program's own file, which is in memory as the system pleases.
