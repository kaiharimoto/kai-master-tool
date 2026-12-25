# From nothing at all

25 December, the Rust app as at `bb350779e` with B871, a release build, each time from an empty home. **Two strangers**, one at a desk (1600 × 1000) and
one on a phone's window (360 × 800, the mouse as its one finger). Each was an agent that was given the screen, a hand and this goal, and nothing about the app:
*a deck of my own that I may play with at a shop, kept, and tried once*. They know roughly how the game is played, own no deck and have never used
a deck builder. They are evidence of where words mislead, and no count of people; no real phone was used. Kotlin was not walked: where this says "both apps", its code was read. Both searched by names of famous cards
they knew, which somebody newer than they are would not have.

**Both got there without help.** Nothing was a wall. Three small faults are mended; the rest waits for after the rewrite.

## The design

**Somebody with nothing has no place to begin, and somebody with a deck is not told what it is for.** Two small things, in Neue UI's own means:

1. **Over an empty deck, two words to press: "Start from a deck…" and "Import…".** The first lists a few recent decks by name, whole and legal in what is played
   today, from the tournament lists the app already reads for Ai (`YgoProDeckDecks`). One press puts a copy on the builder, named "Copy of …", to change card by card. With no
   connection it says so. They go with the first card, so for someone who knows the app nothing changes but an empty page.
2. **At the fortieth card, "Legal in TCG" is followed once by "Test hand".** The same word stays in the builder's More… and in the deck's row on Decks.

To be tried with the same goal and two new strangers. What to look for: the number of actions to a legal deck (57 and 50 now), and whether anybody goes to Shootout first.

## The steps

| | Desk: actions | Phone: actions |
| --- | ---: | ---: |
| Past the setup | 4 | 7 |
| The first card in | 3 | 4 |
| Forty cards, "Legal in TCG" | 57 | 50 |
| Named, and seen in Decks | 6 | 6 |
| Sure that it is kept | 0 | 4 |
| From there to five cards in hand | 3 | 2 |
| One turn played, the next begun | 19 | 4 |
| Whole walk, wrong ways included | 94 | 82 |

The rows end where the next turn began; the few actions left were a look about afterwards. The desk's 19 are a fuller turn: a Spell, two monsters out of the Deck, an
attack. Both decks were still there after the app was closed and opened again, which I tried myself.

## Where they stopped

**Slows** means they went the wrong way first. **Puzzles** means they went on without understanding. Nobody was stopped for good. *Seen before* names the
page that has it already; the others are new.

| # | Where | What happened | How bad | The least that mends it |
| --- | --- | --- | --- | --- |
| 1 | The empty builder | 14,752 cards by the alphabet, "1 issue" before anything was done, and nothing that says where to begin. **The phone's stranger names this as where a beginner quits; the desk's puts it second** | Puzzles | "Needs 40 more" ([first deck](first-deck.md), built there), and a way to start from a deck: the design above |
| 2 | A finished deck, and no word for playing it | Nothing on the builder or in the deck's own More… says play or try. The phone's stranger went to Shootout, "which sounded like a match": 3 of 4 actions wasted. The desk's guessed that "01 Builder" opens a list | Slows | "Test hand" in the builder's More… and in the deck's row, on the deck in question |
| 3 | The table, the first time | A line of commands, sixteen keys, boxes with no names. A Spell was activated and resolved and nothing happened: only then did they understand that every card is moved by hand. **The desk's stranger names this as where a beginner quits**: "it's broken" | Puzzles | On the first table: "You move the cards yourself. Neue keeps the zones and the count, not the effects" |
| 4 | The table's Draw phase | The desk's clicked the Deck to draw, as at a table; it lies open instead. They no longer knew whether to draw on turn 1; the phone's passed over the phase. "Next turn" draws by itself, unsaid | Slows, 3 | Say it at the roll: "Going first: no draw" |
| 5 | An attack with nobody there | "Click a monster, or their life points for a direct attack", on a table for one that has neither | Slows, 2 | Do not offer the attack at a table for one, or say why it cannot be |
| 6 | TCG, OCG or Genesys | Both left TCG because it was chosen, and neither is sure that a shop plays it. "Legal in TCG" rests on that guess | Puzzles | "TCG: what shops play outside Asia", and the same for the other two |
| 7 | A card not sold in the TCG goes in | A forbidden card is refused in a sentence; one never released there is taken without a word and marked ✕, which the phone's stranger took for a delete button. The reason is cut off in Legality (a long name, then "…"), and the card has another of nearly its name. 6 actions to see why and take it out | Slows | Say it as it goes in, as with a forbidden one; the reason first, then the name |
| 8 | On a phone, the first swipe after a search | Typing opens the whole list; the first swipe through what it found puts the page back to Split, where less than one row is left. Written on purpose (`PoolDock.afterTyping`), and at 360 × 800 it hides what was found | Slows, 2 | Stay at Pool while something is typed in the search |
| 9 | Is it kept? | At a desk "Saved" stands grey over an empty deck, and was read as a button that cannot be pressed. On a phone nothing says it until More… is opened | Puzzles | "Saves by itself" where nothing is there yet; on a phone, under the name |
| 10 | "Update…" on a phone, bold, beside the deck's name | Read as "update my deck", and never pressed | Puzzles | "New version…", and not beside the name |
| 11 | "Guide" on a phone, on a new deck | Taken for the app's help. It answered "Save the deck first", so they looked for a way to save, and there is none | Slows, 1 | A new deck with a card in it is saved by asking for its guide |
| 12 | The menu of a card on the table | "Special Summ…", "Banish face-do…", "To bottom of D…" at a desk; on a phone it lies over most of the table | Puzzles | As wide as its longest word |
| 13 | On a phone, the table | Its cards fill the lower third, under an empty half, too small to read; the hand is cut off by the tabs; "Ch…" is the chain | Slows | Seen before: [the whole walk](whole-walk.md), 10 |
| 14 | On a phone, Shootout's answers | "Plays …", "Likely …", "Coin …", "Likely …": two read the same | Puzzles | Two lines each |
| 15 | The words over the empty decks, on a phone | The same sentence twice, with no name for either deck, and the third cut through its second line | Puzzles | Seen before: [first deck](first-deck.md), built there |
| 16 | Legality on a phone | The deck and the pool show through behind its words | Puzzles | More ground under a panel that has much to read |
| 17 | The setup | 11 steps, and 8 on a phone. Both pressed Later among them. The phone's thought the app was broken at "FFmpeg is not beside the app" (this build has none), and read "Ctrl 6" there. "Bring your decks" has nothing for someone with none | Slows | Seen before: [the setup](setup.md) |

**Words neither knew:** OCG, Genesys, `.ydk`, EDOPro, WebDAV, webs, Prep, Siding, "67 · 30 by text", "Attach as material". Each also named Fitted, and "Text" or "Side" by the search. The desk's
stranger met "about 30,000 tokens … see your provider's pricing" beside a card and stayed away from it, for fear of being charged.

## Faults, not designs

Three, in [the list](../rust/BUGS.md): your own open Deck could not be read (B920), the coin and the die lay over the line that says how to attack (B921), and "Opening hand in 1
cards" (B922). All three are mended in both apps.

## What held

- Both had the first card in within a few actions of the builder: the empty deck's own words say how, at a desk and on a phone.
- The search put the card meant first. Copies are counted on the card, and a third fades it.
- "Main Deck has 13 cards, minimum is 40", and the change to "Legal in TCG" at the fortieth, were understood by both.
- The card for the Extra Deck went there by itself. Taking a card out offers Undo.
- "Test hand" dealt the deck on the builder with no question asked.

## The guide, read by two more strangers

[From nothing to a deck you have played once](../help/from-nothing.md), on a phone's window of 360 × 800, the guide their only help. The first reached the end in about 109
actions, going to and fro between the computer's part and the phone's, and three sentences were wrong for them. Each part is whole now. The second reached the end from the
phone's part alone, in about 149 (each key that deletes a letter counted), with a Spell that searches the Deck among what they tried. What stopped them is mended in the guide. What the
guide cannot mend, for after the rewrite:

| Where, on a phone | What happened | How bad |
| --- | --- | --- |
| The list of a card's moves on the table | It stays open behind the card that **Read it** shows, and when the page is left. The next tap then does one of its moves: "Target", twice, by two strangers | Slows |
| The same list | One card's list scrolled down, the next card's opens scrolled too, with **Read it** out of sight: the tap was "Activate" | Slows |
| The search | No key or word empties it, so it is deleted letter by letter. The same for a deck's name, where the caret lands in the middle | Slows |
| The pool | The number of cards in the deck is not said there | Puzzles |
| The pool | Cards no deck may hold stand among the others, first for some words | Puzzles |
| A monster's ATK changed by a card | No way to note it is found | Puzzles |
