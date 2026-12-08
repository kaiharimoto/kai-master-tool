# The guide's spacing: kai picked board B

kai, 2026-12-08: "the guide has so much wasted space in desktop mode, let's figure out the best way to treat spacing for
both mobile and desktop". kai picked **board B** (A's density by block type, the small labels in the margin) at 16:20Z and
left two things to the lead, who decided them: on a phone the body is one column, and the outer margins are as board B
draws them at 1920. It is built on `claude/guide-textbook`; `docs/guide/FORMAT.md` §2 holds the rules.

## What was built, measured

The boards in `built/` set today's page beside the built one, both the real `BookHtml` page of the public sample, shot in
Chromium by `tools/shoot-built.js` and laid side by side by `tools/boards-built.py`; every number is in `built/measures.json`.
Height in px, then characters a line of the body:

| Stretch | Width | Today | Built | Board (B, or A where B falls back) |
|---|---|---|---|---|
| Prose with callouts | 1920 | 1,464 · 68 | 744 (51 %) · 68 | 672 |
| Prose with callouts | 1366 | 1,464 · 68 | 984 (67 %) · 71 | 868 |
| Prose with callouts | 400 | 1,344 · 33 | 1,176 (88 %) · 39 | 1,144 |
| Card by card | 1920 | 2,496 · 44 | 816 (33 %) · 74 | 721 |
| Card by card | 1366 | 2,496 · 44 | 816 (33 %) · 46 | 721 |
| Card by card | 400 | 1,416 · 32 | 960 (68 %) · 36 | 1,036 |
| Maths | 1920 | 1,800 · 77 | 1,368 (76 %) · 63 | 1,360 |
| Maths | 1366 | 1,800 · 77 | 1,464 (81 %) · 76 | 1,456 |
| Maths | 400 | 2,184 · 38 | 1,920 (88 %) · 45 | 1,960 |

**The whole page**, measured: 36,360 → 28,416 px at 1920 (78 %), 36,360 → 29,304 at 1366 (81 %), 36,384 → 32,808 at 400
(90 %). The estimate below (53 % at a desk) took the three stretches as the whole book, and they are its densest: the rest
is boards, steppers, charts and lessons, which the boards never drew and the build leaves as frame A sets them (in lines,
the desk's chapters went 266 → 141 for How it works and 62 → 45 for Where it breaks, but 194 → 175 for the Cannons and
226 → 209 for the mathematics; `BookSpacingTest` writes them to `build/report-samples/spacing.txt`).

Where the built page differs from the board: every word starts on a column (frame A's law), so a card's art is a column's
square (104 at a desk, 52 on the phone) and its words start at the next column, where the board drew 64 × 93 art with the
words 16 after it; a callout with nothing as tall beside it stays in the words' column; and the margin holds callouts and a
formula's words but no thumbnails of the cards a paragraph names (the board's B had them in its code but never showed one).
The rail at 1366 is the one today has; board A drew a wider field there.

## The boards kai chose from

Each board puts one stretch of the sample book (the public `BookSample` textbook with its made-up deck, never kai's) at one
window width three ways: **Today** (the real web page `BookHtml` writes, shot in Chromium), **A** and **B** (HTML mocks of
the two directions, written by `tools/gen.py` from the same book). Frame A's rules hold in both: Instrument Sans in three
sizes (label 12 Medium/24, body 16/24, big 24/32), no boxes or rules, every gap a whole line of 24. Card art is a grey
stand-in in the mocks, and a card named in the words is a grey tile instead of today's action glyph.

| Stretch | 1920 | 1366 | 400 (phone) |
|---|---|---|---|
| Prose with callouts (*Where it breaks*) | `prose-1920.png` | `prose-1366.png` | `prose-400.png` |
| Card by card (*How it works*: Starters, Engine) | `cards-1920.png` | `cards-1366.png` | `cards-400.png` |
| Maths with formulas and a table (*Cannons*: Two sums, The table) | `maths-1920.png` | `maths-1366.png` | `maths-400.png` |

## The two directions

**A · density by block type.** Each kind of block takes the width its content reads best at:

- prose and callouts keep a readable measure (600 px, about 74 characters a line);
- card entries go two across on the desk, the art sized to its text (64 × 93 instead of today's square two columns wide,
  224 px on the desk);
- tables, figures, formulas and the lookup's key may span the whole field (the key's groups four across);
- the vertical scale is whole lines: **1 between blocks, 2 before a section, 4 before a chapter**;
- on the phone only headings hang in the number column; the body takes the whole width.

**B · A with marginalia.** On the desk from 1500 px, three columns: contents, text, margin. Tip / Ruling / Common misplay /
Choke point callouts, small art of the cards a paragraph names, and a formula's words sit in the margin beside their
paragraph. Under 1500 px it falls back into A's flow; the phone is A's.

## What the boards measure

Height of the stretch in px (its share of today's), and the median characters a line of its body text reads (lines of 30
characters or more). Every number is from `measures.json`, written by `tools/shoot.js`.

| Stretch | Width | Today | A | B |
|---|---|---|---|---|
| Prose | 1920 | 1,464 · 68 | 868 (59 %) · 74 | 672 (46 %) · 70 |
| Prose | 1366 | 1,464 · 68 | 868 (59 %) · 74 | as A |
| Prose | 400 | 1,344 · 33 | 1,144 (85 %) · 41 | as A |
| Cards | 1920 | 2,496 · 44 | 721 (29 %) · 49 | 721 (29 %) · 49 |
| Cards | 1366 | 2,496 · 44 | 721 (29 %) · 41 | as A |
| Cards | 400 | 1,416 · 32 | 1,036 (73 %) · 37 | as A |
| Maths | 1920 | 1,800 · 77 | 1,456 (81 %) · 84 | 1,360 (76 %) · 62 |
| Maths | 1366 | 1,800 · 77 | 1,456 (81 %) · 84 | as A |
| Maths | 400 | 2,184 · 38 | 1,960 (90 %) · 46 | as A |

**The whole page** today is 36,360 px tall at 1920 and 1366 and 36,384 px at 400. The mocks draw only these three stretches,
so the whole page under A or B is **an estimate, not a measurement**: today's page times the three stretches' combined
share.

| Width | Today (measured) | A (estimate) | B (estimate) |
|---|---|---|---|
| 1920 | 36,360 | ≈ 19,200 (53 %) | ≈ 17,400 (48 %) |
| 1366 | 36,360 | ≈ 19,200 (53 %) | as A |
| 400 | 36,384 | ≈ 30,500 (84 %) | as A |

Read with care: the estimate weighs card-by-card chapters as these stretches do, and a guide of kai's with more card lists
(the deck, how it works, the card choices) would save more on the desk; one of mostly prose, less.

Where the room comes from today, on the desk: the page is the phone's six columns doubled (704 px of text) centred in the
window, whatever its width; a section starts on the next of the desk grid's fields (`BookGrid.DESK.fieldLines` = 9, so a
section can wait up to ten lines); and each card entry is a row of its own beside a square of art two columns wide (`roleCard`: 224 px on the desk), its few
words from column 3. On the phone:
the body hangs from column 2, leaving 60 px of each line to the numbers.

## What each would change

**A**, in `:core`'s book:

- `BookGrid`: the desk's scroll gets a wider field (the mock: up to 1,200 px beside the rail, a 120 px hanging column for
  numbers and kickers), so `DESK` grows or a scroll grid joins it; `PHONE` stays the PDF's page.
- `BookFlow`: each `Item` says the span its block kind takes (the measure, the whole field, or half for a card entry), and
  card entries pair into one item of two pieces. `Gap.FIELD` and `Gap.KICKER` become 2 and 4 lines on the scroll (today
  `BookHtml` snaps them to the next field). The PDF and the slides are pages: they keep their fields unless kai wants the
  same scale there.
- The phone's body from column 1: pieces set at `c(1)` instead of `c(2)`, headings' numbers still hanging. This reaches the
  phone PDF too and changes frame A's "body in columns 2 to 6" (`docs/guide/FORMAT.md` §2), so it is kai's call apart from
  the desk.
- `BookHtml`: the desk's CSS grid takes the new field; `RAIL_FROM` (1232) stays.
- The app's reader (`BookReader`) today draws the **phone's** layout at no more than 1×, so on a desk window it is a 400 px
  column: the waste kai sees there is larger than these boards show. Under A it takes the desk's layout when the window is
  wide, as the web page already does (`BookFlow` lays out twice).
- `BookLayoutLawTest`'s stress book runs at each new span; `BookFrameATest`'s groups are unchanged.

**B**, on top of A:

- `BookFlow` lays out a third time for a window of 1500 px or more: the text column with callouts, card thumbnails and a
  formula's words taken out (today's `aside` flag already drops art for a narrower text), and those placed as side pieces
  on the margin's column at their paragraph's first line, pushed down when the one before is still running.
  `BookLayoutLawTest` gains "no two margin pieces overlap, and none outruns its chapter".
- `BookHtml` and `BookReader`: a three-column mode from 1500 px, falling back to A below.
- The PDF, the slides and the phone stay as A.

## Notes for choosing

- A takes most of the room back. The card-by-card stretch alone goes from 2,496 to 721 px, and every desk width gains.
- B saves a further 196 px of A's 868 on prose with callouts at 1920 (23 %) and 96 px on the maths, only above 1500 px. It
  costs a third layout to keep correct, and a callout in the margin no longer reads where the phone reader meets it.
- Neither changes a word of the book or any number in it.

## Remaking the boards

```
cd app && ./gradlew :core:jvmTest --tests '*BookTextbookTest*'   # build/report-samples/textbook.html and textbook.json
# fonts.css: @font-face rules for BookSans (neue/…/composeResources/font/guide_instrumentsans_{regular,medium}.ttf)
#            and BookFallback (table/…/font/inter_{regular,medium}.ttf), as base64 data URLs
python3 -I docs/guide/spacing/tools/gen.py app/core/build/report-samples/textbook.json fonts.css out
node docs/guide/spacing/tools/shoot.js $PWD/app/core/build/report-samples/textbook.html $PWD/out/A.html $PWD/out/B.html $PWD/shots
python3 -I docs/guide/spacing/tools/boards.py shots <font_dir> docs/guide/spacing
```
