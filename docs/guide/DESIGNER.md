# The guide's designer: a design, for kai to see before anything is built

kai, 2026-12-08 (16:30Z and 16:40Z, `docs/harness/DECISIONS.md`): the guide gets a **designer** for the cases that need one —
(a) a topic that wants a visual to explain it, kai's example being Simultaneous Equation Cannons, and (b) a section better
off with a tailored layout. Everything else keeps the standard layout (spacing board B, `FORMAT.md` §2). What it draws:
**no lines and no boxes, structure stays invisible; filled shapes (colour, no outlines) and type, in the spirit of
Brockmann.** It considers desktop and phone every time: where one drawing does not serve both it makes two, each composed
for its width (not the desktop one shrunk); where one serves both, it says it checked both.

This is a design and its samples. **Nothing is built until kai has seen them.** The samples are in `designer/`, drawn
from the public sample book (never kai's), every number read from the app's own code.

## 1. What the designer does, and what it may not

The designer is a role Ai plays on a finished chapter, in a run of its own, like the prose pass. It picks; code draws and
checks.

| It may choose | It may not |
|---|---|
| Which **visual** explains a block, from those code offers for that block's kind (§2) | Write or change a word, a number or a card |
| Which **arrangement** a section takes, from those code offers (§3) | Draw anything code does not offer: no free geometry |
| For each, a **desktop** and a **phone** composition, or one it says serves both | Choose a colour, a size or a typeface |
| What a visual stands beside (the block it explains) and, where a kind offers it, which case it shows | Reach outside its section, or remove a standard block |

Why a catalogue and not free drawing: a number in a drawing would otherwise be a number a model placed, and kai's rule is
that numbers come from `GuideFacts` and the lookups, never from a model; and a free drawing can only be checked after the
fact, where a composer in code is checked once, in tests, at every width. If kai later wants the designer to compose
freely, the next step is a small grid language (filled shapes and type set on the grid's columns and lines, every number a
reference code resolves); this design does not propose it.

## 2. A visual: what is stored, and how all three painters draw it

A visual is **a new block kind**, `visual`, placed after the block it explains:

```json
{ "type": "visual", "id": "…", "of": "cannons.sums", "for": "<id of the block it explains>",
  "desk": "labels-left", "phone": "stacked", "checked": ["desk", "phone"] }
```

- `of` names a composer in code (`BookVisuals`, to be written): `cannons.sums`, `cannons.field`, `cannons.moves`,
  `odds.hundreds`, … Each reads its numbers when drawn — the Cannons table from `Lookups`, a board from the stepper it
  sits beside, odds from `GuideFacts` — exactly as the lookup and stepper blocks do today. **No number, coordinate or colour
  is stored.**
- `desk` and `phone` name the two compositions the composer offers; `checked` says which widths the designer looked at.
  When one composition serves both, both fields name it and `checked` holds both.
- It **never replaces** the block it explains: the Cannons table stays in the book, the standard block every reader can fall
  back to, and the table view a chart owes the reader who cannot use colour.

**Under "new block kinds only"** (`TEXTBOOK.md` §1): an older build reads `visual` as `Block.Unknown`, keeps its JSON and
writes it back unchanged, and draws nothing for it — the chapter reads as it does today, standard blocks and all. No field
is added to any old kind.

**One layout, three painters.** The composer lays the visual out once per composition on the `Ink`, like every piece
(`BookFlow`), inside `Ink.group("visual")`, using only filled shapes and type: a new op, a filled shape that carries a
**palette role** rather than a colour (`Drawing.Paint(shape, role)`), and words in the three sizes, always ink. Each painter
resolves the role to its theme's colour: `PdfInk` the light steps, `SvgInk` CSS custom properties (light, and dark the day
the page has one), `DrawingView` the reader's theme (paper or ink). Which composition each takes:

| Painter | Takes |
|---|---|
| The web page under 800 px, the reader's phone layout | phone |
| The web page from 800 px (desk and wide desk), the reader's desk and wide layouts | desk |
| **The PDF** | **phone**: its page is the phone's grid, 400 × 866 (`FORMAT.md` §2) |
| The slides (1280 × 720) | desk |

(The brief said the PDF takes the desktop composition; the PDF is drawn on the phone's page, so it takes the phone one. The
slides are the desktop-sized painter.)

## 3. A tailored arrangement of a section

An arrangement is **another new block kind**, `arrangement`, first in its section, naming the blocks it arranges and how:

```json
{ "type": "arrangement", "id": "…", "of": "derivation",
  "blocks": ["<formula id>", "<formula id>", "<worked id>", "<chart id>"],
  "desk": "formulas-paired, ladder, chart-as-hundreds", "phone": "formulas-stacked, ladder-under, chart-as-hundreds-row" }
```

Code offers a few arrangements a kind of section can take (`BookArrangements`, to be written): formulas side by side;
a worked example as a ladder (number, working, words on one row); a chart of shares as hundreds of hands; a definition
beside its term; card entries as a decklist. The words, numbers and blocks are the section's own: the arrangement only
places them. An older build reads `arrangement` as Unknown and lays the section out as today.

## 4. What code checks

Twice: when the designer's run ends (a choice that fails is refused, with the reason in the review), and when a painter
draws (a choice that fails then — an older composer, a changed deck — falls back to the standard block, and the reader is not
told anything is missing, because nothing is: the standard block is there).

- **It fits.** Each composition is laid out at its width (352 and 704 points) and held to `BookLayoutLawTest`'s rules:
  nothing outside its piece, nothing overlapping, no word cut. **A visual with no phone composition that fits 400 px is
  refused.**
- **Filled shapes and type only.** Inside `Ink.group("visual")` the only ops are `Paint` (fills) and words; no stroke, no
  line, no outlined rectangle — held as `BookFrameATest` holds a chart's group today.
- **Three sizes, ink words.** Every word is 12 Medium, 16 or 24, and set in ink on paper, never on a fill (contrast is then
  the guide's own: 21 : 1).
- **Colour is never the only carrier.** Every role a composition paints is named in type in the same composition (a direct
  label: "Fusion, Level 3", "their monster"), so the picture reads in greyscale and to a reader who cannot tell the hues apart.
  Checked by the composer's own words: a role with no label is refused.
- **Contrast.** The palette (§5) is validated for both themes; a hue below 3 : 1 on paper is allowed only because the rule
  above names it in type.
- **Numbers.** None is stored; the composer's numbers are the code's (`GuideFacts`, `Lookups`), tested against the standard
  blocks that draw the same numbers.
- **Unchanged words.** An arrangement may not drop, add or reword a block: the section's blocks before and after are equal.

## 5. The palette, and where colour is allowed today

**Today** the guide is paper and ink. Colour appears only as content: a card's art and kai's card back, and the frame colours
of the small card thumbnails in the words (`GuideInk.kt` in the reader, `Drawing.FillRgb` in core — "the guide's one colour
outside the art", frame A §6a). `MasterUiLawTest` allows colour in the reader's `GuideInk.kt` alone; words, charts, formulas
and the margin are ink.

**Proposed (round two, kai 17:35Z): colour follows the card type.** The first round's blue, orange and aqua are dropped. A
piece is coloured as the card it is: a Fusion Monster purple, an Xyz Monster black and slightly translucent, and their monster
— assumed an Effect Monster — brown. Validated with the `dataviz` validator (`--pairs all`, 2026-12-08) against the guide's
own papers:

| Role | Light (on `#ffffff`) | Dark (on `#000000`, the reader's ink paper) |
|---|---|---|
| Fusion Monster | `#9B78D6`, 3.47 : 1 | `#A98BDB`, 7.40 : 1 |
| Xyz Monster | black at 85 % (`#262626` on white), 15.1 : 1 | **white at 38 %** (`#616161` on black), 3.39 : 1 |
| their monster, an Effect Monster | `#A35E2B`, 5.01 : 1 | `#C8834F`, 6.82 : 1 |
| Ink | `#000000` | `#ffffff` |

- **Light:** every pair passes under every vision (worst all-pairs: Effect against Fusion, ΔE 22.6 deutan, 23.2 normal).
- **Dark:** every pair passes (worst: Effect against Xyz, ΔE 16.2 protan; Effect against Fusion, 19.5 normal), and so does
  contrast.
- **The Xyz is a neutral by design.** It fails the validator's chroma floor in both themes, and its lightness band in light.
  It fails nothing else, and like every role it is named in type beside its marks (§4).
- **The guide's frame colours fail.** Its thumbnail colours (`BookColors.FRAMES`: `#9C7FB5`, `#BC7A52`) were tried first and
  fail the normal-vision floor: purple and brown are ΔE 14.4 apart. The ones above are those hues moved apart in lightness.
  Whether the thumbnails take them too, so the guide has one set of card-type colours, is kai's call.

**The dark theme, honestly.** A black Xyz on black paper is nothing, and kai named the problem. The other choices fail:

- An outline would be a line, which the designer may not draw.
- A light plate behind the figure would be a box, and it would also dodge the dark theme rather than solve it.

**Chosen:** the Xyz keeps what it is in light, the darkest piece and a translucent one. On black, the same smoked glass is lit
from behind: white at 38 %, a charcoal just over 3 : 1, darker than the purple and the brown beside it. Its name in type
carries the rest.

A role keeps its colour within a chapter, and a visual names its colours in type every time. Granting colour to the guide is
kai's call, as every colour grant has been. In code it would be one file in core naming the roles and one painter file
(`GuideInk.kt`, already allowed), held by the law test.

## 6. The samples

Round one, below, was drawn in the palette that round two drops (§5). Its boards stay as the record, and round two is §6½.

In `designer/`, drawn by `designer/tools/` from `build/report-samples/designer.json`, which `BookDesignerSamplesTest` writes
from the app's `Lookups` and `GuideFacts` (and holds: the board's sums are the code's, the odds rise with every card seen):

- **`cannons-sums.png`, visual 1, two sums as lengths.** Every card in play is a unit: the board's 11 as a row of eleven, the
  three monsters paid (Fusion Level 3, two Xyz of Rank 4) as the same length in two colours, and the two paid again (3 + 4) as
  the same length as their Seven-Star Dragon's Level 7. Desktop: the symbols and words hang in column 1, the lengths beside
  them; phone: the words over each length, the units smaller. **A true pair.**
- **`cannons-field.png`, visual 2, which totals can pay.** The Cannons table as a field of marks: a mark where two Xyz of a
  Rank and a Fusion make the total, the Fusion's Level beside it; the board's 11 has three; the one that also makes their
  monster's 7 is the coloured one. Desktop: totals across, Ranks down; phone: totals down, Ranks across. **A true pair.**
- **`cannons-moves.png`, visual 3, the two payments in three moves.** Count the 11; pay 3 + 4 + 4 from the Extra Deck; pay
  3 + 4 again for their Level 7 — and their field's 3 cards are banished. Desktop: three moves across; phone: down.
- Each at 1366 (the desktop composition) and 400 (the phone's), in light and dark.
- **`section-1366.png` and `section-400.png`, a tailored section.** "A hand is drawn without replacement" (the mathematics
  chapter) reads badly today: the worked example's five steps sprawl over some 20 lines, and a chart over ten lines tall shows
  six bars that differ by nine points. Designed: the two formulas side by side (the app's own formula drawings), the worked example as
  a ladder, and the chart as six hundreds of hands, each hand with no starter in colour — so the 10, 6, 4, 2, 1 and 1 in a
  hundred are seen to shrink. Same words, numbers and blocks. At 1366: 1,184 px against today's 1,512 (78 %). At 400: about
  1,660 against 1,704 — the phone's own composition sets the hundreds in one row rather than shrinking the desktop's.

## 6½. The Cannons visual, round two: kai's method

kai, 2026-12-08 17:35Z: draw the method a player memorises.

- **Two inputs only.** **N** is every card in both hands and on both fields, never split by hand, field or player. **T** is
  the Level of the monster to hit.
- **The pieces.** Per target Level, the totals that work, and for each total two numbers:
  - **R = N − T**: two Xyz of that Rank;
  - **F = 2T − N**: the Fusion's Level.
- **kai's examples.** Level 8 at 13 cards is 5 + 5 + 3, and 5 + 3. At 12 it is 4 + 4 + 4, and 4 + 4.
- **The Extra Deck decides which rows exist.** kai plays no Level 6 Fusion. `Lookups.Cannons.solve` decides here, and nothing
  is typed.
- **Levels 6, 7 and 8 lead,** each as its own small panel. Each panel shows the Level, the totals that pay it, and for each
  total the pieces as lengths.

Every number is `Cannons.solve` on the public sample, written by `BookDesignerSamplesTest` (`byTarget`, and the panel
arithmetic R = N − T, F = 2T − N held for 6, 7 and 8):

- Level 6 at 9 (3 + 3 + 3);
- Level 7 at 9 (2 + 2 + 5) and 11 (4 + 4 + 3);
- Level 8 at 11 (3 + 3 + 5).

The other Levels it pays are one line of type under the panels, and the pieces' cards (the Extra Deck by Rank and Level) are
another. The same test writes the sample Extra Deck less its one Level 3 Fusion (`without`). There Level 6 has no total, and
the panel says so in words.

Each composition opens on the two inputs and the rule in one sentence, then the key: a swatch and the name of every role. Each
take is a desktop composition (704) and a phone one (352), in light and dark, with a third row on the Extra Deck that pays no
Level 6. They differ in how they draw a length:

- **`designer/cannons2-rods.png`, take 1, rods.** The N cards laid as three pieces end to end, one square a card: the two
  Xyz, then the Fusion. Their monster's brown rod lies under the last two pieces, exactly as long. So the picture says N = R
  + T, and the R that sticks out is N − T. kai's notation stands beside each total ("3 + 3 + 3"). Desktop: the three Levels
  side by side as panels of two columns. Phone: one under another, the squares larger. **A true pair.**
- **`designer/cannons2-sums.png`, take 2, sums.** kai's own notation is the figure. Each line is set at 24, "2 + 2 + 5" and
  then "2 + 5", over a thin rod of its pieces. Their monster's rod lies under the second line's, as long. Each total is a
  flashcard: its words name the Rank twice, the Fusion's Level and their monster's. Desktop: a Level a row, its label hung in
  column 1 and two totals side by side. Phone: a Level at a time, two totals side by side where they fit. **A true pair.**
- **`designer/cannons2-towers.png`, take 3, towers.** The pieces stand upright, like a bar chart a player can read across.
  Each total is a tower with the Fusion at its foot and two Xyz on it, beside their monster's brown column. The column is
  exactly as tall as the Fusion and one Xyz, so the top Xyz is what N has over T. Each piece's number stands beside its
  height. Desktop: three panels across, with words under every column. Phone: the three panels still across, each as wide as
  its towers need, and the words under the columns said once below them.

What all three keep: filled shapes and type only, no line and no box (§1). Words are 12 Medium, 16 or 24, in ink on paper,
never on a fill. Every role is named in type: Xyz Monster, Fusion Monster, and their monster, an Effect Monster. Nothing is
split by hand or field.

## 7. What building it would take (when kai says so)

Core: `Block.Visual` and `Block.Arrangement` (new kinds, `OldDataTest` gains their JSON), `BookVisuals` (the composers, each a
desk and a phone composition, tested at 352 and 704), `BookArrangements`, `Drawing.Paint` and the palette, the checks of §4
in `BookWriter`, and `BookLayoutLawTest`'s stress book gaining every composition. Painters: `PdfInk`, `SvgInk` and
`DrawingView` resolving a role. Ai: a `design` mode and its skill, choosing through `reader_guide` like the prose pass, its
choices reviewed chapter by chapter (`BookReview`).
