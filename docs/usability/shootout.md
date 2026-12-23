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
