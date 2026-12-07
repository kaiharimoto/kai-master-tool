# Neue UI

kai, 2026-12-07: *"I want to move the UI away from Master UI and to a new style called Neue UI. It uses no generic
graphical elements, boxes, lines, borders, as a rule, letting typography and invisible spacing/grid/layout logic do the
visual work. Minimalistic, redone in Instrument Sans. This is to be more in line with our reader's guide styling and to
also reduce visual clutter. … Three UI versions: Light, Dark, and Material."*

Neue UI is the reader's guide's frame A (`docs/guide/FORMAT.md`) grown into an app: a grid nobody sees, one family in
two weights, three sizes, black on white, and **nothing drawn to organise the screen**. Space separates; alignment
groups; words say what boxes and lines used to show. The cards are the only colour and the only large things.

This document is written to be enforced. Every rule in it is either held by `NeueUiLawTest` (§13) or names the test that
will hold it. The pictures in `boards/` are the spec: where these words and a board disagree, the board wins, as in the
guide. `INVENTORY.md` is what Master UI draws today and what each mark is for; `PLAN.md` is the order it is replaced in.

**Status**: Phase 0, for kai's review. Three decisions are kai's and are open: what *Material* is (§9), whether the rule
reaches the four things kai chose by name that are lines or frames (§12), and the family cursor (§8).

---

## 1. The laws

1. **Nothing in chrome is a box, line, border, rule, bar, frame, fill, tint, shadow or icon.** Chrome is everything the
   app draws that is not content (§11). Its only marks are letters.
2. **One family, two weights.** Instrument Sans, Regular 400 and Medium 500. No other face in chrome; Inter only as the
   per-character fallback for what the family lacks (§3.4). No bold, no italic, no capitals for emphasis.
3. **Three sizes.** 12, 14 and 20 (§3). Nothing larger: the cards are the large things.
4. **Two fills, one quiet step, one veil** (§4). Ink on paper; *quiet* for what is off, not chosen, disabled or a
   placeholder; the veil only behind what interrupts. Dark is the exact inversion.
5. **One grid, never drawn** (§2). Units of 4, lines of 24, modules of 104 with gutters of 16 — the guide's desk.
6. **Medium means "this one".** The action to press, the option chosen, the switch that is on, a label. Regular is
   everything else.
7. **Labels stand above what they name**, in 12 Medium. Words start on a module's edge; what names a block without
   being its words (a numeral, a section's name) stands in the module before them.
8. **Space is whole units.** A line (24) between items, two between blocks, two gutters (32) between panes. Nothing is
   spaced by eye.
9. **Words before graphics.** A state, a count, a percentage, a range, progress: said in words and numbers. A figure
   compared down a column is right-aligned, tabular.
10. **Cards may move, and nothing else may.** Unchanged from Master UI (`DeskLean`); chrome changes state instantly.
11. **The law is the same for the eyes, the keys, the finger and the screen reader** (§10).

---

## 2. The grid

The grid is the guide's, at an app's density. It is never drawn; the specimen board (`00-specimen`) shows it in the one
grey a board may use.

| | Desk (window ≥ 1024) | Tablet (smallest width ≥ 600, touch) | Phone (smallest width < 600, touch) |
|---|---|---|---|
| Unit | 4 dp | 4 dp | 4 dp |
| Line | 24 dp | 24 dp; a touch row is 2 lines (48) | 24; a touch row is 2 lines (48) |
| Margins | 24 | 24 | 16 |
| Columns | modules of **104**, gutters **16** (the guide's `BookGrid.DESK`), as many as the window holds | the same modules | **6** columns, gutters **8**, fluid (48 at 360 dp, 55 at 412) |
| Panes | whole modules, two gutters (32) between panes | whole modules | one pane at a time; a dock |
| The bar | 2 lines (48) | 2 lines (48) | 2 lines (48) |

- **Why 104 and 16.** They are the guide's desk and slides grid (`BookGrid.DESK`: 6 of 104, gutters 16), so the reader
  opened in the app sits on the app's own columns and nothing jumps between them — kai's "no style whiplash" (FORMAT §1).
  A module of 104 + 16 holds a two-word button at 14, a column of three tabular figures, or a pool card two-up.
- **Panes are whole modules.** At 1920 × 1080: the rail 2 modules (224), the pool 3 (344), the Groups panel 2 (224), the
  inspector 3 (344) or Ai 4 (464); the deck is what is left (864), fitted as it is today. A pane's words start on its first
  module's edge; nothing inside a pane is inset by eye.
- **The deck is not on the grid.** It is fitted (`DeckFitter`), as it is now; the grid holds the row of words over it and
  the panes round it. The deck's left edge is its pane's edge.
- **Lines of 24.** A row of a list, a menu entry, a table row, one line of the bar's two: 24 on the desk, 48 to a finger.
  A paragraph runs at its own leading (§3) and the block it makes is rounded up to whole lines.

## 3. Type

| Name | Size / leading | Weight | For |
|---|---|---|---|
| **Label** | 12 / 16 | Medium, always | what names: a field, a column's head, a section, a key, a unit, a count over a list, the proof's word (Computed, Estimate) |
| **Text** | 14 / 20 | Regular; **Medium** for "this one" | everything you read, every action, every option |
| **Title** | 20 / 28, tracking −0.01 em | Regular | a page's subject (the deck's name), a dialog's title, one figure (8000, 12 days, 58%) |

### 3.1 Why these three, and not the guide's 12, 16 and 24

The guide is a page read at arm's length; the app is a tool read at a desk at 60 cm, in panes beside a deck of cards that
kai wants as large as possible ("every pixel of chrome is a pixel off every card", NEUE §3).

- **14, not 16, for text.** Instrument Sans's x-height is 0.51 em against Inter's 0.546: 14 here reads as 13 of Inter,
  which is Master UI's row size (`MuType.row`). 16 would widen every bar by 14 %: the builder's bar at 1366 px would no
  longer hold its words. On a phone the Text size setting is how a reader asks for 16.
- **12 for labels**, as the guide's: the smallest size Instrument Sans Medium holds at 1× on a 96 dpi desk (a 6 px
  x-height). 12 is never Regular, so it never reads as faint body text.
- **20, not 24, for titles.** A title sits in the 48 bar beside actions; 20 / 28 fits two lines of 24 with room, and 24
  would stand taller than the deck's own row of words. One figure (life points, a countdown) is a title.
- **No size between.** Master UI had eight sizes (96 to 11). Hierarchy is now size × weight × place: three sizes, two
  weights and the grid make enough distinct voices (label, text, chosen text, title) without a fourth size.
- The **Text size** setting multiplies all three, as now (in sp).

### 3.2 Figures

Every digit is tabular: the shipped cuts have tabular figures as their default digits (FORMAT §10), so numbers line up
with no font feature and **no monospace face** — JetBrains Mono leaves chrome. Compared numbers are right-aligned on a
module's edge. A range is written: `51–65%`. A minus is U+2212. Pages are two-digit numerals: `01 Builder`.

### 3.3 Words in place of icons

There are no icons in chrome. Every icon today (`Icons.kt`, 37 shapes, 182 uses) becomes its verb: Undo, Redo, History,
Import…, Export…, Picture…, Search, Filters…, Hide, Settings, Full screen, Delete, Edit. Two conventions carry what an
icon's shape carried:

- **`…` after an action that asks before it acts** (opens a menu or a dialog): `Export…`, `New group…`, `Set 1…`.
- **`→` after an action that goes somewhere else**: `All decks →`, `Open in the Duel →`.

**Glyphs that are type** may stand alone where a word would be absurd: `← ↑ → ↓` for direction (move a group up), `×`
for close and remove where the row names what goes, `+ −` beside a number that steps, `‹ ›` for previous and next, `·` as
a separator. They are characters of Instrument Sans, set at the size of the words round them, and the cursor and screen
reader name them (`label = "Move up"`). Instrument Sans has `→ ← ↑ ↓ ↗ × · • … – — − ‹ › « »` and has **no** `✓ ✕ ★
⌘ ⇧ ● ■ ▲ ▼ ½`: those are words now (`Done`, `On`, `Ctrl`, `Shift`), or come from Inter through the fallback in content
only (card names).

**Where a word cannot fit** — the phone's bar at 360 dp — the action moves into **More**, the overflow (`phoneMenu`),
never into an icon. The phone's bar holds the page's or deck's name, `Undo` and `More`; that fits at 360 with 16 margins.

### 3.4 Fallback

Instrument Sans lacks some characters card names use (☆ ★ Ω α) and some text uses (● ≥ ≤ ½). The family is built as
Instrument Sans with **Inter as a per-character fallback**, as `BookType` already does; a test holds that no string the
kit draws maps to `.notdef`.

## 4. Colour

Two fills, one quiet step for words, a veil, and the text selection. Nothing else in chrome has a colour.

| Token | Light | Dark | High contrast | For |
|---|---|---|---|---|
| `paper` | `#FFFFFF` | `#000000` | same | the page; the ground under a menu, a tip or a note (§6.9) |
| `ink` | `#000000` | `#FFFFFF` | same | everything that is read |
| `quiet` | ink at 62 % (6.2 : 1) | ink at 62 % (7.8 : 1) | ink at 80 % | off, not chosen, disabled, a placeholder; help under a setting and meta beside a figure; the other seat's lines in a log |
| `veil` | paper at 88 % | paper at 88 % | paper at 94 % | behind a dialog, the palette, a drawer (§6.10) |
| `selection` | ink at 18 % | ink at 24 % | ink at 30 % | selected text in a field (the platform's), never a row |
| `caret` | ink | ink | ink | the text caret, 1 dp |

- **The ramp is gone.** `ink70`, `ink45`, `ink25`, `ink12` and `ink06` existed to draw secondary words, outlines,
  hairlines and washes; outlines, hairlines and washes are gone, and secondary words are either ink (Regular) or quiet.
  `INVENTORY.md` §1 counts 287 uses of `ink12`/`ink06`: each was a line or a fill.
- **Why 62 %.** Quiet carries words, so it must clear 4.5 : 1 with margin on both fills (6.2 : 1 on white, 7.8 : 1 on
  black). It is never used below 12 Medium, so the smallest quiet words are 12 Medium at 6.2 : 1.
- **Disabled is quiet**, as unchosen is. They are told apart by place and by what the cursor says: an unchosen option
  stands among its siblings and the cursor frames it; a disabled action has no frame, shows the cursor's not-allowed state
  and says why (`reason`). In a set of options a disabled one is rare; it keeps the quiet and says why on hover.

## 5. Motion

Unchanged where it matters, simpler where it does not:

- **Cards move** — `DeskLean`, the carried card's tilt and lift, the deck making way, zen — exactly as now.
- **Chrome never moves.** A bar comes out *over* the page (`EdgeReveal`) by appearing, as now.
- **State changes are instant.** Master UI faded colours over 120 ms (`animatedColor`); a word is Medium or it is not, so
  there is nothing to fade. Instant states request no frames: a hovered row costs one frame, not eight.
- **The veil fades in and out over 120 ms** (`NuMotion.FAST`), so a dialog's arrival is seen. Nothing else is animated.
- No springs, no `scaleIn`, no animated offsets (the law test's existing refusals stand).

## 6. Every purpose, carried without a box or a line

The purposes are `INVENTORY.md` §5's. Each is answered here and drawn on a board.

### 6.1 Affording a press

An action is **a verb in Text**, placed where actions are (the bar's right, a row's end, a dialog's foot), with `…` or
`→` when it opens or goes (§3.3). Its hit area is its line: at least 24 high and its words plus 8 each side on the desk;
**48 × 48 to a finger** (`TouchMetrics`, unchanged). The cursor frames it on hover (§8). Nothing else marks it: the page
has few enough words that a verb at the end of a line reads as a press, as a link does on a page of text.

### 6.2 Ranking actions

Master UI had four variants (PRIMARY, SECONDARY, SUBTLE, GHOST). Neue UI has two: **the one to press is Medium**, and it
stands **last** on its line (rightmost, the guide's reading order ends there); the others are Regular. A dialog's foot is
`Cancel   Add the opponent`. A bar has at most one Medium action that is not a toggle (Save when there is something to
save: `Save` Medium; `Saved` quiet).

### 6.3 Hover

**The family cursor frames what a press would hit** and its caption says what it does (§8). The word itself does not
change: a hover that recolours words makes a row of verbs shimmer as the pointer crosses it. On a touch screen there is no
hover, as now.

### 6.4 Pressed

The cursor's marks fill solid while the button is held (Crop caption's pressed state). A finger's press shows nothing
until it lifts (haptics stay for hand events only, `DeskFeel`).

### 6.5 Chosen, on and off — two honest ways (`20-selection`)

- **A · Weight and tone (recommended for up to five options).** Every option in view and in its place; the chosen one in
  **Medium ink**, the rest **Regular quiet**: `As is  Fitted  Separate`, `TCG  OCG  Genesys`. A toggle in a bar is the
  same word in the same two voices: `Groups` Medium = on, `Side` quiet = off. Costs width, never a press.
- **B · The chosen alone, the rest one press away.** The row shows the value with `…` — `Fitted…` — and a press opens the
  others as a menu. Costs a press, saves width. **Right for six or more** (the lens's tabs, palettes) **and for the
  phone's rows.** This is today's `MuSelect`, without its box.

To keep the layout still, each option reserves its **Medium** width, so choosing never shifts its neighbours. In forms
(Settings, dialogs) a switch is its name and two state words: `Auto save   On  Off`. The screen reader hears
`selected` / `on` (semantics, as now).

### 6.6 Focus — the keyboard's place (`21-focus-cursor`)

- **1 · The cursor's marks, round the focused control (recommended).** The same four trim marks that frame what the
  pointer is on frame what the keys are on: one picture for "this is what acts". They step with the focus and never move
  by themselves. Drawn by the cursor layer, so a control needs nothing of its own.
- **2 · An arrow in the margin.** A `→` in the gutter before the row in focus. Type, not a mark: it survives the cursor
  being dropped (§8 C).

Both are seen at 3 : 1 or better against the page (WCAG 2.4.7; the marks are ink, 2 dp). The duel's focus ring
(`DuelFocus`) becomes the marks as well.

### 6.7 Disabled, and why

Quiet, no frame on hover, and the cursor's not-allowed state with the `reason` as its caption (unchanged hooks:
`cursor(reason = …)`, `explainsWhenDisabled`). The screen reader hears "unavailable" and the reason.

### 6.8 Choosing one of many: selects and menus

A select is its label above and its value with `…` (§6.5 B). It opens a **menu** (§6.9) under the value, the chosen
entry in Medium.

### 6.9 Over the page: menus, tips and notes stand on paper

**Paper is the only ground.** A menu, a tooltip, a note (toast) stands on a ground of paper reaching one line's padding
(16) past its words, with **no edge**: over the page it is invisible, and the menu's words simply appear on a page
cleared for them; over cards it is the page coming through. Entries are lines of 24 (48 to a finger); groups of entries
are half a line apart; a key or a hint stands right in Label quiet. The entry under the pointer is framed by the cursor.

The alternative, boarded as `23-menu-veil`: a menu over the **veil**, the whole window receding as for a dialog.
Clearer, heavier, and it hides the card the menu is about. **Recommended: the ground** (`05-menu`).

**Tooltips** move into the cursor's caption on the desk (§8): one place under the pointer for words about what is under
it. Where the cursor steps aside (a native field's menu), the tip stands on paper. A tip near the window's foot opens
above, as now.

### 6.10 Interrupting: dialogs and drawers

A dialog is **words on the veil**: its title in Title, its words in Text, its fields with labels above, its actions at
the foot on the right, the one to press last and in Medium. **No frame**: the veil makes the page recede to 12 %, and
the dialog is the only ink left. It is laid on the grid — five modules wide (584) by default, centred on the window's
modules, its top on a line. Esc, Back and a press on the veil close it, as now (`Overlays.dialogs`). A drawer is the same
over the veil, its words from the window's right edge, a whole pane wide.

### 6.11 Fields — where to type

A field is **its label above (12 Medium) and its value (Text) on the line below**, on the field's hit area — the whole
line. Empty, the value is a **placeholder in quiet** that says what goes there ("Search 14,709 cards"). Focused, the
**caret** is the field's one mark; the cursor's text state (a caret the height of the type) shows where a press will
type. No underline: the label above and the placeholder or value below are the field. A multi-line field (the Ai
composer) is the same, growing by lines.

### 6.12 Errors

**The label says it**: `Name · needed`, `Passcode · not a card`. The label stays where it is, in ink; the reason is in
words after a `·`. A failing card in the deck keeps its inverted ✕ mark (`CardMarks`: on a card, so content). An error
that is not a field's is a note (§6.9) or a line in the page's own words.

### 6.13 Separating and grouping

- **Space separates**: a line (24) between items in a list, two lines between blocks, two gutters (32) between panes.
  Main, Extra and Side are separated by a whole gap, as the pieces are. Where Master UI drew a rule, the space doubles.
- **Alignment groups**: words that start on the same module edge belong together; a block's name stands in the module
  before its words (Settings' sections in module 1, their rows from module 3).
- **A pane is known by what it holds**, not by an edge: the pool is cards and a search, the inspector a card and its text,
  the log lines of play. Its title is a label at its top when it is not obvious.

### 6.14 Tables

The header as labels, rows on lines of 24, columns on module edges, numbers right-aligned, groups of rows a line apart.
No rules, no zebra. A row too wide stacks (as `TableFit` does in Ai's replies). The row under the pointer is framed by
the cursor (a wide target: its caption follows the pointer, as now). A selected row is in Medium.

### 6.15 Progress and busy

Words and a figure: `Art 13,880 of 14,709`, `Downloading 48%`, `Working 12 s`, `Syncing`. A figure that changes
redraws its own line, only while the job runs (never at rest). The cursor's busy state stays for the pointer. The
`Breathe` square, `Progress` bar, `Meter` cells and `Hatch` go; **Estimate** is a word under its number, as in the guide.

### 6.16 Scroll position

No scrollbar is drawn. The **range is said in the region's label**: `1–48 of 150` above the pool, updated as it
scrolls; the wheel, a finger, the keys and **a drag in the region's right gutter** (8 dp, the cursor's drag state,
caption "Scroll") move it. A list that continues shows its next row cut by the region's edge — a cut card is a promise
of more. Long words (Settings, a log) end with the next line cut, the same promise.

### 6.17 Drop targets

**Cards make way** — they may move: a carried card opens a slot where it would land, as reordering does today
(`DeckReorder`). A section a card can be dropped into says so in its label while a card is carried (`Drop into the Side
Deck`, Medium). The duel's zones are §12.

### 6.18 Counts and keys

A count to notice is a figure in Medium after its word: `Log 23`. A key is its name in Label quiet beside the action:
`Search  Ctrl K`, never in a box. On a Mac, `⌘` is not in the family: the label says `Cmd`.

### 6.19 Data

Charts are **content** when the data is the subject: Ai's ```chart blocks, Shootout's ratings and ranges, the misplay
chart, World's boards. They are drawn in ink, in named files (§13). Where a chart was decoration — the builder's slides
box of bars — it becomes **numbers**, the guide's odds form: a row's name, its count quiet, its percentage right (board
`01-builder`, "Share of the deck").

## 7. The shell, the bars and the pages, in brief

The boards are the authority; these are the rules they follow.

- **The bar** (2 lines, 48): the page's numeral (Label) and name (Text) from the margin; the page's own subject (the
  deck's name in Title) from the deck's pane edge, so the title and the deck below it start on one edge; actions on the
  right, in groups two gutters apart (`Undo Redo History`, `TCG OCG Genesys`, `Import… Export… Picture…`, `Auto save
  Saved`), Ai's face, `Full screen`. The bar has no rule under it; the page's first line starts directly under the bar, the bar's words and the page's a line and a half apart.
- **The rail** (2 modules): the pages as numerals in Label and names in Text, the current page in Medium; it still folds
  away and comes out *over* the page.
- **The phone**: the bar (title, `Undo`, `More`), the deck, the dock with `Cards  Groups` and the search, the tab bar of
  words along the bottom on a ground of paper (`Builder Decks Duel Prep More`, the current page in Medium).
- **Every page** puts its subject in the bar at the deck's edge and its body on the modules. Boards: `01`–`10`.

## 8. The family cursor — open for kai (`21-focus-cursor`)

Crop caption is four trim marks round a point, framing what is under it, with a caption in an ink block. In a system with
no boxes it carries more than it did: **it is hover** (§6.3), **it is the tooltip** (§6.9), and it can be **focus**
(§6.6).

- **A · Kept as it is** (recommended). The marks are the pointer, not chrome. The caption keeps its ink block, the one
  block in the app, because it must read over card art.
- **B · Kept, its caption as bare words**, drawn in difference like the marks. Lighter; over card art it reads worse.
- **C · Dropped**: the system arrow. Nothing then says what a press will do before it is made, and hover has no carrier:
  every control would need a hover state of its own, which in a system of words means recolouring words (§6.3's
  shimmer). If kai drops it, focus is §6.6's arrow, and hover recolours an action from ink to Medium.

Either way the caption's type becomes Label (12 Medium, no capitals); `CropCaption`'s arithmetic is unchanged.

## 9. Light, Dark and Material

- **Light** is `paper = #FFF`, `ink = #000`; **Dark** is the exact inversion, as Master UI's Paper and Ink are. High
  contrast moves `quiet` and `veil` in both (§4). Boards: every screen `-light` and `-dark`.
- **Material is open until kai says what it means.** The three readings, and what each does to the tokens:
  1. **A translucent system material** (macOS's vibrancy, Windows' Mica and Acrylic): `paper` becomes the window's
     blurred backdrop on the desk; `veil` a thicker material. It needs platform work on each OS (Compose cannot blur what
     is behind the window; a native view under the canvas can), it is not available on Linux or the web page, and words
     on a moving backdrop need a contrast floor that `quiet` may not meet.
  2. **A physical surface drawn in the app** (paper with a grain, a mat, card stock): `paper` becomes a texture drawn
     once and cached; `ink` stays. Portable everywhere, no per-OS work; it bends "no fill" for the page's ground only.
  3. **The system's dynamic colours** (Android's Material You, the accent of macOS and Windows): `paper` and `ink` take a
     tinted pair from the system; `quiet` and `veil` derive from them. Cheap on Android, partial on the desk, and it
     brings colour into chrome, which Neue UI otherwise has none of.
  The tokens are a struct (`NuColors`) chosen by `look` (§14), so a third look is a third constructor and nothing else in
  the kit changes, whichever kai picks. The Settings board shows `Material` as the third choice, its words saying it
  waits for kai.

## 10. Accessibility

- **Contrast**: ink 21 : 1; quiet 6.2 : 1 (light) and 7.8 : 1 (dark); nothing is set fainter than quiet, and nothing in
  quiet below 12 Medium. `NeueUiLawTest` computes each token over its paper as `MasterUiLawTest` does today.
- **A focus the keys can see**: §6.6, ink at 2 dp, 3 : 1 or better against the page and against a card (the marks are
  drawn in difference, and over a card in paper with an ink edge, as today's `emphasis`).
- **Targets**: 24 × 24 minimum on the desk (WCAG 2.5.8), 48 × 48 to a finger (`TouchMetrics`, unchanged); a word's hit
  area is its line, not its letters.
- **Names**: with icons gone, every control's accessible name is its visible words (WCAG 2.5.3, label in name). The
  cursor modifier stays the semantics node; `label`, `reason` and `value` keep their meanings; the kit says each
  control's role and state (`selected`, `toggleable`) as now. `ScreenReaderTest` holds the new kit as it holds the old.
- **State is never weight alone**: chosen is Medium *and* ink against quiet, and `selected` to the screen reader.

## 11. Content keeps its look

These are content, not chrome, and Neue UI does not touch how they look:

- **Cards**: art, the holographic foil (`Foil.kt`, `Holo.kt`), names in foil, the card back, limit and failing marks on a
  card (`CardMarks`), the carried card's lean.
- **Group markers** (`GroupMarkers.kt`): a group's colour, kai's exception, wherever a group is marked.
- **Ai's face** (`AiAvatar`, `AiMark`), **Chessy** and everything of hers (`ChessyInk`, `TakeoverInk`, `GiftInk`,
  `PetToysInk`), the dice and the coin.
- **Slides' content** (`SlidePaint`, `SlideColors`), **the reader's guide** (frame A, its own law tests), **the World's
  paint** (`WorldPaint`, `IconPaint`: Ai's computer, drawn as a picture of one), **zen's shadows and glow**
  (`ZenShadows`), **charts of data** (§6.19), the QR code.

## 12. The four things kai chose by name that are lines or frames — open for kai (`22-kai-choices`)

The coordinator's instruction until kai answers: the rule governs chrome; these stay as they are on the screen boards,
and the alternatives are boarded beside them.

| | As it is (on the screen boards) | With the rule applied | Recommended |
|---|---|---|---|
| **The frame round a selected card** | framed outside its edge in paper and ink, standing up | stands up (lifted, `DeskLean`), its name said in the row over the deck: `Selected  Lovely Labrynth…` | the lift with its name (B); the frame is honest too |
| **Group outlines and name tabs** | a 5 px outline in the group's colour in the gap, the name on a tab in that colour | **B**: the name in Label over the piece with a 12 dp marker of its colour before it; the whole gap separates. **C**: the name alone, no colour on the deck | **B** — the colour is kai's exception and stays as a marker; kai asked twice for a *wider* outline (1.0.17, 1.0.18), so A is an honest answer |
| **The duel's zones** | 1 dp outlines | **B** corners only; **C** nothing — an empty zone is space, named in quiet only where a carried card may go | **A, kept**: the table is a picture of a mat (content); a zone you cannot see is one you cannot drop on |
| **Ai World's windows** | an ink title bar, a 3 dp keep-out edge | the title as words, windows tiled, never overlapping | **A, kept**: kai asked for "a simulation of a computer desktop"; windows overlap, and overlapping windows need an edge. Its taskbar and launcher follow Neue UI |

## 13. `NeueUiLawTest` — what replaces `MasterUiLawTest`

It reads the same sources (`app/neue/src`, `app/table/src`, `app/guest/src`, every source set) and refuses, outside the
files named for content (§11; the allow-lists are the content files by name, as today's `colourAllowed`):

| Law | Refuses |
|---|---|
| no boxes or lines | `.border(`, `BorderStroke(`, `drawRect(`, `drawLine(`, `drawOutline(`, `drawPath(`, `drawRoundRect(`, `drawCircle(`, `drawArc(`, `HRule(`, `VRule(` |
| no fills | `.background(` with anything but `Nu.colors.paper` or `Nu.colors.veil`, and those only in the kit's grounds (`kit/Grounds.kt`) |
| no icons | `ImageVector`, `Icons.`, `MuIcon(`, `painterResource(` for chrome; `Icon(` |
| one family | a `FontFamily` that is not the kit's; `FontFamily.Monospace`; JetBrains Mono |
| two weights | any `FontWeight` but `Normal` and `Medium` |
| three sizes | a `fontSize =` or `.sp` literal that is not 12, 14 or 20; a `TextStyle(` outside `NuType` |
| two fills, one quiet | any colour but the `NuColors` tokens; `ink.copy(alpha` and `.copy(alpha =` on a token in chrome |
| no capitals for emphasis | `.uppercase()` on words the kit draws (`Micro` is gone) |
| the old law, kept | radius, shadow, blur (but `ZenShadows`), gradient, colour literal, Material, `spring(`, animated movement in chrome and in `world/` (but `DeskAvatar`), `Thread(` |
| contrast | every token over its paper, both looks and High contrast: ink ≥ 7 : 1, quiet ≥ 4.5 : 1; no words in a fainter token |

`ScreenReaderTest` moves to the new kit unchanged in what it asks. The guide's own laws (`BookFrameATest`,
`BookLayoutLawTest`) are untouched.

## 14. Tokens in code, and the migration map

The new theme lives where Master UI's does (`app/table/src/commonMain/kotlin/com/kaiharimoto/neue/theme/`), so the
Lounge's web page takes it too. Names are `Nu*`.

| Master UI | Neue UI | Note |
|---|---|---|
| `MuColors(paper, ink, ink70, ink45, ink25, ink12, ink06, overlay, isInk, high)` | `NuColors(paper, ink, quiet, veil, selection, isDark, high)` | `ink70` → `ink`; `ink45` → `quiet`; `ink25`, `ink12`, `ink06` → nothing (their users go); `overlay` → `veil` |
| `MuColors.of(ink, high)` | `NuColors.of(look, high)` | `look` = Light, Dark (Material later) |
| `MuType` (8 sizes, Inter, Mono, micro caps) | `NuType.label`, `.text`, `.textMedium`, `.title` | Instrument Sans; tabular by default |
| `MuSpace` | `NuGrid.unit` (4), `.line` (24), `.module` (104), `.gutter` (16), `.margin` (24 / 16), `.pane` (32) | |
| `MuShell.top`, `.rail` | `NuGrid.bar` (48), the rail = 2 modules (224) | |
| `MuMotion` | `NuMotion.FAST` (120, the veil) | `animatedColor` goes |
| `MuTheme(ink, high)`, `Inverted` | `NuTheme(look, high)`; `Inverted` goes | inversion was emphasis; Medium is |
| `MuButton` (4 variants × 3 sizes, icon, arrow, toggled) | `Action(label, onClick, primary = false, toggled = false, opens = false, goes = false, enabled, reason)` | PRIMARY → `primary`; the rest → plain; `opens` adds `…`, `goes` adds `→` |
| `IconButton(icon, label)` | `Action(label)`, or `Glyph("↑", label = "Move up")` | the label it already had for the cursor becomes its words |
| `MicroLink` | `Action` | |
| `MuInput` | `Field(label?, value, placeholder)` | no underline |
| `MuSelect` | `Choice.menu` (§6.5 B) | |
| `Segmented`, `WordToggle`, `MuTabs`, `Tag` | `Choice.row` (§6.5 A) | |
| `MuSwitch`, `MuCheckbox` | `Toggle(name, on)` — `On  Off` in forms, the word itself in bars | |
| `MuSlider`, `Stepper` | `Amount(value, step, range)`: `−  82%  +`, a drag on the number scrubs, the wheel and keys step | |
| `MenuColumn`, `MenuRow`, `MenuEntry` | `Menu(entries)` on a ground (§6.9) | `MenuEntry` keeps its fields; `separatorBefore` → half a line |
| `MuDialog` | `NuDialog` (same parameters) | the box goes; the veil stays |
| `MuDrawer` | `NuDrawer` | |
| `Tip` | the cursor's caption; `Tip` stays as an API and draws there | |
| `ToastBox` | `Note` on a ground | |
| `Badge` | a figure in Medium | |
| `Kbd` | `Keys("Ctrl K")` in Label quiet | |
| `HRule`, `VRule` | space | deleted |
| `Progress`, `Meter`, `Hatch`, `Breathe` | `Working(words, figure)` | deleted |
| `SectionTitle`, `Strip`, `Stat`, `FieldLabel` | `Label`, `Title`, `Figure` | |
| `MuText`, `Micro`, `Mono`, `Numeral`, `H1`, `H2`, `Body`, `RowText`, `Small`, `Help`, `Hint` | `Words(text, medium, quiet)`, `Label`, `Title` | `Micro` and `Mono` go (capitals and monospace) |
| `Icons`, `MuIcon`, `Mark` | words; the app's mark stays the window's and installer's icon only | |
| `FamilyCursor`, `CropCaption`, `cursor(…)` | unchanged API; the caption's type becomes Label (§8) | |
| `muClickable`, `onPointer`, `keepsPresses`, `onContextMenu`, `TouchMetrics`, `Overlays`, `AnchoredBox` | unchanged | the grammar is not a look |

**Source compatibility.** The `Mu*` names stay compiling through the migration as forwarders onto the new kit (deprecated),
so the performance and operator branches, which touch the kit, merge without edits; they go in the last slice
(`PLAN.md` §2).

**Stored preference.** `NeuePreferences.theme` is an enum (`PAPER`, `INK`); an older build reading a third value would
fail to decode the whole document and fall back to every default. So the look is **a new field**, `look: String =
"light"` (`light`, `dark`, later `material`), synced, described in `AiSettings`; `theme` stays and is written as the
nearest of the two (`PAPER` for light, `INK` for dark, and for Material whichever its own fills are), so an older build
reads a sensible theme. `OldDataTest` holds both shapes. Present's stored theme ids (`paper`, `ink`, named "Master UI"
and "Master UI Dark" in the editor) keep their ids; only their display names may change.
