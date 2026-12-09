# The guide as a textbook (design note, 2026-12-08)

kai, 2026-12-08: *"what players want to know is why its good, what its strengths and weaknesses are, and the theory behind
the card choices. they also want to know the detailed math and ratios of the cards so they can anticipate odds for hands.
also, the simultaneous equations cannon guide is not very intuitive and needs to be much more fleshed out. perhaps some
visual aids could help … this should be like a scientific paper or a textbook."*

The book's blocks today (`text`, `lesson`, `odds`, `cells`, `engine`, `line`, `lanes`, `board`, `ledger`, `hands`,
`checklist`, `table`, `cards`, `callout`) are a reference manual's kit: they say *what* to do. A textbook also argues
(a claim, how it works, the evidence, what follows), derives (the working, not only the answer), shows a method a step
at a time, and carries the apparatus that lets a long book be read out of order: abstracts, numbered figures and tables,
references that survive reordering, notes for sources, what you should now be able to do, a glossary.

This note is the plan; `FORMAT.md` and the boards in `frame-a/` stay the authority on the look. Where this note and a
board disagree, the board wins.

## 1. What does not change

- **Frame A.** Instrument Sans, three sizes (12 Medium, 16/24, 24/32), words from column 2, labels above what they
  name, space in whole lines, a section on the next field, nothing overlaps or leaves its piece. Every new block is laid
  out once in `BookFlow` and painted by every painter: the PDF, the slides, the HTML's phone and desk grids, the reader.
- **Anything drawn but words is inside `Ink.group`.** The groups today are `card`, `mark` and `edges`. This note adds
  two, and asks for them (§9, question 1):
  - **`figure`** — a chart's data marks: its bars, its dots, the line joining a series' dots, a range's whisker. No axis
    line, no tick, no gridline, no legend box, no fill behind anything: the values are written in words where they are
    read, and the grid itself is the axis (a value's height is measured from the line the chart stands on).
  - **`math`** — what a formula cannot set in type: a fraction's bar and a binomial's tall brackets.
  Both are content, as the engine graph's edges are content (§5 of FORMAT.md). Ink only: no grey, no colour.
- **Numbers carry their proof.** A number a block *computes* is the app's (`GuideFacts`), drawn with the proof's word
  Computed. A number a block is *handed* by the writer is judged by the evidence check like any number in words — a
  chart's data values included (today the check reads only a chapter's strings; it will read a chart's values as the
  percentages they are, §7).
- **Stored data outlives versions.**
  - New things are **new block kinds only**, never a new field on an existing kind or on a chapter: an older build that
    rewrites a book drops a field it does not know (`ignoreUnknownKeys`, the `deckPrint` precedent), but keeps a block
    it does not know whole (`BlockList`, `Block.Unknown`) — from **neue-v1.2.15 / v1.4.92** on. A build before those
    loses the whole book on an unknown kind; the orchestrator should confirm every device kai reads the book on is at or
    past them before the first chapter with a new kind is written.
  - An older build draws a new block as nothing. The furniture is designed so the book still reads without it (a caption
    is a block of its own after the figure, not a field of the figure).
  - Every new kind is added to `OldDataTest` as the JSON an older build must keep, and to `BookLayoutLawTest`'s stress
    book.
- **The person's notes are by block id.** New blocks get ids like any (`withIds`); a stepper's frames are
  `<id>/frame/<n>`, so a note on a frame survives as long as the stepper does. A rewrite that drops a block leaves its
  notes in `BookNotes.orphans`, as today.
- **Views are computed, never stored.** The glossary, the list of figures and every lookup's table are worked out when
  the book is drawn. Heavy Swarm's chapters and `SwarmBook`'s rules are untouched; an export still carries kept chapters
  only, and the site page never carries notes or `swarm-` chapters.

## 2. The new blocks at a glance

| Kind | The teaching problem | Its numbers |
|---|---|---|
| `chart` | A table of eleven percentages is not seen as a curve: where adding a copy stops paying, how a matchup field is spread | computed, or the writer's (checked) |
| `formula` | "The odds are 85%" teaches nothing; the reader cannot redo it for their own list | typeset from the writer's expression |
| `worked` | The step from formula to number is where readers are lost | computed, or the writer's (checked) |
| `matrix` | A decision with two inputs (their opener × your hand) read as prose is forgotten at the table | words |
| `lookup` | A card whose use is arithmetic on the board (Simultaneous Equation Cannons) needs a table you can scan, worked out from *your* Extra Deck | computed from the deck |
| `stepper` | A method is learnt by watching one board go through it, a frame at a time | computed, or the writer's frames |
| `claim` | "It is good" without how, evidence and consequence is an opinion | the evidence's, checked |
| `choice` | "Three Ash" without why three, not two | the app's ±1 copy odds |
| `abstract`, `objectives`, `term`, `caption`, `note` | A long book must be readable out of order | — |

## 3. The blocks

Each: its JSON (what Ai writes), the phone (6 × 52, words in 292 from column 2), the desk and the slides' words (6 × 104,
twice the phone), and what code checks. The slides set a block as the desk does, in columns 1–6.

### 3.1 `chart`

```json
{"type": "chart", "kind": "copies", "role": "Starters", "title": "At least one starter, by copies run"}
{"type": "chart", "kind": "distribution", "cards": ["Ash Blossom & Joyous Spring"], "title": "How many Ash you open"}
{"type": "chart", "kind": "bars", "title": "Match wins against the field", "unit": "%",
 "bars": [{"label": "Maliss", "value": 62, "low": 55, "high": 69}, {"label": "Yubel", "value": 48}]}
{"type": "chart", "kind": "line", "x": "Copies", "unit": "%",
 "series": [{"name": "Five cards", "points": [[1, 12.5], [2, 23.6]]}]}
```

- **Computed kinds** (`copies`, `distribution`, `hand`): the numbers are `GuideFacts`', from the deck as drawn.
  `copies` is the chance to open at least one of a role or of cards, against how many are run (the count ±3 by
  default, `from`/`to` to choose), five and six cards; `distribution` is the chance to open exactly 0, 1, 2 … of them;
  `hand` is the same chance by cards seen (5 to 10: going second, and each draw). Nothing in them is Ai's.
- **Written kinds** (`bars`, `line`): the writer's values, each judged by the evidence check as the percentage it is.
- **Phone**: a title as a label at column 2. *Columns* (copies, distribution): one category a grid column (six at most;
  more become rows), the bar from the column's left edge half a column wide, a second series beside it outlined,
  the value at 12 Medium above each bar on the 8-point grid, the category under its bar as a label; the series named
  in words under the chart with a small mark of its own (solid, outlined). *Rows* (`bars`): a row a line — the label at
  column 2 in words, the bar across columns 4–5 from its left edge, the value right in column 6; a range is a whisker
  through the bar's end. *Line*: dots at each value, joined by a 1.5-point line, the series' name written at its last
  dot. The proof's word (Computed, or the writer's source's word) right under the last line, as `odds` does.
- **Desk and slides**: the same, twice the size.
- **Checks**: a computed kind names a role the front has or cards the deck runs; a written kind's values are numbers
  0–100 with `unit: "%"` (or 0–1), every one proved; at most twelve bars, four series, twelve points a series.

### 3.2 `formula`

```json
{"type": "formula", "math": "P = 1 − frac(binom(28, 5), binom(40, 5))", "ref": "none-of", "words": "Every hand minus the hands with no starter."}
```

- **The expression language**, small on purpose: words and numbers as written; `frac(a, b)`; `binom(n, k)`;
  `sum(j = 1, 3, body)`; `sub(x, i)`; `-` between spaces is −, `*` is ×, `>=` ≥, `<=` ≤, `~=` ≈. No general TeX. Letters
  are set upright (the family has no italic, and frame A sets none).
- **Phone**: from column 2, on an 8-point sub-grid of the lines, so every capital still hangs from the grid: a term at
  16/24; a fraction's numerator above its bar and the denominator below, a line each; a binomial its two numbers
  stacked between tall brackets; a sum's sign at 24 with its limits at 12 Medium above and below. A formula with `ref`
  is numbered "(4.2)" right in column 6. A formula too wide breaks before its top-level signs (=, +, −, ≈), each row
  starting with its sign, aligned under the first "="; one whose piece between two signs is still too wide is set as
  words on one line ("C(28, 5)/C(40, 5)") — never clipped, never shrunk.
- **Checks**: the expression parses (refused with the column of the fault); its numbers are judged like words.

### 3.3 `worked`

```json
{"type": "worked", "compute": "at-least-one", "role": "Starters", "hand": 5}
{"type": "worked", "compute": "both", "roles": ["Starters", "Extenders"], "hand": 5}
{"type": "worked", "title": "Two Fuwalos or one", "steps": [{"math": "…", "words": "…"}], "result": {"value": "41%", "words": "…"}}
```

- **Computed** (`at-least-one`, `exactly`, `at-least` with `k`, `none`, `both`): the app writes the whole derivation —
  the deck and the count, the hands with none (`binom`), all hands, the share, its complement — every number exact,
  from `GuideFacts` (counts as whole numbers, so "98,280 of 658,008" is shown, not only 14.9 %).
- **Written**: the writer's steps, each a line of working (a `formula`) and a line of words; numbers checked.
- **Phone**: "Worked example" (or its title) as a label at column 2; each step its number in column 1 (16/24 Medium, as
  the checklist), its working from column 2, its words under it at 16/24. **The result is not a box** (frame A): it is
  the cover's figure form — the value at 24/32 in columns 1–2, its words at column 3, its proof's word under them —
  on the next field, so it stands apart by space alone.
- **Checks**: a computed kind's role or cards exist; a written one has at least two steps and a result, and every
  number is proved.

### 3.4 `matrix`

```json
{"type": "matrix", "title": "What to open into", "rows": {"label": "Their deck", "heads": ["Maliss", "Yubel"]},
 "cols": {"label": "You hold", "heads": ["A hand trap", "No hand trap"]},
 "cells": [["Lead with [[Arianna the Labrynth Servant]]", "Set three and pass"], ["…", "…"]]}
```

- A decision of two inputs, read across and down. **Phone**: the columns' label at the first cell's column, their heads
  as labels above the cells; each row's head in Medium at column 1 (spanning to the first cell), its cells at 16/24 on
  the grid's columns, numbers right-aligned. Cells share the columns the table's way (`BookFlow.spans`); a matrix too
  wide for the phone stacks a row at a time — its head, then "column: cell" lines — as a table does.
- **Checks**: rows × columns cells exactly; at most six columns; cards named are cards.

### 3.5 `lookup` — a table worked out from the deck

```json
{"type": "lookup", "of": "cannons", "from": 6, "to": 20}
```

- **The general shape**: a named computation in `Lookups` (core, tested) turns the deck — its main and Extra Deck and
  each card's frame, Level, Rank, Type, Attribute, ATK and DEF, handed in by the painter as the Extra and Side Decks are
  today, never stored — into a `Matrix` (row heads, column heads, cells of a word or two) and a key (the cards behind
  each head). It is drawn as `matrix` is, followed by its key as the counted list (`BookFlow.counted`). A deck the
  painter does not know draws one line instead: "Worked out from the deck: open the guide with the deck to see it."
- **`cannons`, Simultaneous Equation Cannons** (its text read from the app's card data, YGOPRODeck, 2026-12-08: *banish
  1 Fusion Monster and 2 Xyz Monsters with the same Rank from your Extra Deck, whose combined Level and Ranks equal the
  total number of cards in both players' hands and on the field*; then you can return 1 Xyz and 1 Fusion of your
  banished monsters whose Level and Rank add to the Level or Rank of a face-up monster your opponent controls, and
  banish all cards they control).
  - Rows: the total N, from the smallest the Extra Deck can make to the largest (a row with nothing in it takes one
    line, a row with pairs two). Columns: each Rank the Extra Deck holds two Xyz Monsters of, five to a table. A cell: the Fusion Level F with F + 2R = N, when a Fusion of that Level is there — and under it,
    as a label, the board it can then clear: "clears 7", since F + R = N − R.
  - The key: each Rank with its Xyz Monsters, each Level with its Fusions.
  - The method in one sentence, which the stepper teaches and the `worked` block proves: **with N cards counted and
    their monster at Level or Rank T, banish Rank N − T and Level 2T − N** — the two equations solved.
- **`small-world`** (Small World, its text read from the card data the same day: reveal a monster in the hand, choose one
  in the Deck sharing exactly one of Type, Attribute, Level, ATK or DEF, add one sharing exactly one with that): `{"type":
  "lookup", "of": "small-world", "cards": ["…"]}` lists, for each card to find, every card you can reveal and the Deck's
  card it goes through, worked out from the main deck as drawn, copies counted (a card revealed and found needs two).
  Drawn as words — "To find" over the card, a route a line — since its heads are card names, not numbers.
- **Checks**: `of` names a lookup the app has; the parameters are in range.

### 3.6 `stepper` — one board through a method

```json
{"type": "stepper", "of": "cannons", "position": {
  "you": {"hand": 2, "monsters": ["Lady Labrynth of the Silver Castle"], "spells": ["Simultaneous Equation Cannons"]},
  "them": {"hand": 4, "monsters": [{"card": "Fiendsmith's Requiem", "level": 0}, {"card": "Fiendsmith's Sequence"}], "spells": ["…"]}}}
{"type": "stepper", "title": "…", "frames": [{"words": "…", "you": {…}, "them": {…}, "lit": ["…"]}]}
```

- **Computed** (`of`, a lookup's method): the app makes the frames from one position — the board; the count, zone by
  zone, to N; the row N of the lookup; the pair chosen (`R = N − T`, `F = 2T − N` for their monster at T, else the
  first that fits); the three cards banished; the two returned and their field cleared. Every number the app's.
- **Written** (`frames`): the writer's frames, each a board (both sides: hand as a count, Monster Zones and the
  Spell & Trap Zones as printed cards) and its words; `lit` names the cards a frame is about.
- **Phone**: "Step 1 of 6" as a label, the frame's words at 16/24, its working as formulas, the cards it shows apart
  (New under each), then the board in two pieces a page or slide may break between — their hand, Spell & Trap row and
  monsters; your monsters, Spell & Trap row and hand — each row a field named in column 1 as `board` names its rows; a
  hand is its count in words beside its side's name. A frame whose board did not change shows its words only. **In the reader** one frame
  at a time with Back a step / Next step, its cards sliding (`FramesPlayer`'s way). **In the PDF and the HTML** every
  frame in order, so the page reads with no script and on paper.
- **Checks**: frames ≤ 12; cards are cards; a computed stepper's position counts to an N its lookup has a row for, or
  the chapter is refused with what the deck can make.

### 3.7 `claim` — strengths, weaknesses and the thesis

```json
{"type": "claim", "kind": "strength", "claim": "It wins the long game.",
 "mechanism": "[[Lady Labrynth of the Silver Castle]] sets a trap every turn from the Deck …",
 "evidence": "Going second it still answers two plays a turn in 61% of hands ([[#fig-traps]]).",
 "consequence": "Trade one for one early; the last trap is yours."}
```

- **Phone**: the kind as a label at column 2 (Thesis, Strength, Weakness), the claim at 24/32 from column 2, then three
  labelled paragraphs: **How** (the mechanism), **Evidence**, **What follows**.
- **Checks** (§7): each part present; the mechanism names a card, a term or a figure — something concrete; the evidence
  carries a proved number, a reference to a figure, table or line, or a note with its source; the parts are not the same
  sentence said again.

### 3.8 `choice` — the theory of a card and its count

```json
{"type": "choice", "card": "Ash Blossom & Joyous Spring", "copies": 3,
 "why": "It stops the search most decks open with …", "count": "Three, because one fewer costs …",
 "instead": ["Droll & Lock Bird"]}
```

- **Phone**: the role card's form — the card's art two columns at column 1, its name in Medium at column 3 with ×3
  right — then **Why it is here**, **Why three**, and under them the app's own line: "With 3: 33% to open one · with 2:
  23% · with 4: 42%" (Computed, `GuideFacts.sensitivity`). **Considered** lists `instead` as thumbnails and names.
- **Checks**: the card is in the deck and `copies` is what the deck runs (when the deck is known); `why` and `count`
  present and different; the outline lists main-deck cards no `choice` explains yet (a list, never a refusal).

### 3.9 The apparatus

| Kind | JSON | Drawn |
|---|---|---|
| `abstract` | `{"type": "abstract", "text": "…"}` | As the first block of a chapter's first section, on the opener under the summary: "In this chapter" as a label at column 2, the words at 16/24. Elsewhere, where written. |
| `objectives` | `{"type": "objectives", "items": ["Work out the odds of …"]}` | "You should now be able to" as a label, each item numbered as the checklist's; at a chapter's end. In the reader each can be ticked (`Mark.ticks`, as the checklist). |
| `term` | `{"type": "term", "term": "Rank", "definition": "…", "also": ["Ranks"]}` | Where written: "Term" as a label, the term in Medium, its definition at 16/24. Gathered in the glossary at the back. |
| `caption` | `{"type": "caption", "ref": "fig-traps", "text": "…"}` | Under the block before it: "Figure 4.2" (or "Table 4.2" for a table, matrix or lookup) as a label at column 2, the words at 16/24. |
| `note` | `{"type": "note", "ref": "qa-1", "text": "…", "source": "…"}` | Gathered at the end of its section under "Notes": the number in column 1 (16/24 Medium), the words at column 2, the source under them. |

- **References** in words: `[[#ref]]` is a caption's figure or table ("Figure 4.2"), a formula's equation ("(4.1)"), or
  a chapter by id ("Chapter 4"); `[[^ref]]` is a note's number, set at 12 Medium hanging from the line, after the word
  it follows. Numbers are worked out when the book is drawn, by order, so they survive any reordering. In the PDF a
  reference is a link (`PdfDocument.link`), in the HTML an anchor, in the reader a tap that goes there. Shipped builds
  show `#ref` as words (they strip `[[` and `]]`); the writer is told so.
- **The glossary** at the back, a view (never a chapter), once the book defines a term of its own — a book written before
  prints as it did: the book's `term`s and every one of `BookGlossary`'s sixteen its words use (with its symbol and a
  definition in our own words, never Konami's), in the alphabet's order. A defined term's first use in each chapter's
  words is set in Medium, frame A's one emphasis. A contents line after the chapters goes to it; laid out with the rest,
  so the contents and the page numbers still come from laying out twice.
- **Numbering**: per chapter, in order: figures (`chart`, `lookup`'s picture, `stepper`, `board`, `line`, `engine`,
  `hands` — those a `caption` follows), tables (`table`, `matrix`, `lookup`), equations (a `formula` with `ref`), notes.
  An uncaptioned block is not numbered.

## 4. The textbook's chapters (the brief the writer gets)

1. **The deck on one page** — the thesis (`claim` kind thesis), the abstract, the starter odds, the deck list.
2. **Why it is good** — each strength a `claim`, with its mechanism, evidence and consequence.
3. **Where it is weak** — each weakness the same way, and what the deck does about it.
4. **How it works** — the engine and the plan, as today.
5. **The card choices** — every main-deck card a `choice`: why it is here, why that count, what was considered; the
   flex slots; a `chart` of `copies` for the cards whose count is a real decision.
6. **The mathematics of the deck** — from zero: drawing without replacement (`formula`, `worked` at-least-one), the
   chance of two things at once (`worked` both), exactly and at least k (`chart` distribution), going second and each
   draw (`chart` hand), bricks, and what one copy more or fewer changes. Every number the app's.
7. **A method card, taught** (Simultaneous Equation Cannons where the deck plays it) — the card's text in plain words,
   the equations (`formula`), the lookup from this Extra Deck, a `stepper` through a real board, a `worked` example of
   solving for the pair, the mistakes (`callout` misplay), and `objectives`.
8. **Lines**, **Where it breaks**, **Going second**, **Matchups**, **Hands**, **Rulings** — as today, each chapter opening
   with its `abstract` and ending with its `objectives`, its figures captioned and referred to by number.

## 5. `GuideFacts`, grown (core, every function exact and tested against `HandOdds`)

- `exactly(k, copies, deck, hand)`, `atLeast(k, …)`, `distribution(copies, deck, hand)` — the hypergeometric, its
  counts kept as whole numbers (`Counted`: favourable and total hands) beside the share.
- `both(a, b, deck, hand)` — at least one of each of two disjoint groups, by inclusion and exclusion; `all(needs, deck,
  hand)` for up to four groups each needing at least k.
- `sensitivity(copies, deck, hand)` — the chance at copies − 1, copies, copies + 1, the deck's size held.
- `byHand(copies, deck, from = 5, to = 10)` — by cards seen.
- `bricks(…)` — no starter, and no starter nor extender.
- `worked(kind, …)` — the derivation's steps, as the `worked` block draws them.
- `reader_guide facts` lists them for every role (five and six cards, at least one and at least two, ±1 copy), so a
  number Ai quotes in words is one the evidence check finds.
- `Lookups.cannons(extra, stats)` and its solver `cannonsPair(n, t)`; tested on made-up Extra Decks.

## 6. The writer

- **The skill** (`write-guide`) gains the brief of §4, the new blocks' fields, the reference syntax, and the rule that a
  chapter opens with an `abstract` and ends with `objectives`. The tool's description lists the new kinds. The
  `claude/ai-lab` session treats the skill and prompt as variants: every change here is reported to the orchestrator
  with its diff, so the lab's variants are rebased on it.
- **`BookWriter` refuses a thin chapter, never a short one** (§7). No length minimums anywhere: a short chapter that
  argues is kept; a long one that asserts is not.
- **Upgrading older chapters is planned first** (`reader_guide` plan_upgrade, `BookUpgrade`, 2026-12-08). It finds the
  chapters by title (or id), never by position, and lists by section and block id what the textbook's blocks would add —
  a table of cards and counts as `choice`s, a strengths table or a "Weakness:" paragraph as `claim`s, an `odds` row as a
  `chart` and a `worked` sum, a Cannons table beside the computed `lookup`, the missing `abstract`, `formula`, `stepper`
  and `objectives` — and what each would need that nobody has written yet. It writes nothing. The plan is additive: every
  block and every word stays where it is, and a new block sits beside the words it draws from (`BookUpgradeTest`).
- **The prose pass and the review** (`BookProse`, `BookReview`): a pass rewrites one chapter's words, the review keeps or
  undoes a chapter at a time, and the style it writes to is Ai's one (`BookStyle` → `WritingStyle`; `STYLE.md`).

## 7. What code checks (BookWriter and the number check)

Refused, with what to fix:
- a `claim` missing a part; a mechanism with no card, term or reference in it; evidence with no proved number,
  reference or note; two parts that are the same sentence (most of their words shared);
- a `choice` with no `why` or no `count`, or `count` that repeats `why`; `copies` not what the deck runs;
- the same sentence twice in a chapter (padding by repetition) — a repetition the chapter being rewritten or added to
  already held passes again, never one more copy of it (IMPROVEMENTS #73);
- a reference to a figure, table, equation, note or chapter that does not exist;
- a `formula` that does not parse;
- a written `chart` or `worked` number with no proof — the number check reads a chart's values as percentages, not only
  a chapter's strings (today a JSON number would slip past it);
- a `stepper` or `lookup` the deck cannot make.

Listed, never refused (the outline says them): main-deck cards no `choice` explains; terms used but never defined; a
chapter with no `abstract` or no `objectives`.

## 8. Order of work, tests

1. This note and sample pages (rendered by the PDF writer from the sample book and a made-up Extra Deck: the repository
   is public): `textbook/sample-1-maths.png` (formulas and a worked example), `sample-2-charts.png` (the computed charts
   and a written one), `sample-3-cannons.png` (the Cannons table and the stepper's first frames), `sample-4-argument.png`
   (a thesis and a weakness argued, a note, a term, a card choice with its odds, objectives, the glossary).
   `BookSample.textbook` is the book they are drawn from; its cards show grey where the tests have no art.
   After the corrections of 2026-12-08: `sample-5-maths-formula.png` (equation (11.1) numbered because the next line
   refers to it, the one after unnumbered), `sample-6-maths-worked.png`, `sample-7-cannons-table.png` (every even total
   "No pair makes it." — the made-up Fusions are all odd Levels), `sample-8-cannons-step.png` (step 3 cites (12.1)),
   `sample-9-small-world.png` (worked out from the sample deck's printed monsters: one route each way, through the only
   monster that is not a DARK Fiend), and `sample-10-links-desk.png` (the web page on the desk; "Table 10.1" in the
   paragraph is an anchor over the words, landing on the table).
2. `chart` (`figure` group), its tests, the stress book.
3. `formula`, `worked`, `GuideFacts` (tests against `HandOdds`).
4. `matrix`, `lookup` (`cannons`), `stepper`; the reader's Back and Next.
5. `abstract`, `objectives`, `term`, `caption`, `note`, references, the glossary view.
6. The skill, the tool, `BookWriter`'s checks.

Each slice: `BookLayoutLawTest`'s stress book gains its blocks (no overlap, nothing outside its piece, on the phone, the
desk and the slides' words); `BookFrameATest` admits `figure` and `math` and holds the sizes, the columns and the 8-point
hang for them; `OldDataTest` gains the new kinds' JSON; `BookWriterTest` the refusals. CI green on every job,
`android-smoke` too.

## 8½. Where it stands (2026-12-08)

Built on `claude/guide-textbook`, every kind above, in `BookFlow` once and so in the PDF, the slides, both grids of the
web page and the reader (the reader's stepper one frame at a time, Back a step / Next step):

- `GuideFacts`: `choose`, `exactly`, `atLeast`, `none`, `distribution`, `both`, `all`, `sensitivity`, `byHand`,
  `worked` — each tested against `HandOdds` (`GuideFactsTest`).
- `BookMath` (the formula language), `BookCharts`, `Lookups` (`cannons`, its frames), `BookRefs` (numbers, references,
  first uses), the glossary view and its contents line; `BookMarks.stats` (the app hands each card's frame, Level or Rank
  and stats to the painters, `AiDocs.stats`).
- `BookWriter`: every kind's checks, the claim and choice checks, repeated sentences, dangling references, the textbook's
  numbers in `facts`, and `numberTexts` (the number check reads a written chart's values).
- The write-guide skill is the brief of §4 and §6; `reader_guide`'s description lists the new kinds.
- Tests: `BookTextbookTest`, `BookFrameATest` and `BookLayoutLawTest` on `BookSample.textbook` (every new kind, on the
  phone, the desk and the slides' words), `BookWriterTest`, `OldDataTest`.

Since: the prose pass (`reader_guide` revise_prose, `BookProse`: words only, every number, card, reference, quote, id and
non-prose field held by code; `BookProseTest`), and `small-world`. Ticks on objectives are in the reader. A reference is a link
everywhere (the PDF to the page its block landed on, the page to the block's anchor, the reader to its row; a note's number
to its section's notes). A defined term's first use in each chapter is set in Medium and links
to its glossary entry. Not yet: style measures on the pass (they come with `claude/ai-lab`'s `WritingStyle` once it is on `main`).

## 9. Questions for kai (through the orchestrator)

1. **Data marks and the fraction bar.** Rule 3 of `09-rules` is "nothing draws a line". A chart's bars and dots and a
   formula's bar are proposed as content, the engine's edges' exception, in ink and inside `figure` and `math`. If kai
   says no, charts fall back to dots only (no bars, no joining line) and fractions to "a / b" on one line.
2. **First use of a defined term in Medium.** Medium is frame A's one emphasis; a glossary link needs a sign. The other
   choice is no sign at all (a link you only find by tapping).
3. **Equation numbers.** "(4.1)" right in column 6, as compared numbers stand. Or none, and references to equations by
   words only.
