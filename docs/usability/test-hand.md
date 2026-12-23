# A test hand, and another, and another

**The goal in a player's words:** "Show me how this deck opens. Again. Again."

Walked in Neue 1.3.0 for Linux at 1600 by 1000 and on the phone preview, by me and by one stranger: an agent that saw only the
window and knew the game, not the app. It was told nothing of these pages, but the text its session starts with had named the
app and its assistant.

## The steps today

| | Shortest known | The stranger |
| --- | --- | --- |
| The first hand, from the Builder | 3 | 6, with one wrong page and one empty search |
| Each hand after it | 3 (`Ctrl K`, "test hand", Enter) | 3, after four ways that failed |
| Four hands | 12 | **25** |
| The first hand on a phone | 3, Duel being the tenth row of More… | Not tried |
| Each hand after it on a phone | 4 (New…, the deck across, No one, Shuffle and draw) | Not tried |

I cannot say honestly what other deck builders take: I have not counted them here. A shuffle and a new hand is one press in
every one I know of.

## Where someone gets stuck

| | What happens | How bad |
| --- | --- | --- |
| A | **Nothing on the table deals another hand.** The stranger tried New duel…, Table…, "hand" and "new hand" in the command line. The last answered with a card's name | Stops many |
| B | New duel fills the other seat with your own deck. "No one: one player's table" is the last row of a list under "Across the table" | Slows them |
| C | New duel remembers the deck last played, not the one open in the Builder. After opening another deck I nearly tested the old one | Wrong answer, quietly |
| D | The Builder never says a hand can be drawn. Searching "opening hand" says "No matches" | Many would stop |
| E | **The menu of a card in the hand slides away from the pointer** (below) | Stops them, and can play the wrong thing |
| F | The bottom of the hand is below the window's edge | Small |
| G | Dragging a Trap from the hand to its zone activates it. The stranger expected it Set | Slows them |
| H | "Effect as code", "about 30,000 tokens" and "see your provider's pricing" stand under every card, for someone who has no Ai connected | Worries them |
| I | On a phone, New duel says "Tab sits you at the other" | Small |

### E, the menu that slides

A card in the hand rises when the pointer is over it, and its menu hangs from it. Going to the menu leaves the card, so the
card sinks and the menu goes down two rows with it, under the pointer. I aimed at "To bottom of Deck" and the pointer stood
at "Banish". The stranger met it three times out of three and thought the menu did nothing. It is in Kotlin
(`DuelChrome.kt`, `VerbStrip`, which reads the raised card's place) and was ported to Rust.

## The change

Built in Rust on this branch:

1. **New duel asks "Who you play" first**: `Test hand  Both sides  A friend`. A test hand is chosen for someone who has not set
   up a duel before, and shows one thing to choose: the deck. *The app* joins the row when its seat is ported
   ([a game against the app](duel-against-the-app.md)).
2. **New hand** stands in the bar at a table for one. It shuffles the same deck again. If that deck is open in the Builder, it is
   dealt as it stands there now, so a card changed is a card that can be drawn. **Previous hand** and **Next hand** come beside it
   once there is one to go to: the last fifty, each as it was left, until another duel begins or the app closes.
3. **On a phone** New hand takes New…'s place at such a table. The other two and New duel… go under Table….
4. **New duel offers the deck in the Builder**, always.
5. **A card in the hand stays raised while its menu is open**, so the menu stays still.

| Now | After |
| --- | --- |
| ![The table for one, with no way to another hand](pictures/test-hand-now.png) | ![New hand in the bar, with Previous hand beside it](pictures/test-hand-after.png) |
| ![The menu has slid down with its card](pictures/card-menu-now.png) | ![The card stays raised and the menu stands still](pictures/card-menu-after.png) |

![New duel, asking who you play](pictures/new-duel-after.png)

Still to do, each in a page this branch does not touch:

- "Test hand" beside Guide in the Builder's bar, or in its menus where there is no room (D). The first hour's tester has
  that page.
- "opening hand", "draw", "goldfish" and "computer" as words the search answers to (D).
- "Effect as code" shown only once Ai is connected (H).
- A Trap dragged from the hand is Set, with Activate in its menu (G). This changes what an existing hand has learned, so it is
  for kai.

**For the person who knows the app:** New duel opens with the last choice of side made. Opening a table for a friend is one press
further. Someone who always played a library deck while another stood in the Builder now has to choose it each time.

## The steps after, and the second stranger

First hand 3, each hand after it **1**. Four hands: 6, from 12.

A fresh stranger tried it in Rust, on made-up cards. The text its session starts with had named the app too.

| | First stranger, before | Second, after |
| --- | --- | --- |
| Four hands | 25 | **6, with no wrong turn** |
| Two cards put on the field from their menus, and one taken back | 13, the menu failing three times | **5**, "the best part" |
| Going back to a hand they liked | Not asked | **Gave up** |
| A hand from the deck with a card changed | Not asked | 9 |
| Playing both sides, a turn each | Not asked | 10 |

It gave up because my first version offered the last hand in a note that went away after some seconds. Previous hand and Next
hand replaced the note. **A third stranger then drew three hands and went back to the first in seven presses, with no wrong turn.** The
test hand holds up. A fourth did the same in six, and told the hands apart by "Hand 2 of 3".

They also found that a duel begun from New duel was left half-dealt on the screen until something was pressed. That was a
fault of the Rust page (it forgot where the last duel's cards were, and asked for no new frame). It is mended here, with a test.

Small things they said, not yet acted on: the numbers that light up in empty zones after a move say nothing of what they are
for; long verbs are cut ("Banish face-do…"); whose turn it is shows only in a name's weight; playing both sides, the bar
says "Seat: Player 1" in the other's turn, and Tab is not in the list of keys.

## Checks

- Each of the changes has a test that presses the page. The menu's test fails without the change.
- `duel_shots`, which lays the page beside Kotlin's picture, differs in two pictures on purpose: `alone` (New hand is in the bar)
  and `setup`. Those two move when this is merged. No parity lane should move; that was not run.
