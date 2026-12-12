# The builder's layout — the spec

**Final: kai's choice of 2026-12-08**, layout 2 of `layout/round-1.html`, One side column. The Neue UI session builds the
builder from this file. kai's saved line, verbatim:

> Layout r1 · One side column · Desk 1920 × 1080 · groups on · pool shown · inspector shown · Ai docked · ground Light ·
> main card 95 (today 82)

kai gave no separate word on the laptop, the phone, Extra and Side, or the deck's row, so the coordinator decided:
- layout 2 as the round's page draws it at every desk size;
- Extra and Side below the main deck, in view;
- the deck's row on its own line;
- the phone as board 09, with layout 2's dock.

**The reference page** is `layout/layout-2.html`, built by `python3 tools/neue-ui-layout/build.py --page spec --out
layout-2`. It draws every state below at the window's real size. Its stills are in `layout/layout-2/`, and its numbers are
printed by `node tools/neue-ui-layout/shoot-2.js`. **Where this text and the page differ, the page is right.**

Everything here keeps `NEUE-UI.md`'s grid and `docs/NEUE.md` §3's rule ("every pixel of chrome is a pixel off every card").

## 1. The grid it stands on

- Margins 24 dp each side. Modules of 104 with gutters of 16, so a pane of *n* modules is `120n − 16` (2 → 224, 3 → 344,
  4 → 464). Panes are 32 apart.
- The bar is two lines (48). The deck's row is one line and a gap on the desk (24 + 8 = 32), and a touch row and a gap on
  a tablet (48 + 8 = 56). The deck keeps 24 below its last section.
- The rail folds away and comes out over the page, as now; it never takes width from the builder. **On touch it stays
  pinned** (amended 2026-12-08, the coordinator's decision (a)): a finger cannot hover to bring it out, so the tablet's
  strip of page numerals keeps its 56 dp, and the tablet's rows below are worked out on the window less that strip
  (`LayoutWidthsTest` does the same).

## 2. The panes, as rules of the window's width

**At full width** (desk and tablet; the phone is §7):
- the pool: 3 modules (344) at the left margin;
- the side column: 3 modules (344) at the right margin, or 4 (464) with Ai docked;
- the deck: everything between, `W − 800` (`W − 920` with Ai docked).

**The deck keeps at least 520** (`PaneBudget.DECK_FLOOR`, kept). When the window is too narrow for that, these give way in
this order, each only if the deck still needs it:

1. the pool narrows to 2 modules (224);
2. the column narrows: Ai to 3 modules (344); Groups and the card to Groups alone at 2 modules (224), the card part going
   (reading a card is then the viewer's: a held press, as on touch). The card alone (groups off) does not narrow; it
   waits for step 4;
3. the pool becomes a layer;
4. the column becomes a layer.

**The thresholds** follow from those widths (the window's width in dp; its height plays no part):

| The column holds | Full | Step 1 | Step 2 | Step 3 | Step 4 |
|---|---|---|---|---|---|
| Groups and the card (the default), or Groups alone | ≥ 1320 | 1200–1319 | 1080–1199 | 824–1079 | < 824 |
| Ai | ≥ 1440 | 1320–1439 | 1200–1319 | 944–1199 | < 944 |
| the card alone (groups off) | ≥ 1320 | 1200–1319 | (none) | 944–1199 | < 944 |

**How width moves:**
- Between thresholds the panes keep whole modules and **the deck takes every pixel of change**; its card follows the
  fitter continuously.
- A step depends on the width alone, so a window dragged across a threshold changes once, with no hysteresis needed.
- A pane the person hid (Ctrl B for the pool, Ctrl J for the column, Ctrl I for Ai, or its own `Hide`) stays hidden at
  any width, and the steps skip it.
- A pane the width hid comes back by itself when the window grows past its threshold.

**A pane hidden or turned into a layer is brought out:**
- by a word on the deck's row: `Show cards` at its start, and `Show groups`, `Show card` or `Show Ai` at its end;
- or by the same key.

It comes out **as a layer over the deck**, never pushing it: the deck does not re-fit, so no card jumps (`NEUE.md` §3,
as the rail does). A layer stands on paper (on Material, the ground's own `hold`). It goes on Esc, on a press outside it,
or on the same word or key.

## 3. The side column

Its two parts, top to bottom, every line 24 and set on the column's own edge:

**The Groups part** (with groups on):
1. `Questions` (label), then `1st` and `2nd` (labels over 32-wide right-aligned columns), then `Hide`: the column's own
   (Ctrl J).
2. One line per question: its name, then its two figures.
3. `New question…`
4. A blank line.
5. `Groups` (label), then `1st` and `2nd`.
6. One line per group:
   - its colour square (a group marker: content, `NEUE-UI.md` §11), its name, its count (quiet), then its two figures;
   - under the chosen group, indented 20: `Edit cards  ↑  ↓  Delete`.
7. `New group…`, with `More…` at the line's end. **`More…` is Groups' own menu**, holding what the old panel showed
   below:
   - `Share of the deck…`, which opens the shares as words (each group, its count, its percentage, and `Ungrouped`)
     standing on `hold` beside the menu;
   - `Palette: Prism…`, the seven palettes.

   Sets of groups stay in the deck's row (`Set 1…`).
8. Two blank lines.

That is 12 lines and a blank (312) above the gap, so the card part starts 360 below the column's top on every window.

**The card part** (when the card is shown):
- **The card at 140 px wide** (204 tall), at the column's edge.
- Beside it, from 156: `Copies in the deck` over `1 of 1`, then `Artwork` over `1 / 2` (labels over values).
- Under the card: its name (Text), its kind (Label: race · attribute · level), `ATK 3000  DEF 2900`, then its text.
- The text runs to the column's foot, its next line cut (`NEUE-UI.md` §6.16), and the wheel scrolls the card part alone.
- It is the card under the pointer, or the selected one, as the inspector is now.

**Groups off**: the column is the card part alone. Its first line is `Hide`, at the right.

## 4. Ai docked

- **Chat and Groups share the docked Ai column.** Docking grows the column from 3 modules to 4. So the deck gives up one module
  and a gutter, 120 px: at 1920 × 1080 the deck goes from 1120 to 1000 wide and the card from 101.8 to **94.6**, kai's
  saved state.
- **Nothing else moves** unless the width calls for a step. At 1366 a docked Ai takes step 1 (the pool narrows to 2
  modules), so the deck stays 566 and the card stays 57.6: there Ai costs the pool a module, not the cards.
- The deck keeps its group outlines and names. **Groups** opens the questions, opening-hand shares, editor and card
  inspector in that column. **Chat** returns to the conversation or the open directory with its draft and search intact.
- In Chat, **More...** opens the searchable directory of Ai tools and past conversations. The search and its results
  stay in the column. **Back to chat** returns to the conversation.
- Undocking brings the column back exactly as it was: the same card, the same scroll.

## 5. The deck

- It runs from pane edge to pane edge. Its row is the first line:
  - `Groups  Set 1…  Foil  Extra  Side`, then `40 cards · opens 99%`, then `As is  Fitted  Separate`;
  - with `Show cards` before them when the pool is hidden or a layer;
  - and `Show groups`, `Show card` or `Show Ai` after them when the column is.
- Then the main deck, then **Extra and Side, 15 across each**, a whole gap (24) apart, never scrolled.
- **Groups off** is `DeckFitter.plan` with:
  - sections main 10 across (sized for 40), Extra 15, Side 15;
  - spacing 0, `paneGap` 24, the card's aspect 813 / 1185.
- **Groups on** is Fitted: `GroupBands`' bands of blocks, 24 between blocks and bands, and a name line of 20 over each band.

## 6. The card, measured, and how a test holds the app to it

Main deck card / Extra and Side card, px (dp on touch), with the pool and the card shown. The numbers in brackets are the
steps of §2 that the state takes.

| Window | Pool | Column | Deck (w × h) | Groups on | Groups on, Ai docked | Groups off | Groups off, Ai docked |
|---|---|---|---|---|---|---|---|
| Desk 1920 × 1080 | 344 | 344 | 1120 × 976 | **101.8** / 74.7 | **94.6** / 59.9 | 112.0 / 74.7 | 100.0 / 66.7 |
| Desk 1600 × 900 | 344 | 344 | 800 × 796 | 74.7 / 48.0 | 70.2 / 45.3 | 80.0 / 53.3 | 68.0 / 45.3 |
| Desk 1440 × 900 | 344 | 344 | 640 × 796 | 66.0 / 36.8 | 62.1 / 33.1 | 64.0 / 42.7 | 52.0 / 34.7 |
| Laptop 1366 × 768 | 344 | 344 | 566 × 664 | 57.6 / 37.7 | 57.6 / 37.7 (1) | 56.6 / 37.7 | 56.6 / 37.7 (1) |
| Laptop 1280 × 720 | 224 | 344 | 600 × 616 | 54.7 / 36.0 (1) | 54.7 / 36.0 (1, 2) | 60.0 / 40.0 (1) | 60.0 / 40.0 (1, 2) |
| Tablet 1280 × 800 | 224 | 344 | 544 × 672 | 52.9 / 36.3 (1) † | 52.9 / 36.3 (1, 2) † | 54.4 / 36.3 (1) | 54.4 / 36.3 (1, 2) |
| Tablet 800 × 1280 | layer | layer | 696 × 1152 | 85.7 / 46.4 (1–4) † | 85.7 / 46.4 (1–4) † | 69.6 / 46.4 (1, 3, 4) | 69.6 / 46.4 (1–4) |
| Phone 412 × 916 | dock | dock | 380 × 390 | 34.5 / 25.3 | 34.5 / 25.3 | 38.0 / 25.3 | 38.0 / 25.3 |

† The tablet's rows were worked out again on the window less its pinned 56 dp strip (§1, amended 2026-12-08); the page
had no such strip, so their groups-on figures are the app's own (`LayoutWidthsTest`), not the page's.

Today's builder at 1920 × 1080 measures 82 (the slice-2 shot: 80), and 33 at 1366 × 768.

**`LayoutWidthsTest`** (core) holds the app to the table, for every window and state above:
- **The panes and the deck's box exactly.** `PaneBudget`, rewritten for the grid and §2's steps, returns every pane's and
  the deck's width and height as integers, with no tolerance. Its desk constants (440, 400, 288, the 7 px rules) go.
- **Groups off within half a pixel.** `DeckFitter.plan` with the deck's box and §5's sections solves the same linear
  equation the page solves, so it reproduces the figure to its rounding.
- **Groups on: never above the table's figure + 0.5, and never below the app's own figure recorded in
  `tools/budgets.json` (`builderCards`); a drop fails, and the share of the plain card is printed, never required.**
  *Amended 2026-12-08 (the coordinator's decision (a)):* the 90 % this line first asked for cannot be met under kai's
  Fitted rule — copy sets whole, a block at most four rows (1.0.37–1.0.38) — because the page's largest cards break it
  (at 1920 its 101.8 lays Labrynth engine as one block 11 wide, splitting sets of three). 90 % was always `GroupBands`'
  cost (`AS_IS_SHARE`), never a floor. Measured with the board's deck (main card with groups on, dp; share of the plain
  card in the same box):

  | Window | Groups on | With Ai docked |
  |---|---|---|
  | Desk 1920 × 1080 | 92.6 (82.7 %) | 92.6 (92.6 %) |
  | Desk 1600 × 900 | 73.1 (91.4 %) | 64.7 (95.2 %) |
  | Desk 1440 × 900 | 64.7 (101 %) | 55.1 (106 %) |
  | Laptop 1366 × 768 | 52.2 (92.1 %) | 52.2 (92.1 %) |
  | Laptop 1280 × 720 | 53.6 (89.3 %) | 53.6 (89.3 %) |
  | Tablet 1280 × 800 | 52.9 (97.3 %) | 52.9 (97.3 %) |
  | Tablet 800 × 1280 | 85.7 (123.2 %) | 85.7 (123.2 %) |
  | Phone 412 × 916 | 29.1 (76.6 %) | 29.1 (76.6 %) |

  It cannot be held to a pixel, and this is why:
  - The page solves Fitted by trying every block shape and every way of breaking the groups into bands, and keeps the
    largest card.
  - The app's `GroupBands` also weighs how the blocks read: about a glance wide, copy sets kept whole, the cost of a set
    moved up a line, the shapes it had before. So it may choose a slightly smaller card. At today's geometry the page
    measured 82 where the app drew 80.
  - 90 % of the plain deck's card is `GroupBands`' own cost (`AS_IS_SHARE`), which it pays below, not a floor it can
    always reach (amended 2026-12-08, above).
  - The test records the app's own figure in `tools/budgets.json`, so any change to it is seen.

## 7. The phone (upright)

Board 09, with layout 2's column as the dock's tabs:
- **The bar**: `lab`, `Undo  Redo  More`.
- The **deck row** holds Groups, View, the counts that fit and the arrangement menu. **Overview** opens by
  default. Fit Main, Extra and Side together above the pool, including in grouped layouts. The plain deck
  uses ten Main cards and fifteen Extra or Side cards per row. Show groups with slim colour outlines.
- **View** also offers Compact, Standard and Large cards, plus Extra deck, Side deck and Foil. Pinching changes
  one size on release. The deck uses 16 dp margins. At the three enlarged sizes all sections share a column
  count and scroll together. Group gaps give way to keep a 48 dp touch target. Pool cards stay touch sized.
- **Deck**, **Split** and **Pool** select the dock height. The selector also drags. Split leaves room for a
  row of results when height permits. Search temporarily takes the whole screen.
  - Cards shows the pool. Groups opens the group editor while groups are on.
  - Details keeps the last card read. A tap on a card opens the viewer.
  - Check widths and drag behavior using [the builder review](phone-review.md).
- The bar's face opens **Ai** over the page. From that sheet, **Groups** returns to the deck and its Groups dock
  so cards can be tapped while editing. **Chat** reopens the conversation.
- **The tab bar**: `Builder  Decks  Duel  Prep  More`.
- Lying down, the phone keeps `NEUE.md` §1c's layout. That is not part of this spec.

## 8. What this does not change

The rail and immersive mode, zen, the bar's words, the deck's pieces and their outlines, reordering, the viewer, and the
keys (Ctrl B, Ctrl J and Ctrl I already exist; nothing new is bound).

`layout/layout-2/`:
- each window at full state with Ai off (`<window>.jpg`) and docked (`<window>-ai.jpg`);
- at 1920 × 1080 also groups off, the pool hidden by hand, and Dark and Material;
- the phone on its Cards, Card and Groups tabs;
- the reference page itself (`0-page-*.png`).
