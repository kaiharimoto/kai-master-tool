# Release notes fragment — the reader's guide as a textbook (`claude/guide-textbook`)

*Both tracks (it changes `:core` and Neue's shared code); the coordinating session folds it into the release it ships in.*
kai, 2026-12-08: the guide is to read "like a scientific paper or a textbook". The plan is `docs/guide/TEXTBOOK.md`.

## New: a guide can argue, derive and show

- **Charts** in ink: the chance to open a card or a role by copies run, how many of a role a hand holds, the chance by
  cards seen — worked out from the deck as it is, every value written; and bars or lines of the writer's own numbers, each
  checked. A chart of one card stops at three copies, or at its limit on the list in force.
- **Formulas and worked examples**: drawing without replacement set as a formula, and the app's own working, step by step,
  with whole hands counted ("98,280 of 658,008"), ending on the result.
- **Simultaneous Equation Cannons, taught**: a table worked out from the deck's Extra Deck — for each total of cards in
  both hands and on the field, which Rank and which Fusion Level resolve and what the pair can then clear, and "No pair
  makes it." where none does — and one board walked through the method a step at a time (Back a step, Next step in the
  reader). **Small World**: every route to each card the guide names, worked out from the main deck.
- **The argument**: strengths and weaknesses as claims (how it works, the evidence, what follows), each card's choice with
  why that count and what one copy fewer or more changes, by the app's numbers.
- **The apparatus**: an abstract on a chapter's opener, what you should now be able to do (ticked in the reader), terms
  defined where they are first needed and gathered in a glossary at the back, figures and tables numbered by chapter with
  captions, notes for sources, and references by number that stay right when chapters move — each a link in the PDF, on
  the web page and in the reader.
- **A prose pass**: Ai may reword a written chapter for how it reads; the app keeps the rewrite only when every number,
  card, reference, quote and block is as it was.
- **The review, a chapter at a time**: what a run changed in the guide is listed chapter by chapter (new, reworded,
  rewritten with the sections it touched, removed), and Undo on one puts back that chapter alone — a chapter written
  meanwhile stays. Undo all does the same, chapter by chapter.
- **Running heads read whole**: a long chapter title is cut at its first clause or whole words, never mid-phrase
  ("Simultaneous Equation Cannons", not "Simultaneous Equation Cannons, from").
- **Ai plans an upgrade before it writes one**: for chapters written before these blocks, it lists what each would gain,
  found by title and block, every word kept, and shows the plan before writing.

## Changed: less empty space, on a desk most (kai's pick, board B)

- **The guide reads denser on screens**: on a desk the small labels ("In the lines", "Why it is here") stand in the margin
  beside their words, a card's picture is a column wide beside its words, card entries go two across, and a table's key
  stands side by side. On a wide window (1600 px and up on the web page; a wide reader in the app) tips, rulings and choke
  points stand in a margin beside the paragraph they belong to, and a formula's words beside it. On a phone the words use
  the whole width. Space is whole lines: one between blocks, two before a section, four before a chapter. On the sample
  guide the web page is 78 % of its height at 1920, 81 % at 1366 and 90 % on a phone. The PDF and the slides are unchanged.

## Needs these versions on every synced device

A guide with any of the new kinds needs **neue-v1.2.15 or later on the desktop and v1.4.92 or later on a phone or tablet**,
on every device it syncs to: those are the first that keep a kind of block they do not know. An older build would read the
whole book as nothing. A build older than those is never let write the new kinds.

## Stored data

Nothing new is stored but the new block kinds in `guides/<deck>.book.json`; no preference, schema or deck-file change.
