# Practising and preparing on a phone

Walked in Neue 1.3.0's phone preview on the desktop, 390 by 780, by me with a mouse. No phone and no finger: the size of a
fingertip, the keyboard that covers half the screen, and holding it in one hand are not tested here. No stranger has walked it.

## The steps, beside the desktop's

| | Desktop, 1.3.0 | Phone, 1.3.0 |
| --- | --- | --- |
| The first test hand | 3 | 3: More…, Duel, Test hand |
| Each hand after it | 3, by typing | **4**: New…, Across the table, No one, Shuffle and draw |
| Prep, and a new event | 3 | 2: Prep is in the tabs |
| Siding's first opponent | 5 | 4: Siding, New opponent, its name, Add the opponent |
| To the deck, to plan a turn | 0 | 1 swipe |

## Where someone gets stuck

| | What happens | How bad |
| --- | --- | --- |
| A | **Duel is not among the tabs.** It is the tenth row of More…, a menu of about twenty-seven | Many would not find it |
| B | **A card's menu covers the card and half of the table.** It is thirteen rows tall. Which card it belongs to can no longer be seen (B119 is a part of this) | Slows them, every move |
| C | At a table for one the hand is small, while a third of the screen above the table is empty | Slows them |
| D | **On Plan the answers come after the questions.** The rounds, the record and the odds stand two screens down, under fourteen fields and "Remove this event" | Slows them |
| E | The Duel page says to "right-click" a card, and New duel says "Tab sits you at the other" | Small |
| F | While you pick cards on Siding, the count ("1 out · 0 in") has scrolled away | Small |
| G | Two of Shootout's five answers read the same ([Shootout](shootout.md)) | A wrong answer, quietly |

Siding is good here. After one swipe the whole deck, the Side Deck and the plan are on one screen, and a tap a card makes it.

## The least change

**Built in Rust on this branch:** another hand in one press; E, both; G; and the deck that jumped as the first card went in.

Left as designs:

- **A**: Duel in the tabs, and Format under More…. A newcomer looks for a hand to draw long before they look for a field, and the
  field is now written on Prep. This changes where kai's own thumb goes, so it is for kai.
- **B**: a menu along the bottom of the screen in two columns, the usual verbs first (Summon, Set, Activate, To GY), the rest behind
  "More…". The card stays in sight, raised, above it.
- **C**: at a table for one, the cards in the hand take the room above.
- **D**: one line under the event's name, always in sight: "8 rounds · 8-0 for the cut · 50%". Pressing it goes to the rest.
  "Remove this event" goes last on the page.
- **F**: the count stands in the line that says "tap to side out, going first".
