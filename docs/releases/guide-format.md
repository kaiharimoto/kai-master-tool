# Release notes fragment — the reader's guide in frame A (`claude/guide-format`)

*Ships on both tracks as **neue-v1.2.15** (desktop) and **v1.4.92** (APK), after neue-v1.2.14 / v1.4.91; the coordinating
session folds it into that release's notes.* kai's choice is `docs/guide/FORMAT.md`: **frame A, Fields**, the nine boards in
`docs/guide/frame-a/`. It replaces the first round's look ("Column") in place, and changes `:core` and Neue's shared code, so
it ships on both tracks. B's margin waits for a release of its own.

## Changed: the reader's guide has a new look

- **One family, three sizes.** The guide is set in **Instrument Sans** (SIL OFL), Regular and Medium only, at 12, 16 and 24:
  12 Medium names things (labels, "Computed", "New"), 16/24 is what you read, 24/32 is a page's subject, its one figure, a
  step's number. No monospace and nothing heavier than Medium. Characters the family lacks (☆ ★ ● ≥ ½) are set in Inter,
  character by character, and Inter goes into a file only when it needs one.
- **A grid of columns and lines.** The phone page is still 400 × 866, 1 pt to 1 px, now six columns of 52 and 29 lines of 24
  from y 72. A capital's top hangs from a line, so a picture and the words beside it start level. Words start at column 2
  (at column 3 beside a picture); column 1 holds numbers, row names, In and Out; compared numbers stand right in column 6.
  Space is whole lines: one between items, two before the other player's turn, and a section starts on the next field.
- **Nothing drawn to organise a page.** The rules, bars, frames, boxes, hatching and greys are gone. What they did is now
  words: **New** under the card a step put on the board, **Computed** or **Estimate** under a number, a range written out,
  "Highlighted" and "Your note" for your own marks. The only things drawn are the cards, the term symbols and the engine
  graph's arrows.
- **Three kinds of card picture.**
  - In a sentence, a card's thumbnail is now its art between bands in its frame's colour (a Pendulum has both colours). A
    deck named in a sentence is still a small stack.
  - On the field, a board and a hand show **the printed card itself**, a column wide.
  - Everywhere else (the cover, a lesson, a matchup, a side plan) shows the card's square art, two, four or six columns wide.
- **A Set card fades into kai's card back** from 40 % to 75 % of its height, the card above and the back below. This replaces
  the back laid over it at half opacity.
- **The pages kai drew.**
  - **The front page:** the deck's art with its name and big idea, the chance to open a starter going first on line 11
    (when the deck has a starters role), and the contents ending on line 28.
  - **A chapter's opener**: its number, title and summary, and the field of its matchups.
  - **A lesson:** its maxim, then its card beside the number that proves it.
  - **Odds:** each row its cards' thumbnails and its percentage.
  - **A line:** each step its number, phase and words, an "If …:" for each card that stops it, then **After step N** and the
    board, Monsters and Spells & Traps.
  - **A matchup:** their deck's art, their name and their choke point; your plan; then the cards going In and coming
    Out as decklists, a card a line with its signed count ("+3", "−2"); and why.
  - Everything else keeps what it said and moves onto the same grid:
    - **Cells:** a list of cards with counts takes the contents' form, one card a line with its copies in column 1.
    - **Hands:** a hand's verdict, or "What do you do with it?", stands above its printed cards.
    - **Checklists:** an item's number is set like a contents line.
    - **Odds with one row:** set like the cover's figure.
    - The engine, tables, role cards and callouts follow the same rules.
  - The engine's verbs are now a sentence under the graph ("Arianna adds Big Welcome Labrynth."), so the graph needs no
    labels and fits a page.
  - A section that runs onto the next page says so on its first line ("Arianna, one card, continued").
- **The slides** (16 : 9, 1280 × 720) use the same three sizes on ten columns and 23 lines. A line is a strip of up to five
  steps, each two columns wide: its number, phase, board and words. Everything else is set in columns 1–6, with a lesson's
  or matchup's art in columns 7–10. The head on each slide names the chapter and the deck, and the folio (`14 / 31`) stands at
  the foot.
- **The HTML** is the phone's column without a page end: the same pieces as the PDF, drawn as SVG in the same family. At a
  desk the contents stand in a rail to the left.
- **The reader in the app** paints the same pieces at a point a dp, and its controls are words in 12 Medium with no boxes:
  - tap a step to see the board after it, the cards sliding to their places;
  - Back a step and Next step;
  - Show the answer on a puzzle hand;
  - Five cards and Six cards on the odds;
  - Highlight and Note.

## Size
- The APK and the desktop installers grow by about **140 KB**: Instrument Sans Regular and Medium
  (`guide_instrumentsans_{regular,medium}.ttf`), which only the guide uses. The rest of the app stays Inter.

## Stored data
- **No stored data changes.** `guides/<deck>.book.json`, the person's marks (`guides/<deck>.notes.json`), preferences and
  the schema are as they were. Every mark, thumbnail and number is worked out when the guide is drawn. Old books still read,
  and a block of a kind this build does not know is kept and written back unchanged (`OldDataTest`).
