# The eleven redesigns, met together

26 December, `usability/practice` at `5b883885f`, a release build, empty folders: a desk of 1440 × 900 (siding at 1920 × 1200 too), a
phone of 360 × 800, and one lying down, 800 × 360. **By critic A, who knows the app and had read the page of redesigns first.** So this
is no stranger's evidence. It shows what breaks, and not what a newcomer would think. The phone is a window with a mouse for its finger.

The goals: get in, bring a friend's deck, see four hands, start another deck, plan a matchup, play the app, enter an event, begin a guide.

| | Redesign | Verdict | Presses, and what stopped me |
| --- | --- | --- | --- |
| 1 | Another test hand | **Ready**, one change lying down | Four hands: 6 at the desk. Back two hands and on two: 4, and a card played was still played. Lying down, *Previous hand* is inside *Table…*, while the row of *New hand* is half empty |
| 2 | Paste a deck | **Ready** | 4 in the setup, 3 on the phone later. Text that is no deck is refused in plain words. With the caret in the search, a deck still comes in as a deck |
| 3 | The setup in three steps | **Ready** | 3 on both. Nothing stopped me |
| 4 | An event, on one page | **Ready**, two changes | A deck and its share: a name, Enter, a number, Enter. The caret goes on by itself |
| 5 | New duel asks who you play | **Ready** but for kai's question | On the phone 5 to the table, 1 to roll. It took its turns, and its second attack took half my life points |
| 6 | Ai set up by who you are | **Ready as far as I went** | The first two pages alone, with no key |
| 7 | A guide by hand | **Ready as far as I went** | 3 and a sentence to a guide with a chapter; 1 to *Share…*. Nothing was sent |
| 8 | The index says what each page is for | **Ready with a change** | The index and *More…* led me right the first time. Lying down they do not |
| 9 | An empty deck says what it is | **Ready on a phone; a change at the desk** | The words follow what one does: with *Side* on, they say to turn it off |
| 10 | The whole hand on a phone | **Not yet** | Upright, a test hand is whole. The two other cases are not |
| 11 | The siding page keeps still | **Not yet** | It keeps still for five cards. The sixth moves it |

## What to change

**11, the sixth card.** On the phone the sixth card out opens a second row, and the deck moves down 45 px, which is the height of one row of
it: the next tap meets the card a row above, and takes back one already out. At 1920 × 1200 it moves too, and every card of the deck
becomes smaller. At 1440 × 900 it stays. Plans of six and more are common. The deck should stand where it is at any number: on a phone the
page scrolls by what was added; at a desk the room of the plan is settled before the first card.

**10, two hands that are not whole or not readable.** Upright, in a duel for two, my hand is cut by the foot of the page: 54 px of about 66,
with 80 px of nothing between it and the table. Lying down, the hand is whole, but a card is 30 px wide: I could not tell two of them apart.
The words about the card take half the window there while no card is chosen.

**8, the index of a phone lying down.** It shows five names. Duel and Settings are under them, and nothing says that it scrolls. A name cut in
half at its foot would say so. *New deck* is first in a phone's *More…* and is not in the desk's at all. Two sentences told me little: "Rate
hands to rate your cards" and "Small programs, run and watched".

**9, the word that clears the search.** At the desk *Clear* comes in where *Filters…* stood. *Hide* goes to a second row, and the whole pool
moves down 20 px at the first letter. It belongs at the end of the search's own line.

**4, on the phone.** A deck's name is cut after seven letters, with 100 px free in its row. The number of players shows a grey 64, which reads
as filled in, while the page beside it asks for the number.

**1, lying down.** *Previous hand* and *Next hand* in the row of *New hand*.

## Smaller

- 2: a name with a letter wrong is taken for the card it is nearest to, and nothing says so. The note of the names not found goes after some
  seconds, and there is no way back to it.
- 4: "Count long matches as losses" is cut at 360 px.
- 7: "Edit section" touches the first line under it.
- On the phone the first hint stands over the pool, and 12 px of cards are left in sight.
- Siding: the deck's name after "Siding as" looks like something to press, and did nothing.

## What this does not say

No stranger has met 1, 2, 3 and 8 to 11 on this code yet. After 8, 10 and 11 are mended, one on a phone would say more than I can.

## Tried again, the same day

`usability/practice` at `77aab46bc`, the same sizes and by the same critic, in new folders.

| | Now | What I saw |
| --- | --- | --- |
| 11 | **Ready** | Ten out and nine in on the phone, ten and six at 1440 × 900 and at 1920 × 1200: the deck stands where it stood, at the same size. The plan was there after a restart |
| 10 | **Ready upright, and for a test hand lying down** | In a duel for two the near hand is whole. A test hand lying down has cards about 50 px wide, and I could tell them apart |
| 10, a duel for two lying down | **Not yet** | A hand card is 23 px wide, *End turn* is cut in half, and the name of the next phase is not to be seen. The words about a card take half the window with no card chosen. The opening roll covers the table and the top of the hand, and a die lies on its own number |
| 8 | **Ready** | Seven names lying down. *New deck* is first in the desk's *More…*. The two sentences now say what one gets |
| 9 | **Ready** | *Clear* comes at the end of the search's line, on all three, and nothing else moves |
| 4 | **Ready** | A name of 17 letters is whole. "How many are expected" |
| 1 | **Ready** | *Previous hand* and *Next hand* beside *New hand* lying down |

Still open, and small: under *List* the siding plan grows and moves the deck. Lying down, *New duel* for both sides ends at "Your deck": the
deck across the table is below, and nothing says so. The list under *Smaller* stands as it was.

A stranger can be given the phone now, held upright. Lying down they can be given everything but a duel for two.

## The four that came after, on 29 December

`usability/practice` at `2eaa9822f`, by the same critic, in new folders: phones of 360 × 800, 800 × 360 and 914 × 411, each a window with a
mouse for its finger, and larger letters not tried.

| | Verdict | What I saw |
| --- | --- | --- |
| 11, again | **Ready** | The deck's name after "Siding as" opens the list of decks. That one can be chosen is held by its test: I had one deck |
| 13, a card's name over what it can do | **Ready** | Upright it heads the menu; lying down it stands over the picture, and the next card begins at its name though the last was scrolled. With *Only this seat's eyes*, a card face down and a card in their hand have no name, and *Read it* says "A face-down card" |
| 14, a duel for two lying down | **Ready** | At 800 × 360 a card on the table is 33 px wide and one in the hand 41, and I could tell them apart; at 914 × 411 39 on the table. *End turn* and the next phase are whole. I threw the dice, summoned, looked through the Deck, ended the turn and read the log |
| B1292, the siding guide with pictures | **By its test alone** | The mend is on the lead's line and not in this branch's tree, so I could not press it here |

A fault met on the way, older than these: after a Deck is looked through, *Shuffle* stands on it for some seconds, cut to "S…" at 914 × 411
and an empty box at 800 × 360. *Shuffle and close*, over the open Deck, is "S…" at 800 × 360 too. So nobody new finds how to shuffle there.
The offer is as wide as a card, in Kotlin's app too by reading.

Small. Lying down, the dice come to rest on the numbers of the opening roll. A card's text is under its picture and wants a scroll. On the
first page of the setup at 914 × 411, *Next* is below the window's foot and nothing says so.
