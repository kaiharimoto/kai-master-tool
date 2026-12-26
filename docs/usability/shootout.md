# Shootout: which cards open well

**The goal in a player's words:** "Which of my cards are good to open, and which are bad?"

Walked in Neue 1.3.0 for Linux by me and by one stranger, and seen on the phone preview. The stranger got through in sixteen
actions (nine at the shortest) and called it the best thing in the program, once found.

| | What happens | How bad |
| --- | --- | --- |
| A | **The name says nothing.** The stranger searched "learn" and "hands", went to Mapper and then its Training, and opened Shootout because little else was left | Many would stop before it |
| B | **On a phone two of the five answers read the same**: "Plays t…", "Likely …", "Coin flip", "Likely …", "Bricks". "Likely does" and "Likely not" are opposites | A wrong answer, quietly |
| C | "Cards known within ±5 points" went 0, 0, 8, 10 and back to 0 of 16 after the fourth answer | Costs its trust |
| D | The question changes from "rate this hand" to "which of these two" with no word said | Small |
| E | Every card has the word "Cards" under it when the deck has no groups | Small |
| F | Results speak of "points of win chance", though the question was how often a hand does what the deck wants | Small |

## The least change

- **A**: a few quiet words after each page's name in the list of pages: "Shootout · which hands are good", "Mapper · the boards
  your deck can reach". The search answers to "opening hand", "bricks" and "good hands". The name can stay.
- **B**: the answers' row on a phone was a few dp too short for its second line. **Built**: every answer is said whole.
- **C**: before twenty hands, say how many are left ("About 15 more hands before it can tell") in place of the count.
- **D**: "This time, two hands: which would you keep?" above the first pair.
- **E**: nothing under the cards of a deck with no groups. **Built.**

B and E are in Rust on this branch, B with a test that Kotlin's row fails. A, C and D are not built.

## Upright on a phone, on the base bc39cd54b

26 December: one stranger, 360 by 800, with no page about Shootout, only a friend's sentence. The first hand after 2 taps and a scroll, the tenth answered after 18 touches, about a
second a hand. They found the best card and could say that it was too early to be sure. "Again tomorrow: yes."

| | How bad |
| --- | --- |
| **Longest halt:** the results. Ten grey lines explain 80%, 95%, an axis and a hollow square, and none says "Lantern looks best so far, but that is a guess after 10 hands" | Slowed them |
| A swipe to the left "for a loss" that was a long one counted as *Bricks*, the worst answer, where they meant *Likely not*. The hint does not say that a long swipe is the clear answer, and the answer can only be changed in the results | A wrong answer, kept |
| *Begin a session* is below the edge of the first screen, and the answers of the example look as if they could be pressed | Slowed them |
| Two hands stand one above the other, and the buttons say "← This one" and "This one →" | Doubt |
| "Cards" under every card, its lower row cut in half | B1151 |
| Not understood: "known within ±5 points", "1 more", "answers in line with the model", "No pair yet whose 95% range excludes zero", "rubric", "shuffled", "Drawn · not rated" | Small |

**Went well:** a press on a number shows the hands behind it, with *Change answer* and *Erase*.
