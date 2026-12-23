# Practising and preparing on a phone

Walked in Neue 1.3.0's phone preview on the desktop, 390 by 780, by me with a mouse. No phone and no finger: the size of a
fingertip, the keyboard that covers half the screen, and holding it in one hand are not tested here. Two strangers have used the Rust version since
([below](#two-strangers-on-the-rust-version)).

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

## Two strangers on the Rust version

Each had the app at a phone's size, one finger, no help and the same seven goals. The first could not type, by a fault of the test
and not of the app, so only its goals 1 and 2 count.

| Goal | First | Second | Shortest now |
| --- | --- | --- | --- |
| Three hands, and back to the first | done, 29 actions | done, 10 | 6 |
| Read a card, play two, take one back | done | done, 8; **the card's words could not be read to their end** | 7 |
| The regional, its rounds and the record | not tested | done, 11 | 11 |
| The field, and the chances | not tested | done, 9 and a slide | 9 |
| Two cards out, two in, against one of them | not tested | done, 5 and two slides | 5 |
| A practice game won | not tested | done, 5 and three slides | 5 |
| The day: pack one thing, log a round | not tested | done, 4 and two slides | 4 |

**It held up:** the second stranger did all seven with no help, once Test hand stood in More…. They called Siding "the best part of
the app".

Both knew one thing beforehand: their session names an app of kai's for building decks and preparing for tournaments. It says
nothing of where things are.

### Mended after them, with tests

| What happened | Now |
| --- | --- |
| Test hand was hard to find | A row in the phone's More…, from every page |
| A card's words were cut at the foot of the screen, and a finger on them slid the menu behind | They scroll to their end, and the menu goes when the card is read |
| That menu then began at its middle, with "Summon" out of sight | It begins at its top each time |
| Previous hand and Next hand were in Table…, a press each time | They stand under the bar, once there is a second hand |
| The hand was cut by the tabs, under half an empty screen | It stands whole in the height that is left over |
| Nothing said which deck the hand is from | The deck's name stands where "Player 1" did |
| The keyboard could not be put away by a tap elsewhere | It can, on every page with a field |
| The rounds and the odds were far below what they follow | They follow it |
| "8-0 or better", of eight rounds | "8-0" |
| "50%", with nothing said of what | "50% to win a match" |
| Table… showed computer keys | Not on a phone |
| The page did not move for a field low on the screen. The test draws no keyboard; read in the code, nothing did but the Companion | On Prep, Format, Siding, Shootout, Settings and in the duel's log the page ends at the keyboard and the field comes into sight. Dialogs and the palette stand clear of it too |

Only Test hand's row, and the rounds and odds where they are now, were there for the second stranger. No stranger has seen the
rest yet; the next one on a phone meets them.

**Seen on the emulator** (run 51438204458, e8afdcca): a phone's own keyboard comes up for a page's field, the field stands over it, and
its Enter puts the deck in the field. On the tablet the keyboard covers more than half the page and the field stood under it; mended
since, and to be walked again.

**A stranger with a mouse for a finger could not have found this:** on a real phone the keyboard's own Enter did nothing in a page's
field, so no deck could be put in an event's field. Found by reading the code, and mended. The runs above were on the desktop's
window, where Enter is a key. The walk on the emulator now does this step, and has passed on the phone.

**Lying down** (found by the first-deck session, whose strangers named it): the test hand was cut by the foot of the screen, under two
rows of controls and beside a list of keys no phone has. Now there is one row of controls, no list of keys, the hand whole, larger
cards, and the deck's name after "Duel" at the top, where a long one has room. No stranger has seen it yet.

**An eleventh stranger, upright** (asked by the first-deck session, abb18c67): the test hand's five jobs in 12 actions with no wrong
screen: a hand 2, a card's words 2, three more hands and one back 5, a monster down and the turn ended 3. What unsettled them is
mended since: numbers in the free zones after a card was put down (they are keys, and are not shown on a phone now), and names in the
hand too small to read with empty room above (the hand takes some of that room).

### Left

- At a table for one, nothing says whose turn it is after Next turn; it draws, and says "Turn 2". Before a second hand is drawn nothing
  says that the first can be gone back to.
- A card's menu covers most of the hand.
- Prep opens where it was left, so Practice and The day can be out of sight above.
- On the day, the rounds stand under the whole packing list.
- After a game is logged, the same table stands twice and pushes "Log a game" down.
- "Won" and "Lost" have reasons above them ("Bricked, Interrupted…") that do not say they are optional.
- "points of width", "sided games" and "Coverage 15 dead" were not understood.
- More… begins with other rows on the Builder, so a row is not where it was.

## Where the Rust version is meant to differ from Kotlin

For the reviewer: these are choices, not faults of the port.

- **The soft keyboard.** The page ends where it begins and the field is brought into sight, as the field takes the keys and as the
  keyboard comes up, and never after, so the page can be read away from it. The Builder keeps its height, as in Kotlin, or every card
  would jump. A tap where nothing is to press puts the keyboard away.
- **A date or a figure on Prep is written again from nothing** when it is pressed (Date, Players, a share, Everyone else, Decklist due,
  minutes). What stood there is read in quiet until the first key, and stays if nothing is typed. The first Backspace takes it out.
- **The hand on a phone** stands whole, unless the other player's hand is drawn across from it, and is
  larger where there is height left over. The zones show no numbers after a card is placed. At a desk a fifth is under the foot, as in Kotlin.
- **A table for one** says the deck's name where Kotlin says "Player 1"; on a phone, in the bar after "Duel".
- **A phone lying down** has the duel's controls and the command line in one row, and no list of keys.
- **Reading a card on a phone** puts its verbs away. Its keys' list is not shown there.
- **Wording:** "8-0 makes Top 8" where nothing is better; "to win a match" beside the odds; "odds said" beside a round.
