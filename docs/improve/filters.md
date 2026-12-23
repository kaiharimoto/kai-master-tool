# The pool's filters as an index

Row 21 of [the first hour](../usability/first-deck.md): "Type" and "Level" are two scrolls down the filters, and "Monster type" and
"Type" are separate headings. Built on `improve/filters`, on `rust-work/r713`, which has the panel.

## Now

![Now: four facets of seventeen in sight](pictures/filters-now.png)

Seventeen facets stand open one under another in a box 380 px tall. **It shows four of them, and is more than three boxes long.** The
order of the results and the rules come first, and what a card is after them. Nothing says what is on but the figure on `Filters 2`: to
see which two, the whole of it is scrolled.

A card by its level and type took a stranger **ten actions**. Someone who knows it presses three times and turns the wheel through two
boxes.

## Then

![Then: every facet asked of often in sight, one open, and one in use](pictures/filters-then.png)

1. **A line a facet: its name, and what it asks now.** `Level or rank   4, 7…` in medium, or `Any…`. A press opens what it offers under
   it, and closes the one open before. It is NEUE-UI §6.5's second way, for six options or more: the chosen alone, the rest one
   press away.
2. **What a card is stands open over them**, five words: Monster, Spell, Trap, Main deck, Extra deck.
3. **What is printed at a card's head comes first**: Monster card, Attribute, Type, Level or rank, ATK. Then its effect and archetype, then
   what is not on the card. The order of the results is last, since it narrows nothing.
4. **Eight asked of seldom are behind `More filters`**: Link rating, DEF, Spell or trap, Banlist, Ability, Pendulum scale, Link arrows, and
   Genesys points while nobody counts them. One in use is always shown, and so is Spell or trap once only those are asked for.
5. **"Monster type" is called "Monster card"**, so that "Type" is one thing.

Level and type are then **five presses with nothing scrolled**. One facet costs a press more than it did for someone who knew where it was;
what is on is read at a glance. With none open the index is 328 px tall where the box was 380, so half a row of cards more is in sight.

## What it touches

- `filters.rs` and one word in `builder.rs`. A press says the same filter as before, by the same names.
- The search pop-out keeps its open panel: it has a whole pane for it, and it is always open there.
- Nothing stored: which facet is open is let go with the window. No lane. The studio's two pictures of the filters differ.

## How it is proved

- Every facet asked of often, and all that any one of them offers over a pool with as many types as the game's, ends within the box:
  measured, the lowest at 350 of 364 px.
- Five presses find a type at a level with no wheel turned; the line says what is asked; a line changes only when its own facet does.
- Eight mistakes planted, all caught.
- `neue-pages` but for the duel, Shootout, the webs' pictures, the companion and the reader: 575 pass and 3 fail. One is the studio's two
  pictures of the filters. The other two fail on `rust-work/r713` without this: the builder asks for a frame at rest, and a count of rows in
  Settings.
- **To come:** a critic, and the stranger's own question again.

## What it does not do

- On a phone with the deck and the pool side by side the box is still about two lines tall. That is the split view's to mend, next.
- It does not take a filter typed as words ("level 4 dragon") in the search.
