# The phone's deck and pool side by side

Row 18 of [the first hour](../usability/first-deck.md): "the split view shows half of one row of cards under six rows of words".
Built on `improve/phone-split`, on `rust-work/r710a-sync`, which has just finished the phone's builder.

## Now

![Now: a tall phone with a row and a bit of the pool, and a small one with none](pictures/phone-split-now.png)

An upright phone at Split, in dp:

| | Tall, 411 × 914 | Small, 360 × 640 |
| --- | ---: | ---: |
| Words between the deck and the pool's first card | 244 | 238, and no card |
| Whole rows of the pool in sight | 1 | **0** |
| Blank under the deck | 70 | 0 |

The words are five rows: the dock's stops, its tabs, the search, the pool's switches, and a count. On the small phone they are all the pool
there is. Someone who adds a card there does it at Pool, without the deck, and goes back to look.

## Then

![Then: three rows of the pool, and one on the small phone](pictures/phone-split-then.png)

| | Tall | Small |
| --- | ---: | ---: |
| Words between the deck and the first card | 124 | 124 |
| Whole rows of the pool in sight | **3** | **1** |
| Blank under the deck | 0 | 0 |

1. **The dock has one row**: `Cards  Details` at its start, `Deck  Split  Pool` at its end, each a finger wide with the groups on, on
   the narrowest phone. The whole of it is still what a thumb drags. At Deck it is all of the dock there is, and a tab pressed there brings up
   what it names.
2. **The pool begins where the deck ends.** At Overview the deck is as tall as its cards make it, and what was left blank is the pool's.
   **It stands still while cards are added from it.** The deck keeps room for four rows of its main deck, so one built up to
   forty never moves the pool. The row that starts at 41 or at 51 waits: the deck's cards give way until something other than the
   pool is touched, and then it has its row.
3. **Beside the deck the pool says only what is not as it was.** The search says how many cards there are already. The switches (All cards,
   New list, Text, Side) are at Pool, and come to Split when one has been turned; the count, when fewer cards are found.
4. **"Let go to remove" is said in the search's own place** while a card is carried over the pool, so that nothing under the finger moves.

## What it touches

- `builder.rs` and four lines of `panes.rs`. The dock's arithmetic, which the lanes hold, is asked with other numbers and not changed.
- Nothing stored. The stored stop and card size mean what they did.
- The compared pictures of an upright phone differ, all eight of `ways`. A phone lying down, a tablet and the desk are as they were.

## How it is proved

- `tests/phone_split.rs`, on both phones: whole rows in sight under the whole deck; every tab and stop 48 dp either way on one row; what is
  turned is said and can be turned back; a card carried over the pool moves nothing in it and comes out of the deck; no frame at rest.
- The tests of the phone, its fingers, its gestures and its panes pass as they were.
- A card tapped twice, and twice again in the same place, is added twice: from 0, 9, 10, 19 and so on to 50 cards, on both phones, with
  nothing in the pool moved.
- Twelve mistakes planted. Two got through, and have a test now.
- Working out the page costs 3 ms more of 21 with fitted groups, in a debug build; not measured in a release one.

## What its critic and a stranger found

- **Critic:** the pool dropped a row of the deck as the deck began one, under a thumb that was adding cards. At 10, 20 and 30 cards the
  second double-tap added nothing; at 40 it added another card. Mended as above.
- **Stranger, upright, told nothing:** "Split" was the word they used for seeing both, in every job. Taking a card out took one drag.
- **Left, and theirs:** a search takes the dock to Pool, so the deck was never seen while finding a card by its name; back from Deck the
  pool has lost its place; at Deck the cards are no larger and half the screen is white; "All cards" reads as "show all" while a search is
  on. Whether the Kotlin app does the same was not checked.

## What it does not do

- It is not joined with [the filters' index](filters.md) yet, nor with R7.13's lists. Opened at Split, the filters would still have
  little room: opening them should take the dock to Pool, as typing does. That is one line once the two are together.
- The compact sizes of the deck's cards scroll, and keep the share of the screen they had.
