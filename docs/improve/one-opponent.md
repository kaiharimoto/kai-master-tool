# One opponent, wherever it was named

Rows C, E and F of [the event and its field](../usability/event-field.md). Built on `usability/practice`, which already writes the
event's field by name and lists it on Siding.

## Now

Two kinds of opponent look alike and are not:

- **A deck of the field**, named on Prep or brought to Format. Every deck of yours sides against it, it has a share, and its
  games count.
- **An opponent made on Siding**: a name and three cards, kept inside the one deck being sided. Open another of your decks and it
  is gone. It has no share, Prep never offers it, and the odds leave it out.

To have one of the second kind on another page, it is typed again there: a name and a share on Prep, **four entries**, and its three
cards and its plans stay behind. And a share read in Format's event table can only be changed on another tab, by a right-click on a
tile, a menu and a second menu: **four presses**.

## Then

1. **New opponent, on Siding, joins the field** where the deck has one. It is what Prep's own line makes: a deck with no cards yet,
   by that name, known by its three cards. Where the field has a deck by that name already, it is that deck, and it takes the three
   cards if it had none.
2. **One made before offers `Put in the field`**, one press. Its plans, its notes and its three cards go with it, and a decklist
   linked to it is copied into the field as Format's own Add does.
3. **`Name and cards…` on Siding works for a deck known only by its name**, so one named on Prep in a hurry gets its three cards later.
4. **A share is pressed where it is read**, in Format's event table: the shares open under it. **Two presses, from four.**
5. A tile, and the field's lines, show the three cards of a deck that has only those; the tile says `Name only` for `0 · 0 · 0`.

A deck with no field keeps its opponents as it does today, and nothing on the page changes for it.

## What it touches

- `pages/siding/opponent.rs` and `mod.rs`, `pages/format/event.rs` and `mod.rs`, `parts.rs` (`known_by`), `webs.rs`.
- **Nothing new is stored.** An empty deck in a web, a deck's covers and a plan's `deckId` all exist, and the Kotlin app reads all
  three. It shows such a deck without its three cards, since there a cover must be in the deck.
- No lane. Siding's compared pictures move only where an opponent made by hand is on show in a web: `Put in the field` is one action more.

## How it is proved

- An opponent made on Siding for one deck is there for another deck of the same field, on Prep's line and in the odds, with
  no plan of the first deck's.
- Put in the field: the plans both ways, the notes and the reasons are the same after as before, and pressing it twice makes one deck.
- The same name twice, in other capitals, is one deck.
- A `.ydkw` written with such decks and opened again has them, their shares and the plans against them.
- A deck in no field is as it was.

## What it does not do

- It does not put every old opponent in the field by itself: whether one belongs at the next event is the person's to say.
- The three cards do not travel in a `.ydkw`, which has no place for a deck's covers.
