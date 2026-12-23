# Reading a guide a friend sent

Someone without the app opens the HTML file the app exports, on a phone, in its browser. Tested on 23 December 2026 with a guide
written and exported by release 1.3.0, of made-up cards.

## In short

- **It reads beautifully, and nothing can be taken away from it**: no list of cards, and no way to point a friend at a paragraph.
- **"Hands to solve" shows its answers.** In the app they are kept back until asked for; in the file they stand under the cards.
- Pressing any card opens its text, and Close comes back to the same line. The stranger called going from a mention to its place "lovely".

## Where someone gets stuck

| # | Where | How bad | The least change |
| --- | --- | --- | --- |
| 1 | The deck is two walls of pictures, small then large, with no names and no counts | Stops them | One picture of the deck, then its names and counts. |
| 2 | No list to buy or build from | Stops them | `Copy the list`. |
| 3 | A hand's answer is under the hand | Stops them | "What would you do first?" and `Show the answer`. |
| 4 | A hand's answer names a card, and the pictures have no names | Costs them | The hand's names over its pictures. |
| 5 | No way to say "this paragraph" | Costs them | A press on words offers `Copy these words`. |
| 6 | The first screen does not say what game it is, for whom, or how long | Small | One line under the title. |
| 7 | "Card index" at the top of a card's page looks like a button and is not | Small | Leave it out. |
| 8 | A card's mentions count every copy in the deck's pictures: nine, of which six are the deck | Small | Count places where it is written about. |
| 9 | The word Set has a small face-down card before it, read as a card nobody could find | Small | Leave it out of a hand's answer, where every other picture is a card in the hand. |
| 10 | "Sources" with nothing under it | Small | Leave it out when it is empty. |
| 11 | The bar at the top says the chapter before the one being read | Small | Change it when the chapter's name passes the bar. |
| 12 | A line of the contents is 23 px high to a finger | Small | 48. |
| 13 | A guide exported before the cards' pictures have arrived has grey boxes, and nothing says so when it is saved | Costs them | "12 pictures are still on their way: wait, or save without them?" |

## The redesign

Tried by changing the page the app had exported, in place: [`tools/usability/friend.js`](../../tools/usability/friend.js).

1. **Under the title, one line in quiet**: "A guide to a Yu-Gi-Oh! deck, for someone learning to play it. 3 chapters, about 1 minute. Tap a
   card to read it, or any words to copy them." The middle is the guide's own subtitle where it has one, and left out where it has none.
   Minutes are the words divided by two hundred.
2. **The deck** is one picture, then its names with their counts, Main, Extra and Side, each name pressing open its card. After it
   **`Copy the list`**: "3 Made-up Lantern", a line a card, in the order shown. A second action, `Copy for a deck builder`, gives the same
   deck as a `ydke://` code. The larger pictures go.
3. **A hand to solve** has its cards' names over its pictures, then the question "What would you do first?" as plain ink words, and
   **`Show the answer`**.
4. **A press on a paragraph** shows `Copy these words` under it, and a second press puts it away. On a published page `Copy a link to
   this` stands beside it.
5. **A card's page** lists the places that write about it: one a paragraph, a table's row or a hand, in the words themselves. The deck's
   pictures are not mentions. **A hand's answer is never shown there before it has been opened.**
6. The small mends of rows 7 and 9 to 12, and the question of row 13 when saving.

**For the person who has the app**: the reader inside it gains 1, 2, 4 and 5, and its hands already keep their answers. The PDF changes only by
1 and by the names under the deck: paper cannot hide an answer, so a hand's answer there goes to the end of its chapter.

**For the builder**: `BookHtml` and the layout it draws from (`BookFlow`); the card index's list of mentions; `YdkeCodec` for the code. Follow
[the guide checks](../guide/FORMAT.md#13-checking-guide-changes), and keep both of the page's paths working.

## The strangers

| Goal | The file as it is | Mended |
| --- | --- | --- |
| Say what it is, for whom, how long | Partly: no game, no length | Yes, at a glance |
| Which cards, and how many | Partly, by counting pictures and pressing each | Yes, 1 scroll |
| Read a card and come back | Yes, 2 | Yes, 3 |
| Decide before seeing the answer | **No** | Yes |
| The part on one matchup | Yes, 2 | Yes, 2 |
| Everything about one card | Mostly: nine listed, six of them the deck | Partly: the try did not mend the list, and it gave a hand's answer away |
| A list to buy from | **No** | Yes, 3 |
| Point a friend at a paragraph | **No** | Yes, 2 |

It held up but for the list of mentions, which 5 above now settles in words and **which no stranger has tried**. Two more things came of the
second: "What would you do first?" was in quiet and was taken for a box to type in, so it is ink; and in the try a name in the deck's list did not
open its card, which 2 above asks for.
