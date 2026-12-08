# Release notes fragment — the guide's first designed visual (`claude/guide-textbook`)

*Both tracks (it changes `:core` and Neue's reader); the coordinating session folds it into the release it ships in.*

## New: Simultaneous Equation Cannons, by the Level or Rank you hit

- **A picture of what the deck's Extra Deck pays.** Under the Cannons table, a table of totals by their monster's Level or
  Rank, each total it pays marked with its pieces (the Xyz's Rank · the Fusion's Level). Then a panel for each Level or Rank,
  its totals drawn as lengths: the cards as two Xyz and a Fusion end to end, and their monster as long as one Xyz and the
  Fusion.
- **Colour by card type.** Fusion purple, Xyz near black, their monster brown. Each is named beside its colour, and on a
  dark reader the Xyz is lit grey rather than black.
- **Worked out from the deck as it is.** The visual is drawn from the Extra Deck when the guide opens, never stored. It
  shows only what the deck pays, and a Level or Rank it cannot pay at any total says so.
- **Composed for the screen.** On a desk, three panels a row; on a phone and in the PDF, one under another. The slides take
  the desk's.

## Needs these versions on every synced device

The new block is kept, not drawn, by builds from neue-v1.2.15 / v1.4.92. Older builds would read the whole book as nothing,
as with the textbook's kinds.

## Stored data

One new block kind in `guides/<deck>.book.json` (`visual`); no preference, schema or deck-file change.
