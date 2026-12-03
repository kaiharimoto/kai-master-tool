# The guide's format — what kai chose (2026-12-03)

The reader's guide (`GuideBook`, drawn by `BookPdf`, `BookHtml` and `BookReader`) is redrawn on one Swiss grid. kai's
test for it is the Heavy Swarm's: *can I read the guide and know how to win a regional*. The exploration that led here
(today's formats measured, four directions mocked with the same Labrynth content) is kai's artifact "Guide Format Grids".

## 1. kai's decisions

| | kai chose | Not |
|---|---|---|
| Direction | **A · Column**: one reading column, heads hanging left, boards on the page's own columns. **B's margin** (each block's number, its state — kept, draft, written by code — and kai's steer marks) is a mode of A, opened from the drafts chip once Heavy Swarm ships, and remembered. | B always, C, D |
| The PDF | **Phone-shaped, as now** — "that's how everyone will probably use it … this isn't a traditional book to be printed, it's optimized for web". Plus an export as **desktop slides**, a presentation-style format. | US Letter (the exploration's recommendation, refused) |
| What a shared PDF carries | **Kept chapters only**: no drafts, no progress chapter. | |
| Pictures | **Card art wherever possible.** A matchup is shown with its deck's art wherever it is named. **Every card, deck and term named in the words has a small mark beside it** for quick visual acquisition: a card its thumbnail, a deck its cover art, a term its own symbol. | C's notation glyphs, D's full-bleed boards |

From the exploration, still in: D's film strip (a line's boards side by side) on desktop and in the slides. Out: C's
notation board (kai wants card art), and everything Letter.

## 2. The grid

One structure, three shapes. A board row is five zones; with a column for the step it is six — so six columns on the
phone, twelve on the desk. Every leading is a multiple of the unit; three caption lines equal two body lines.

| | Phone scroll and the phone PDF | Desktop scroll | Slides (16:9) |
|---|---|---|---|
| Page | the window; the PDF keeps today's 400 × 866 pt | the window | 1280 × 720 pt |
| Columns | 6 | 12 | 12 |
| Gutter | 8 | 16 | 16 |
| Margins | 16 | 32 | 48 left and right, 40 top and bottom |
| Unit | 8 | 8 | 8 |
| Body | 16/24 | 16/24 | 24/32 |
| Caption, micro | 13/16, 11/16 | same | 16/24, 13/16 |
| Lead, section head | 20/24 | same | 32/40 |
| Chapter, display | 32/40, 56/56 | same | 48/56, 72/72 |
| Navigation | a sticky bar: the chapter, the drafts chip | a sticky rail, columns 1–3 | a running head and folio, `03 / 18` |

- **Type**: six sizes, weights 400, 500 and 700 (never 600), Inter for words, JetBrains Mono for numbers and labels,
  flush left, ragged right. Hierarchy from size, weight and position.
- **The phone PDF** is the phone scroll cut into pages: the same grid at 1 pt = 1 px, so what kai reads on the phone and
  what he shares look the same. Its measured faults go: a section no longer starts a page (chapters do), one left edge
  per role (heads, text, labels on the columns — not 20, 46, 50 and 106 pt), and one type scale.
- **The slides** are the desk's grid on a landscape page, one idea per slide: a chapter opener, a lesson, a line as a
  film strip of five boards (kai's pick over three larger ones), a matchup with its art, a table. Kept chapters only. Contents, links and bookmarks as
  the phone PDF has them.
- **Pictures are laid out at the width they are drawn**: at the phone's six columns on the phone (no 600 px drawing
  scaled to 58 %), on the columns at the desk. No text inside a picture under 11 px.
- **Cards** keep their shape (1 : 1.4583) and are a whole number of columns wide.
- **Boards**: column 1 the step and phase, columns 2–6 the five zones; the Extra Monster row only when a card is in it;
  what changed framed 3 px; a Set card is its art under the duel table's card back at half opacity (§3).
- **Numbers with a range** are a bar on a 0–100 axis with a tick at 50; an estimate is hatched with a dashed edge; every
  number names its source under it.
- **Tables**: caption size, 32 px rows, a heavy rule on top, hairlines between; on the phone a wide row stacks into two
  lines. Nothing scrolls sideways.
- **Anchors**: every chapter, section and block has an id (the block ids `GuideBook` already keeps).

## 3. Marks in the words

- **A card** named in the words gets its thumbnail beside the name: the card's chosen artwork, card-shaped, the height
  of a capital plus descenders (about 12 × 17 on a 24 line), set before the name.
- **A deck** (a matchup, a web's deck) gets its cover art the same size, drawn twice offset as a small stack so a deck
  never reads as a card. Wherever a matchup is named — a heading, a table row, a front-page card — its art is there.
- **A term** (a phase, a zone, an action such as Normal Summon or negate, a role such as starter, extender, hand trap,
  brick) gets its own symbol from a fixed glossary in `:core`, **ink only**: card art is the only colour allowed.
- **How often** (kai, 3 Dec, after the mockups): a card's thumbnail and a deck's art on **every** mention; a term's symbol
  on its **first mention in a paragraph** only (term symbols were 17 of 31 marks in a dense paragraph marked every time).
- **The glossary, as kai approved it** (16 terms, ink only unless said): *phases* — Main Phase, Battle Phase, End Phase,
  each a boxed letter (M, B, E), outlined on your turn and solid on theirs; *zones* — Hand (a fan of cards), Deck (two
  cards stacked), Graveyard (a card with a cross); *actions* — Normal Summon (an open triangle), Special Summon (a solid
  triangle), **Set (the duel table's card back, below)**, Search (an arrow down into a tray), Activate (a solid diamond),
  Negate (a struck circle); *roles* — Starter (a play triangle in a circle), Extender (a plus), Hand trap (a bolt), Brick
  (a brick wall). More may be added later; none may take a steer mark's shape where both are shown together.
- **A Set card is drawn with the duel table's card back** (kai: "more recognizable than the lines. I still want to know
  what card is set though so it should still be translucent"): kai's own back (`card_back.png`, `CardBackArt`) over the
  card's art at half opacity, as the Duel table draws a set card (1.0.93) — in boards, in film strips, and as the Set
  term's symbol. It replaces the hatching the mockups used. The back is card art, so its colour is allowed; it is
  embedded once per document like every picture.
- **Resolved when drawn, from what is already written.** A name in `[[…]]` is looked up in order card → deck → term; no
  new markup. Shipped builds strip `[[`, `]]` and `**` only, so a prefix such as `[[deck:…]]` would print raw on them.
- **Each picture is embedded once per document**: the HTML defines each card's art once and reuses it (today the sample
  embeds 27 pictures 102 times); the PDF draws each image as one object reused on every page.

## 4. What older builds must keep reading

- **No new block kinds in `guides/<deck>.book.json` in this release.** Shipped builds decode the book in one piece: a
  block type they do not know makes the whole book read as nothing, and `reader_guide` then starts from an empty book and
  writes it over the synced file. This release adds the tolerance instead: an unknown block kind is kept as its JSON and
  passed through unchanged, and a write never starts fresh over a book file that exists but cannot be read. New kinds
  may come a release later.
- **The Heavy Swarm's front page and progress chapter are views**, computed by the app from the stores when drawn, or
  built from the block kinds that exist (`Text`, `Table`, `Callout`, `Board`, `Odds`, …) — never stored as new kinds.
- The marks need nothing stored: they are resolved when drawn.

## 5. The build, a release slice at a time

1. **The grid**: `BookGrid` in `core/…/ai/report/book/` (columns, gutters, margins, unit, the type scale for phone, desk
   and slides; one test holds every size and leading to the unit), `Pen` reading it, the phone PDF on it (sections run
   on, chapters start a page), and the tolerant decoder of §4. `BookPdfTest` changes.
2. **The scroll**: `BookHtml` on the grid (sticky bar and rail, an id on every block, pictures at the phone's width,
   each picture once) and `BookReader` on it (the zoom factor goes).
3. **Marks**: cards, decks and terms in all three painters; matchup art; the glossary in core, tested.
4. **Slides**: the 16:9 export, offered beside the phone PDF in the export menu; both carry kept chapters only.
5. **B's margin**: a mode of A in `BookReader` and `BookHtml`, its data (block state, steer marks) filled by the Heavy
   Swarm. The last slice, after Heavy Swarm's drafts reach the reader.

It changes `:core` and Neue's shared code, so it ships on both tracks; with the Seminars and the Heavy Swarm if it is
green and reviewed when they are, else as the next patch.
