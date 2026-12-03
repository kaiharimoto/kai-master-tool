# Release notes fragment — the guide's format (`claude/guide-format`)

*A fragment for the joint release with the Seminars and the Heavy Swarm; the coordinating session folds it into that
release's notes.* kai's choices are `docs/guide/FORMAT.md`: direction A, "Column", on one Swiss grid. It changes `:core`
and Neue's shared code, so it ships on both tracks.

## Changed
- **The guide's PDF is on the phone's grid** (slice 1). Still the 400 × 866 pt phone page — the phone's scroll cut into
  pages, 1 pt to 1 px — now on six columns with an 8-point baseline and body type at 16/24, the size it is read at on a
  phone. Sections no longer start a page: chapters do, and sections run on after them, a head never left at a page's foot.
  Every left edge is a column's (heads, words and labels on the first; the contents' titles on the second), one type scale
  of six sizes, nothing under 11 pt in the page's own words. A labelled passage puts its label over it rather than in a
  margin. Each card's picture is one object in the file, drawn wherever it appears.
- **The pictures are on the grid too** (slice 2): laid out at the width they are read at and never scaled down, their
  cards a whole number of columns wide, their words at the grid's sizes — nothing under 11. A line's steps put each card
  on the first column with its number on it and the words beside it at 16/24; a board is five zones on columns 2–6 with
  no empty Extra Monster row, what changed framed 3 points and a set card hatched and tagged; a range is a bar on a 0–100
  axis with a tick at 50; tables have a heavy rule on top, rows 32 points tall at least, and on a phone a row too wide
  stacks into two lines instead of scrolling.
- **The HTML is on the grid** (slice 2): body 16/24, a chapter's bar sticking to the top on a phone, at a desk the
  contents in a rail on the left of twelve columns. Every block has its id, so a link can point at it. Each card's
  picture is in the file once, however often it is drawn (it was in 102 times for 27 pictures in the sample).
- **The reader in the app is on the grid** (slice 2): the same sizes, a point a dp, pictures laid out at the reading
  column's own width — the zoom that blew a phone's pictures up by a third is gone. A labelled passage has its label over
  it, as in the PDF and the HTML.
- **A mark beside every card, deck and term named in the guide's words** (slice 3): a card its chosen art, card-shaped and
  as tall as a capital and its descenders, on every mention; a deck — a matchup, a deck of the library — its cover art
  twice as a little stack, so it never reads as a card, on every mention; a term its own ink symbol on its first mention
  in a paragraph, from kai's glossary of sixteen (Main, Battle and End Phase; hand, Deck, Graveyard; Normal and Special
  Summon, Set, search, activate, negate; starter, extender, hand trap, brick). In the reader, the PDF and the HTML alike,
  from the `[[Name]]` the guide already writes — looked up card first, then deck, then term, when it is drawn, so nothing
  new is stored and older builds still read the words as they were. A matchup's siding shows its deck's art.
- **A set card wears the Duel table's card back** (slice 3, kai: "more recognizable than the lines"): kai's own back over
  the card's art at half opacity, so you still see which card it is — in a board, a line's boards and as Set's symbol.
- **Fixes from review**: a section's head never ends a page (it keeps with its first block, and a picture that fits a page
  moves to the next one whole); every type size in the PDF and the HTML is one of the six, big numbers included; at a desk
  the HTML's pictures fill the reading column; long labels wrap instead of being cut; micro caps keep Ai's name as written.
- **The guide as desktop slides** (slice 4): **Slides** beside PDF in the reader's bar makes a 16 : 9 PDF of
  1280 × 720 pages to present from — the cover with the deck's art, contents that link to each chapter, a chapter's
  opener with its sections, then one block a slide on twelve columns at 24/32 (tables too), a line as a film strip of up
  to five boards a slide on columns 3–12, each step's stops under its own board, a running head and `03 / 18` on each.
  Card art fills the last four columns: a lesson's card at full size, a matchup's deck and their key card.
- **A matchup is named once, with its deck's art**: a head such as "vs Maliss" carries the deck's cover stack (in the
  PDF, the slides, the HTML and their contents), and the siding under it no longer repeats the name.
- **Shared exports carry kept chapters only** (slice 4): the phone PDF, the slides and the HTML leave out a planned
  chapter, which is not written yet, and the Heavy Swarm's front page and progress chapter, which are views of the
  campaign — the reader in the app still shows them all. The slides never carry your own notes.
- **One typeface family for the whole guide** (kai, ahead of the new look): every word, number and label in the PDF, the
  slides, the HTML and the reader is set in one family — Inter for now — with no monospace; numbers use the family's
  tabular figures in the HTML and the reader. The family is one line to change (`BookType`); no font files were added.

## Stored data
- **A guide with a block from a later version still reads.** Until now a book was read in one piece, so one block of a kind
  the build did not know made the whole guide read as nothing — and Ai's next write to the guide started from an empty book
  and wrote it over the synced file. Now each block is read on its own: one this version cannot read is kept exactly as it
  was written, drawn as nothing, and written back unchanged. And a guide file that is there but cannot be read is never
  written over: `reader_guide` says so and stops. **No stored shape changes**: `guides/<deck>.book.json` is written as
  before (held in `OldDataTest`).
