# What a frame of the two glides costs

By r76b, 31 December 2026, for `rust-work/r72a-decks` (`7d64fd8bf6`, `08591ba1b4`) laid together with `rust-work/r76b`. A made-up deck of 60 in three groups with 15 and 15
beside it, `neue-host`'s `glides` example as it ships: each thing done ten times, each frame what the window does for one (the clock's step, the page laid out, what changed painted),
but for handing it to the system. Milliseconds: the middle frame, and the worst.

| | 1920 by 1080, 1x | The same, one core and 2 GB | 2560 by 1380, 1.25x | The same, one core and 2 GB |
|---|---|---|---|---|
| As is: the wheel, groups in | 27, 37 | 28, 46 | 33, 41 | 37, 60 |
| As is: the wheel, groups out | 27, 35 | 26, 46 | 31, 43 | 35, 55 |
| **As is: the gaps gliding** | 17, 27 | 18, 28 | 23, 34 | 25, 39 |
| Fitted: the wheel, groups in | 27, 41 | 29, 46 | 34, 43 | 37, 61 |
| Fitted: the wheel, groups out | 30, 39 | 32, 59 | 40, 59 | 40, 59 |
| **Fitted: the gaps gliding** | 19, 41 | 17, 40 | 28, 43 | 27, 45 |
| Separate: the wheel, groups in | 26, 36 | 29, 48 | 36, 44 | 38, 58 |
| Separate: the wheel, groups out | 24, 42 | 23, 37 | 26, 38 | 27, 44 |
| **Separate: the gaps gliding** | 17, 27 | 17, 27 | 22, 34 | 20, 34 |
| **A card selected**, in any of them | 11 to 14, 18 to 23 | 12 to 15, 20 to 26 | 12 to 16, 20 to 28 | 13 to 18, 23 to 33 |

No frame costs over a tenth more than the wheel's: the nearest is Fitted's worst, 40.8 for 39.3. Once at rest, and past the one whole frame that follows frames painted in part, nothing was
asked for in three seconds, every time. The wheel's pointer stands over the deck, whose cards lean and catch the light under it, and the gaps' is on their button: that is some of the difference,
and it is how each is done by hand. The gaps' middle counts the button's own few frames too. Neither glide holds sixty frames a second on this server's processor, and nor does the wheel.
