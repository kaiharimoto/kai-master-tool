# Siding against each deck, and drilling it

**The goal in a player's words:** "Work out what I take out and bring in against each deck, and learn it by heart."

Walked in Neue 1.3.0 for Linux by me and by one stranger, who took thirty-one actions for a plan each way and the drill, and
called the drill "the best part of the program". It is the best of the preparing pages, and most of it needs nothing.

## The steps today

| | Steps |
| --- | --- |
| The first opponent, from the Builder | 5: the title, Siding, New opponent, its name, Add the opponent. Its cards come by themselves |
| A plan for one turn, two cards out and two in | 4: a click a card |
| The other turn | 1, and a click a card |
| To the drill | 3: the title, Prep, Drills |

## Where someone gets stuck

| | What happens | How bad |
| --- | --- | --- |
| A | **The deck moves down after the first card**, by the height of the row the card appears in. My second click fell in the wrong place, and so did the stranger's | Slows them, every plan |
| B | Opponents belong to the deck being sided. Open another deck in the Builder and the page is empty | Reads as lost work |
| C | The page does not say how to side another of your decks. The stranger found it on the wrong deck and could not change it there | Slows them |
| D | "15 dead" beside Side Deck coverage, "How they side", and the marks `– – · •` need a second reading | Small |
| E | Going second starts empty. Most plans share most of their cards with going first | Work done twice |
| F | A drill needs an event, though it needs nothing from it | Slows them |

## The least change

- **A**: the room for the first row of cards is kept from the start. **Built in Rust on this branch, with a test.** A sixth card one
  way still opens a second row.
- **B**: opponents are shared by all your decks ([the event and its field](event-field.md), point 2). Until then the empty page
  says "None for this deck. You have 3 for Made-up Lanterns…" with that deck one press away.
- **C**: the deck's name after "Siding as" opens the list of your decks.
- **D**: "15 not used yet". The marks become words: `first: planned`, `second: not yet`.
- **E**: an empty turn offers "Start from going first".
- **F**: Siding offers "Drill this…" beside the plan.

**For the person who knows the app:** nothing moves but the deck, which stands a row lower before the first card.

## A newcomer with the guide

One player followed [the guide](../help/siding.md) with nothing else, on pair B's newest: all four steps on the first try, and each claim
tried. **It can be done with the guide alone.** The guide's sentences are mended. Three faults of the page went to pair B,
who mended them at 898b77b2 with tests; no stranger has met the mends, and I have not tried them by hand:

- After another deck was chosen beside "Siding as", opening one's own deck from Decks still showed the other on Siding. Someone could
  plan for the wrong deck and not notice.
- A renamed opponent keeps its old name in Drills.
- New opponent opens with no field written in, so a name typed at once goes nowhere.
