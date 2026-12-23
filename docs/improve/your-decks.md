# Your decks from the builder's bar

Rows 6 of [the first hour](../usability/first-deck.md) ("The list of decks is behind the word Builder"), step 1 of
[a game against the app](../usability/duel-against-the-app.md) ("Nothing says that the title is the menu"), and the first line of
[practising](../usability/practice-first-impressions.md).

## Now

To put another deck on the builder: press `01 Builder`, press Decks, press the deck. **Three presses and two pages**, or two
with Ctrl 2 for someone who knows it. The builder leaves the screen and comes back.

`01 Builder` is the only way to every page for someone without the keys, and it looks like a heading. Two of the usability
sessions wrote that down before anything else, and one guessed it only "because nothing else was left".

## Then

```
01 Builder…                    Decks…  Lantern Parade   Legal in TCG              Guide   Undo Redo …
```

1. **`Decks…` stands before the deck's name.** It opens the last eight decks changed, the one on the builder in medium, each
   with when it was changed; then `New deck` and `All decks →`. **Two presses, and the builder stays.**
2. **The title is written `01 Builder…`** on every page. NEUE-UI §6.5 already says it: a value shown alone, with the rest one
   press away, is followed by `…`, as `TCG…` and `Fitted…` are. The title is such a value and was the one without it. With the
   index pinned, a press goes to the Builder and opens nothing, so there it has none.

## What it touches

- `shell/bar.rs` (the title; a page may stand something before its subject), `pages/builder.rs`, `menus.rs`, `pages/decks.rs` (its way
  of opening a deck is shared, so an unsaved deck is asked about as it is there).
- Nothing stored. No lane moves: the menu is `neue-pages`' own. The pictures compared with Kotlin's differ at the title on
  every page, and before the deck's name on the builder.

## How it is proved

- Tests that fail without it: the two presses change the deck and the page never turns; the order, the one in medium and the
  ages; an unsaved deck is asked about; a deck of a web is left to its web's own switch; none of it runs into the name at any
  width from 700 to 1920; under 900 it is in More.
- The deck's name starts where it did wherever there is room for both, measured at five widths.
- Opening the menu over 300 decks costs less than a frame, or is said here.
- A stranger, asked to "open your other deck", from the session of the first hour.

## What it does not do

- It does not find a deck by a word: that is the Decks page's, and Ctrl K's.
- A phone has Decks along its foot already, and does not change.
- It does not mend how the pages are named, or that ten stand in one list.
