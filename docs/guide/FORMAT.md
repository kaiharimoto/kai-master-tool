# The guide's format — what kai chose (2026-12-03, second round)

The player's guide (`GuideBook`, drawn by `BookPdf`, `BookSlides`, `BookHtml` and `BookReader`) is drawn in **frame A,
Fields**: a Müller-Brockmann grid of columns and lines, three sizes of one family, black on white. Space and alignment
organise the page. Colour belongs to the cards and their saved group markers. kai's test is the Heavy Swarm's:
*can I read the guide and know how to win a regional*.

This replaces the first round's look (direction "Column": Inter with JetBrains Mono, six sizes up to 56, heavy rules,
bars on a 0–100 axis, framed changes, hatched estimates). What the first round built that is not a look stays: the
phone PDF and the slides, kept chapters only in exports, marks resolved when drawn, the tolerant decoder (§11).

**The pictures are the spec.** `docs/guide/frame-a/` holds the nine boards kai approved, drawn in Instrument Sans:
`01-cover`, `02-lesson`, `03-chapter`, `04-line`, `05-board`, `06-matchup` (each also `-grid`, with the grid shown),
`07-slide` (and `-grid`), `08-cards` (the three kinds of card picture) and `09-rules` (the rules in kai's words, and
what went). Where these words and a picture disagree, the picture wins. kai's canvas is "Guide layouts".

### Reading paths

Use the optional chapter field `part` for consecutive chapters with a shared heading in Contents.
Opening chapters can stand alone. Put the recurring decisions and their odds in **Fundamentals**.
Group exceptions and matchup questions under **Mastery** with short, searchable section titles.
The app and the interactive web guide can find words inside sections. A result jumps to its section.
Use stable chapter and section IDs when renaming or reordering. Omit `part` on an existing chapter to
preserve its heading. An explicit empty string clears it.

## 1. kai's decisions

| | kai chose |
|---|---|
| Look | **Frame A, Fields**, refined: the pages in `frame-a/` |
| Typeface | **Instrument Sans** (SIL OFL), Regular 400 and Medium 500 only. The family has no Light, so the guide reads in Regular. No monospace, no other family, never 600 or 700 |
| Sizes | **Three**: 12, 16 and 24. Nothing larger; the cards are the large things |
| Card pictures | **Three kinds** (§6): our banded thumbnail in a sentence; **the printed card itself on the field** ("so it's more recognizable"); the square art alone everywhere else |
| Term symbols | **Kept**: slice 3's glossary, on a term's first mention in a paragraph |
| A deck's cover | Its art alone at page size; the card back that stood behind it in round one is gone. In a sentence a deck keeps its stack mark (§6a) |
| Pendulum thumbnails | The art across the full width, the monster's colour above it and the spell's below |
| Slide boards | No row names on a slide's small boards |
| Matchups | **A decklist** (kai, 4 Dec, the first of three layouts): In and Out one card a line, the count in column 1 |
| Still from round one | The phone PDF (400 × 866) and the desktop slides; shared exports carry kept chapters only; card art wherever possible; a matchup named with its deck's art |
| The deck list | **Printed cards, every copy** (kai, 4 Dec, of the guide at labrynth.info: "the way the decklist is presented is as it should be in screenshots in app, although should definitely have it tastefully conform to our grid system layout so it doesn't give the user style whiplash"): as the app's Picture screenshot shows the deck, on the guide's grid (§9) |
| The desk | **A layout of its own** (kai, 4 Dec: "the layout is very tuned for mobile but not desktop … the layout should accommodate both"): the web page carries the phone's and the desk's (§2) |
| Getting around | kai, 4 Dec: "no way to jump between sections on mobile": the sticky head's chapter name opens the contents (§2) |

## 2. The grid

| | The phone: PDF page and scroll | Slides (16:9) |
|---|---|---|
| Page | 400 × 866 pt (1 pt = 1 px) | 1280 × 720 pt |
| Columns | 6 of 52, gutters 8, margins 24 (352 between them) | 10 of 104, gutters 16, margins 48 (1184 between them) |
| Lines | 29 lines of 24, from y 72 to 768 | 23 lines of 24, from y 96 to 648 |
| Fields | 4 lines with 1 between: fields start on lines 1, 6, 11, 16, 21, 26 | 7 lines with 1 between: lines 1, 9, 17 |
| Running head | on the line at y 24: chapter number (col 1), chapter name (cols 2–5), folio right (col 6) | on the line at y 48: chapter number (col 1), chapter name (cols 2–8), deck name right (cols 9–10) |
| Folio | in the head | on the line at y 672, right: `14 / 31` |

- **The scroll** (the HTML and the reader in the app) is a grid without a page end, its head sticking to the top. Since
  4 Dec (kai's words in §1) the web page carries layouts of the same flow and the window shows one; since 2026-12-08 its
  spacing is **kai's board B** (`docs/guide/spacing/`): A's density by block type, the small labels in the margin.
  - **The phone** (a window under 800 px): the phone's grid, the 352 column with 24 margins, and **the body one column**:
    words, a label over them, a section's title, a callout and a formula from column 1. A chapter's number still hangs in
    column 1 beside its title, and a numbered list (steps, a checklist, notes) keeps its numbers there. Under 400 px the
    whole page scales as one unit, so nothing scrolls sideways and a link stays on its words.
  - **The desk** (800 px and wider): `BookGrid.DESK`, the slides' six word columns — 6 of 104, gutters 16, 704 between
    margins of 48, the same three sizes and lines of 24. Words run from column 2 to 6 (584); **a small label over words
    ("In the lines", "Why it is here", "How to read it", "Step 2 of 6") hangs in column 1** beside their first line.
  - **The rail** (1232 px and wider): the slides' 1184 between margins of 48 — the contents in columns 1–3, the flow in
    columns 5–10. The rail lists the chapters, the current chapter's sections under it, the current chapter and section in
    Medium; set like the cover's contents, at these sizes, with no rule.
  - **The wide desk** (1600 px and wider, `BookGrid.WIDE`, `BookFlow.Scroll.WIDE`): the rail (256, then 64) beside the
    slides' ten columns, centred, so 1920 leaves 208 either side as board B drew it. The words keep columns 2–6; **the
    margin is columns 7–10** (464, `BookGrid.MARGIN`): a callout stands there beside the block after it — or before it — when
    that block is at least half its height, and a formula's words beside the formula. A run of callouts is its section's
    words and stays in the flow. Card entries, the deck and a table or lookup too wide for the words' columns lie across
    all ten.
  - **By block type, on every scroll**: square art is **one column** beside its words (a callout, a card entry, a card's
    theory, a matchup) — twice the phone's at a desk; card entries go two across at a desk; a lookup's key stands side by
    side, two columns a head. **Space is lines, not fields**: one line between blocks, two at a break within a section,
    two before a section, four before a chapter (`BookFlow.gapLines`).
  - **The contents over the page**: the sticky head's chapter name (12 Medium) is a button that opens the contents —
    chapters, each with its sections — over the page, paper and ink at these sizes, no boxes or rules. A tap jumps and
    closes; Esc or a tap off a line closes. Every jump lands below the head. With no script the page still reads, its
    contents on the cover.
  The reader in the app takes the same layouts by the room beside its rail: the wide desk's from 1280, the desk's from 800,
  else the phone's. **A page keeps its own spacing**: the PDF and the slides are laid out as before, fields and all.
- **Capitals and picture tops hang from lines**: a picture's top edge and the top of a capital sit on a line, so a
  picture and the words beside it start level. The offset is computed from the face's metrics — Instrument Sans: units
  per em 1000, typo ascender 970, descender 250, cap height 720, `USE_TYPO_METRICS` set — which puts a capital's top
  7.7 below the line box's top at 12/24, 6.2 at 16/24 and 7.4 at 24/32. `BookGrid.HALF_CAP` is Inter's and goes.
- **Space is whole lines.** None between a label and what it names; one line between items; two before the other
  player's turn; a section starts on the next field; nothing is spaced by eye.
- **A page ends where its content does.** A section whose title, opening and first item do not fit above the last line
  starts the next page; one that runs on repeats its title as a label on line 1 ("Arianna, one card, continued").
  Never shrink, never clip.

## 3. Type

| Size | Weight | For |
|---|---|---|
| 12 on a line of 24 (16 apart where a label wraps) | Medium | labels: what names a block, a column's head, a row's name, the proof's word (Computed, Estimate), New |
| 16/24 | Regular; Medium for the card that starts a step and an "If …:" | everything you read |
| 24/32, tracking −0.01 em | Regular | a page's subject, its one figure, a step's number, a chapter's number and title, a lesson's maxim |

- Flush left, ragged right; titles break into even lines (balanced). No bold, italic or capitals for emphasis: Medium is
  the only emphasis. 12 is always Medium.
- **Figures are tabular**: the shipped cuts have tabular figures as their default digits (§10), so numbers line up in
  every painter without a font feature. Compared numbers are right-aligned.
- Labels stand **above** what they name, a title and a figure included (a kicker): under a one-line 24/32 title a label
  would sit 7.5 below its baseline.
- **Use sentence case for headings and labels.** Keep the stored kind codes lowercase. Resolve their labels once in
  the book model for the reader, both HTML paths and print. A callout of kind `note` reads **Note**, `misplay` reads
  **Common misplay** and `choke` reads **Choke point**. A blank kind adds no label. Preserve custom wording, acronyms
  and printed card names. A numbered source note (`[[^ref]]`) keeps its number.

## 4. Edges

- Words start at **column 2**; beside a two-column picture or a figure in columns 1–2, at **column 3**.
- **Column 1** holds what names a block without being its words: a step's number, a lesson's number, a chapter's
  number, a contents entry's number, a board row's name, In and Out.
- A caption under a row of pictures starts where the pictures do (column 1).
- A count or percentage compared down a page stands right-aligned in column 6.

## 5. No lines

Nothing on a page is a rule, box, bar, frame, fill, tint or grey. Space separates and alignment groups. What a line once
did is now words: what changed on a board is **New** under the card; an estimate is the word **Estimate** under the
number; a range is written ("62–71%"); a table has no rules. The drawings show cards, their saved group outlines and
label tabs in the [deck overview](#deck-overview-and-groups), the term symbols (§7) and the engine graph's edges.

## 6. Cards: three kinds of picture

**(a) In a sentence — our thumbnail.** 12 × 17.5 on a 24 line (1 : 1.4583), set before the name with 4 after it,
3 below the baseline: the card's square art, a band in the frame's colour above it (0.20 of its width) and a deeper one
below (0.26), nothing at the sides. The frame colours are the card's own (Normal, Effect, Ritual, Fusion, Synchro, Xyz,
Link, Token, Spell, Trap). **A Pendulum's** wider art is scaled to the width and centred where the square would be, the
monster's colour above it and the Spell's below. **A deck** named in a sentence is its cover's thumbnail twice, offset,
as a small stack (16 × 19, round one's approved mark). **A mark never ends a line apart from the word after it.** Every
mention of a card or deck has its mark.

**(b) On the field — the printed card itself.** The card's full picture as printed (frame, name, text box), 813 : 1185,
in a board, a hand and **the deck list** (§9): one column wide (52 on the phone, 104 on the desk and the slides' words), and
on a slide's strip a fifth of the step's two columns less 4 between zones.
**A Set card** is the printed card with kai's card back (`card_back.png`, `CardBackArt`) faded in over it from 40 % to
75 % of its height, on a smoothstep (opacity 0, 0.156, 0.5, 0.844, 1 at 40, 48.75, 57.5, 66.25 and 75 %): the card
above, the back below. This replaces "the back at half opacity". Where a picture is drawn, its source is the card's
chosen artwork's own printed picture.

**(c) Anywhere else — the square art alone.** No frame, no bands: a cover, a lesson's card, a deck in the field, a
side plan, a matchup's deck. On the phone 2, 4 or 6 columns wide (112, 232, 352), so a square ends 8 above a line (the
gutter): a two-column square and its gap are one field and its gap. On a slide 2 to 4 columns (224, 344, 464), ending
16 above a line. A Pendulum's art is cropped to the square at its centre. Cards in a row are one size.

## 7. Term symbols — kept

Slice 3's glossary as built: sixteen terms, ink only, beside a term's **first mention in a paragraph**, never in a label
or a head. Set's symbol is the card back's thumbnail. A symbol keeps to the word after it like any mark. The phase
boxes on step heads, zone outlines and a frame round a new card stay off: they were separate choices, not symbols.

## 8. The pages (the picture in `frame-a/` is the authority)

Areas are (line, column, lines deep, columns wide) on §2's phone grid.

**Front page** (`01-cover`). Head: the book's `subtitle` as one label from column 1 (no chapter, no folio). The deck's
cover art (c) at (1, 1, 5, 2); beside it the label "A guide to the deck" (1, 3), the book's `title` at 24/32 (2, 3) and
its `bigIdea` at 16/24 from line 4, column 3. On line 11, **Key tagline** labels the guide's chosen figure or text.
The default is the chance to open a starter going first when the deck has a starters role. Other templates show starter
access through the first draw going second, Main Deck size, or custom text with an optional value. Choosing None omits
the tagline. Computed templates appear when the deck supplies their data. On the web page's desk layout the tagline stands
a line under the art, not on the next field: the art's square is taller than a field of nine, and the field after it
left ten empty lines. The contents end on line 28: number (Medium,
column 1), title (columns 2–5), page (column 6, right), one line each, kept chapters only; more than fit start a page of
their own after the cover.

**A chapter opens** (`03-chapter`). A new page; the head is its folio alone. Its two-digit number at 24/32 in column 1
and its title at 24/32 from column 2 on line 1; its `summary`, if any, at 16/24 from line 3. When the chapter holds
matchups (`Ledger` blocks), the opener lists them on the next field as **The field** (label in column 1, "Side" right in
column 6): each matchup a row of five lines — its deck's art (c) 2 columns, its name (Medium) at column 3, its side
counts ("+4 −4") right in column 6, its `plan` at column 3 on the lines below.

**A lesson** (`02-lesson`). Its ordinal in its chapter at 24/32 in column 1, its `maxim` at 24/32 from column 2. On the
next field its card's art (c) at (6, 1, 5, 2), and beside it at column 3 the lesson's `label` as a kicker over its
`number` at 24/32 ("74 → 90%"). The blocks that follow keep their order: odds as the counts block (below), a text with
the label "Why" at column 2.

**Odds**: the title as a label at column 2; each row its label and the thumbnails of its cards at column 2, its
percentage right in column 6; under the last row, right-aligned, its proof's word (Computed, or Estimate). No bars.

**A line** (`04-line`, `05-board`). The line's `name` at 24/32 from column 2, its `note` at 16/24 from line 3. Then each
step, one line apart (two before the other player's first step): its number at 24/32 in column 1, its phase as a label at
column 2, then the step at 16/24 — the card in Medium with its thumbnail, then the action; each `stoppedBy` as a
paragraph opening "If ⟨card⟩:" in Medium, then `ifStopped`. On the next field, "After step N" at 24/32 from column 2, then
the board: each row (Monsters, Spells & Traps; the Extra Monster row only when a card is in it) a field named in
column 1 (12 Medium, 16 apart when it wraps), the printed cards (b) in their zones on columns 2–6 — in the zones the line
knows, else from the centre zone outward — and **New** as a label under the card the last step put there, when known.
The board is `endBoard` and `endSet` (set cards fade, §6b).

**A matchup** (`06-matchup`, kai's pick of three on 4 Dec: "1", the decklist). The deck's art (c) at (1, 1, 5, 2);
beside it "vs" (1, 3), the matchup's name at 24/32 (2, 3), "Their choke" (4, 3) and `theirChoke` with its thumbnail
(5, 3). "Plan" (7, 2) over `plan` at 16/24 from column 2. Then **In** and **Out**, each a decklist: the word as a label at
column 2 with its signed total right in column 6 ("+4", "−4", U+2212), then one card a line from the next line — its
signed count in column 1 (16/24 Medium, "+3", "−2"), its thumbnail and name at column 2, one row per distinct card in
the order written. One line between In and Out. "Why" (label, column 2) over `why`, one line after the last row. No
square art for the sided cards. A side with no cards is left out; a matchup with neither has no In or Out. The page ends
where its content does: the next matchup starts on the next field when its head and plan fit, as any section does
(§2).

**The slide** (`07-slide`). A line, up to five steps a slide, each step two columns: its number at 24/32 on line 6, its
phase as a label on line 8, its board on lines 9–15 (five zones inside the two columns, 4 between, printed cards with
New under, no row names), its words at 16/24 on lines 17–23. The line's name at 24/32 in columns 1–4 and its note at
16/24 in columns 5–8 on line 1. A step whose words need more than seven lines moves to the next slide with the rest.

## 9. Everything else, derived

The blocks and pages not drawn in `frame-a/` — cells, engine, lanes, hands, checklist, table, the role cards, callout,
the contents rail, the slides that are not a line, the Heavy Swarm's front page and progress chapter, and the reader's
controls — keep **the content and the form slices 1–4 gave them**, moved onto this grid: three sizes, labels above,
words at column 2, nothing drawn but cards, marks and the engine's edges, and every card one of the three kinds (a hand
and a board row are cards in play: printed; a role card or a callout's card: art). In particular:

- **Margin art.** Any `text` block can show one card beside its existing paragraphs. The optional
  `representativeCard` string defaults to `""`. Use the exact printed name from the card library, without brackets,
  as in `"representativeCard":"Dark Magician"`. Keep paragraphs intact. No label or mention in the text is required.
  Leave it blank with an `imageAsset` photo or when nearby art already illustrates the point.
- **Tables**: the header as labels, rows on lines of 24, columns on grid columns, numbers right-aligned; no rules (the
  heavy rule and hairlines go). A row too wide for the phone still stacks, its words at column 2.
  In a `table` with three or more columns, optional `mobileCards` fills spare space beside selected phone rows.
  Each key matches the first cell's text exactly. Each value lists one to five printed card names in display order,
  without `[[ ]]`. For a row beginning with `Both magicians`, the field would be
  `"mobileCards":{"Both magicians":["Dark Magician","Dark Magician Girl"]}`.
  In an interactive five-card row, put the shared card first. On phones it appears at full height beside
  the four alternatives. A tap opens the card viewer. The extra prints do not add duplicate references.
  Update the key when editing the row label. Unmapped rows, two-column tables and desktop layouts stay unchanged.
- **Comparisons.** Set `"comparison":true` on a `table` with two columns to align two alternatives row by row
  and emphasise the final outcome. On a `cards` block with two entries, the same option puts both full prints
  side by side above their notes, even on phones. The option defaults to false. Other sizes keep their usual layout.
- **Slides that are not a line**: words in columns 1–6, a lesson's or matchup's art (c) in columns 7–10.
- **The reader's controls** (Show the answer, a tick, five or six cards, notes): words in 12 Medium, no boxes.
- **The deck list** (the cells, kai, 4 Dec — §1): each role a label at **column 1** (as "The field" names its rows) with its
  total right in the last column; under it every copy as a **printed card**, side by side across every column of the flow
  (six on the phone, 52 each, rows of four lines; six on the desk, 104 each, rows of seven lines: 152 and 16), copies of a
  card together in the role's order. Then the **Extra Deck** and the **Side Deck**, each labelled with its count, every
  card, when the deck is known as the page is drawn — passed to the painters as the main deck is, never stored in the
  book. A row of cards a piece, so a page breaks between rows. Cards keep their chosen artwork.
  A plain `{"type":"cells","layout":"fitted"}` uses the builder's live groups and fitted order in the app.
  Web and print keep the role rows when they match the deck and show the current list when roles fall behind.
  For a new deck chapter, use the [overview and groups](#deck-overview-and-groups) below.
- **A count of copies down a list** (a matchup's In and Out, and any list of cards with counts but the deck list): the
  count in column 1 in Medium ("3"), the card's thumbnail and name at column 2, one card a line — the contents' form. A
  block of them is named by a label at column 2, its total right in column 6.
- **The engine graph**: each node the card's square art **one column** wide (52; 104 on the desk), its short name as a
  12 Medium label under it — every line of it, a word too wide for its room broken with a hyphen, never "…", the row as
  tall as its names; the edges stay, and what each arrow does is said under the graph, a sentence an arrow at 16/24 from column 2
  ("Arianna adds Big Welcome Labrynth."), so the graph carries no labels on its edges; a row wider than six nodes wraps.
  The graph is the one place square art is narrower than two columns.
- **Lanes** (your turn, their turn): a line's steps with no board after them, two lines before the other player's first.
- **Hands** (sample and puzzle): cards in play, so printed (b), up to five on columns 2–6, a sixth on the next field.
  The verdict, or "What do you do with it?" for a puzzle, is a label at column 2 **above** the cards; the verdict's words,
  or the answer once shown, at 16/24 at column 2 under them.
- **The checklist**: each item numbered as the contents are (16/24 Medium in column 1), its words at column 2; in the
  reader a ticked item's number becomes the label "Done", and a tap on the item toggles it.
- **A callout**: its kind as a label at column 2 over its words; with a card, its square art 2 columns at column 1 and
  the label and words at column 3.
- **Role cards**: the art 2 columns at column 1, the name in Medium at column 3 with ×copies right in column 6, the note
  under the name at column 3 (the chapter opener's field row).
- **The cover's key tagline** uses a 24/32 value in columns 1–2 and its caption at column 3. A wider value sits above
  the caption. A text-only tagline begins at column 1. The “Computed” label belongs to figures calculated from the deck.
- **A matchup with no deck art**: their choke's square art in its place; with neither, the head's words start at
  column 2.

When a derivation is unclear, ask the coordinating session before building it.

**Never overlap, never clip** (4 Dec, after kai caught a line's note set over its wrapped name): whatever stands under
words that may wrap — a line's note, a chapter's summary, a field row's plan — stands one line under their real height,
and a field row ends on the next field, a line at least under its words. `BookLayoutLawTest` holds every drawing of the
sample and of a stress book, on the phone, the desk and the slides' words: no two runs of words overlap, nothing reaches
outside its piece.

### Deck overview and groups

Open **The deck** with one `cells` block. Both views include every copy in each available zone.

1. **Overview.** With `overview` set to `true`, cards assigned to saved builder groups use the builder's Fitted
   layout, coloured outlines and name tabs. The active group set supplies the labels, colours and order. A deck
   without assigned cards gets a flat overview, even if the guide has roles. The guide stores no second copy
   of the builder's groups or layout.
2. **Larger groups.** The guide's roles determine the explanatory rows. Keep cards flush within a group and
   leave space between groups. Each [caption](STYLE.md#deck-list-captions) follows its group's last row.

For example, a guide with two Main Deck roles might use this block.

```json
{
  "type": "cells",
  "layout": "fitted",
  "overview": true,
  "captions": {
    "Starters": "These are the Normal Summons that get me to a Trap.",
    "Follow-up": "I save these cards to rebuild if the first board gets cleared.",
    "Extra Deck": "These monsters turn spare bodies into removal.",
    "Side Deck": "Going second, I trade slower Traps for ways to break an established board."
  }
}
```

`overview` defaults to `false`. The `captions` object defaults to empty. Keys match role names exactly, with
`Extra Deck` and `Side Deck` for those zones. The larger rows use the guide's role order and live copies.
If the roles no longer cover the Main Deck, the reader shows one Main Deck row after the overview. Update
the roles and review the captions before publishing. Older builds may drop these optional fields
when saving a book.

## 10. The typeface in the app

- The files are `app/neue/src/commonMain/composeResources/font/guide_instrumentsans_regular.ttf` and
  `…_medium.ttf`, made by `tools/fonts/instrument_sans.py` from Google Fonts' variable file (its SHA-256 is pinned in
  the script; `--check` proves the committed files are a fresh build): static cuts at width 100, weights 400 and 500,
  tabular figures as the default digits, each with its own names (`InstrumentSans-Regular`, `InstrumentSans-Medium`).
  Licence: `docs/fonts/OFL-instrumentsans.txt` (no Reserved Font Name).
- `BookType` takes them: regular and medium, and the bold slot points at Medium (nothing in the guide draws 700). The
  PDF, the slides, the HTML and the reader all set the guide in this family; the rest of the app stays Inter.
- **Fallback, character by character, to Inter** for what the family lacks — in card text ●, and ½ — embedded in a PDF
  only when a document needs it; ・ (U+30FB) is written as ·. Since Neue UI's slice 2 (NEUE-UI §3.4) the cuts carry
  Inter's ☆ ★ Ω α (every character card names use that the family lacks) and ≈ ± ≥ ≤ themselves, borrowed by the script,
  because the app's screens have no fallback from one bundled family to another. A test holds that no string
  the sample book draws, and no card name in the test fixtures, maps to `.notdef`.
- If `MasterUiLawTest` refuses a family other than Inter in `neue/`, the guide's face is content, like a slide's: its
  exception names the book's painters alone.

## 11. What older builds must keep reading (unchanged from round one)

- **No new block kinds in `guides/<deck>.book.json` in this release.** An unknown block kind is kept as its JSON and
  passed through unchanged, and a write never starts fresh over a book file that exists but cannot be read.
- **The Heavy Swarm's front page and progress chapter are views**, computed when drawn, never stored as new kinds.
- The marks and every number on these pages are resolved when drawn: nothing new is stored.

## 12. The build: one release

Frame A ships as **one release on both tracks** (neue-v1.2.15 and v1.4.92), the first round's look replaced in
place: the fonts and `BookType`; `BookGrid` on §2 (margins 24, lines from 72 and 96, three sizes, capitals from the
face); the three kinds of card and the Set fade; the pages of §8 in the PDF, the scroll and the reader; the slides;
then §9. B's margin (round one's slice 5) waits for a release of its own.

Tests hold: every size and leading drawn is one of §3's; every word's left edge is a column's; no line, rectangle or
fill is drawn outside a card, a mark or the engine's edges (a recording of the sample book); no `.notdef`; the Set
fade's stops; old books still read (`OldDataTest`). The release notes fragment (`docs/releases/guide-format.md`) is
rewritten for this look, not appended to.

### Reading across chapters

In prose, use `[[#chapter-id]]` for a whole chapter or `[[#chapter-id/section-id]]` for a particular
topic. Copy the full ID from the guide. A section reference follows its current title through edits.
Keep the essential play in the paragraph. Link to the longer example or exception. Clicking a reference
previews the destination. Close returns to the same line, and **Continue here** moves the main reader.
The cover and Contents navigate directly.

Use sentence case for English headings and labels. Preserve names, abbreviations and printed card terms.
An optional `reader_theme` of `light` or `dark` on `set_front` sets this guide's reading surface.

## 13. Checking guide changes

Run the relevant suites from `app/`. Standard HTML uses `BookHtmlTest`. Custom HTML uses `GuideReadingHtmlTest`
and `GuideHomePageTest`. Check the shared drawings with `BookFrameATest`, `BookSpacingTest` and `BookLayoutLawTest`.
For the offline browser check, run `./gradlew :neue:jvmTest --tests '*GuideBrowserTest' --rerun -Pmastertool.android=true`
from `app/`. From the repository root run `NODE_PATH="$PWD/tools/lounge/node_modules" node tools/harness/guide.cjs`
with Playwright and Chromium installed as in the browser CI job. Review both widths under `shots/guide/`.

**The Rust app's page** is written and opened by `tools/guide/walk.sh`. It needs Rust, `pdftotext` and Playwright. The app
makes each page from the made-up guides in `fixtures/ui/reader/browser.json` and `guide.json`, as the page it is by itself and
as a home of its own, with the person's marks and without. `walk.js` opens every page from a file in each browser that is
here: Chromium, Firefox and WebKit, or those named after the command. It does so at 1440 and 1760 px wide, on a phone of
360 px upright and one on its side, light and dark, with motion reduced and not. It fails where:

- the page asks the network for anything, its policy refuses anything, or the console says anything;
- it scrolls sideways, words overlap, are cut or pass the edge, the writer's `[[…]]` or `**` are read, or a picture does not come;
- a row of the contents, a link or a mention does not go where it says, or a card opens as another;
- the contents, a passage, a card or a fold does not open and close by a press (a tap on the phone) or by a key;
- the cover's pulse moves with motion reduced, or goes on once the picture has come;
- the page printed in Chromium has lost a chapter's title, or its first or last words.

Before that it spoils a page in twenty-three ways and has to notice each (`walk.js --prove`), and in Chromium it asks
`guide.cjs` of the Rust app's pages too. A page is black on white whatever the system's scheme is, so in the dark it has to
be the same picture. With `GUIDE_KOTLIN=app/neue/build/guide-browser` each page is held to Kotlin's, byte for byte.
After a change to those made-up guides, run `GuideBrowserTest` with `NEUE_PARITY_WRITE=1` and commit `browser.json`.
`.github/workflows/guide-walk.yml` runs it in all three browsers when any of this changes on a `claude/**` branch.

1. Add a regression example to the renderer tests alongside each formatting fix. Use the same small book and local
   pictures for a standard and a [custom home](HOME.md). Include a `note` callout with a card, another without one,
   `[[Card Name]]` in prose and a card entry. These examples must work even in a book with no board or stepper.
2. Compare the native reader, **Open guide** and an offline HTML export at desktop and phone widths. Follow a
   contents link into a chapter. Check the expected sections and blocks, the visible **Note** label, the card next
   to its name, wrapping, spacing and the absence of page overflow. Check the affected print output as well.
3. Verify pictures **in the reading body**. Count placements separately from distinct sources. For SVG, follow each
   `<use>` to its definition. Check that the referenced pictures decode and display at a positive size. A cover,
   an unused image library or chapter counts alone cannot show that a reader sees the cards. With a picture missing,
   its name must still read correctly.
   For the deck list, compare the overview with **Fitted** in the builder. Verify the active set's group names,
   tab colours, outlines, order and unassigned cards. Check the flat fallback on a deck without assignments.
   Count copies in each zone separately in the overview and the larger rows. Check the last card and caption
   of each group. Recheck after a card, group or role changes.
4. Test [guide names](STYLE.md#guide-names) with a full card name, a registered short form and an archetype.
   Check that the longest whole phrase wins regardless of case, including curly and straight apostrophes. Leave
   unrelated substrings and ambiguous unregistered words alone. Where the viewer is available, check hover text,
   then move directly from the name into the preview. The preview must disappear immediately. Click or tap the
   name to open the persistent viewer, follow its mention links and return to the reading position.
   Check the index again after an unrelated edit, undo and export. Only public chapters belong in a public list of mentions.
5. For a site update, repeat the body checks on the live page. Compare like sections with the previous export and
   account for any lost pictures. Keep reader notes, highlights and private chapters out of the public page.
