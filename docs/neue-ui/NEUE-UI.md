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

**Status**: Phase 0. kai answered the three open questions on 2026-12-07: **Material** is an in-between version, a
coloured, animated pixel ground, designed in a round of its own (§9 is its brief); **the rule is for chrome only** — the
marks on cards and play surfaces stay, redrawn to sit quietly (§12); and **a new cursor**, a triangle with a bare
caption, replaces Crop caption (§8).

---

## 1. The laws

1. **Nothing in chrome is a box, line, border, rule, bar, frame, fill, tint, shadow or icon.** Chrome is everything the
   app draws that is not content (§11). Its only marks are letters.
2. **One family, two weights.** Instrument Sans, Regular 400 and Medium 500. No other face in chrome but chessy's line
   (JetBrains Mono, §15); Inter only as the
   fallback for what the family lacks (§3.4). No bold, no italic, no capitals for emphasis.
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
- **Panes are whole modules.** At 1920 × 1080: the rail 232 (two modules and a half gutter; kai, 2026-12-08: the spec
  follows the code), the pool 3 (344), the Groups panel 2 (224), the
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
Import, Export, Picture, Search, Filters…, Hide, Settings, Full screen, Delete, Edit. Two conventions carry what an
icon's shape carried:

- **`…` after an action that asks before it acts**. Examples include `More…`, `New group…` and `Set 1…`.
  Keep repeated toolbar verbs plain. Builder uses `Import`, `Export` and `Picture`. Chat uses `Teach`, `About you` and `Picture`.
- **`→` after an action that goes somewhere else**: `All decks →`, `Open in the Duel →`.

**Glyphs that are type** may stand alone where a word would be absurd: `← ↑ → ↓` for direction (move a group up), `×`
for close and remove where the row names what goes, `+ −` beside a number that steps, `‹ ›` for previous and next, `·` as
a separator. They are characters of Instrument Sans, set at the size of the words round them, and the cursor and screen
reader name them (`label = "Move up"`). Instrument Sans has `→ ← ↑ ↓ ↗ × · • … – — − ‹ › « »` and has **no** `✓ ✕ ★
⌘ ⇧ ● ■ ▲ ▼ ½`: those are words now (`Done`, `On`, `Ctrl`, `Shift`), or come from Inter through the fallback in content
only (card names).

**Where a word cannot fit**, move the action into **More**. Keep Guide available on the Builder bar at every width,
including when Ai is off. The title bar uses the type glyph `↗` for Full screen and turns it inward for Leave full screen.
Both states have a plain-language label for the pointer and screen reader.

### 3.4 Fallback

Instrument Sans lacks some characters card names use (☆ ★ Ω α) and some text uses (● ≥ ≤ ½). **In documents** (the PDFs,
`BookType`) the app embeds Inter for them, per character. **On screen** Compose has no fallback from one bundled family to
another (found in slice 1): the desk and Android fall back to a system font, and **the Lounge's browser page, which has no
system fonts, would draw an empty box**. Slice 2 settles it with a test that lists every character the pool's card names
use that Instrument Sans lacks, and either adds them to the bundled cuts (a subset of Inter's glyphs merged in by
`tools/fonts/instrument_sans.py`, so the family is one font) or proves the list empty in the strings chrome draws.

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

- **No token assumes the ground is flat or one of two extremes.** Light and Dark are two *grounds* that happen to be
  flat; Material (§9) is a third that is not. So every token is defined against the ground's luminance band, not against
  white or black, and nothing in chrome samples the ground's colour or draws its own behind type. The veil and the
  menu's ground are the ground's own states (`recede`, `hold`, §9.2), which a flat ground draws as paper.
- **The ramp is gone.** `ink70`, `ink45`, `ink25`, `ink12` and `ink06` existed to draw secondary words, outlines,
  hairlines and washes; outlines, hairlines and washes are gone, and secondary words are either ink (Regular) or quiet.
  `INVENTORY.md` §1 counts 287 uses of `ink12`/`ink06`: each was a line or a fill.
- **Why 62 %.** Quiet carries words, so it must clear 4.5 : 1 with margin on both fills (6.2 : 1 on white, 7.8 : 1 on
  black). It is never used below 12 Medium, so the smallest quiet words are 12 Medium at 6.2 : 1.
- **Disabled is quiet**, as unchosen is. They are told apart by place and by what the cursor says: an unchosen option
  stands among its siblings and the cursor's caption names it; a disabled action shows the cursor's not-allowed state
  and says why (`reason`). In a set of options a disabled one is rare; it keeps the quiet and says why on hover.

## 5. Motion

Unchanged where it matters, simpler where it does not:

- **Cards move** — `DeskLean`, the carried card's tilt and lift, the deck making way, zen — exactly as now.
- **Material's ground** (§9.2) is kai's one exception beside the cards. It keeps to the budget for motion that is meant
  to be there, `docs/PERFORMANCE.md` §1 ("The budget for motion that is meant to be there"): it waits on
  `Ambient.awaitAwake()`, steps at most 15 times a second, costs at most 2 ms a step, draws in its own `graphicsLayer`,
  allocates nothing native per step, yields to card work, and can be turned off. That document is the authority; this one
  does not restate its numbers.
- **Nothing in the kit asks for a frame at rest** (`restFps: 0`, `tools/budgets.json`), and the cursor asks for none
  while the pointer crosses a page whose cards are still (§8).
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
**48 × 48 to a finger** (`TouchMetrics`, unchanged). The cursor's caption names it on hover (§8). Nothing else marks it: the page
has few enough words that a verb at the end of a line reads as a press, as a link does on a page of text.

### 6.2 Ranking actions

Master UI had four variants (PRIMARY, SECONDARY, SUBTLE, GHOST). Neue UI has two: **the one to press is Medium**, and it
stands **last** on its line (rightmost, the guide's reading order ends there); the others are Regular. A dialog's foot is
`Cancel   Add the opponent`. A bar has at most one Medium action that is not a toggle (Save when there is something to
save: `Save` Medium; `Saved` quiet).

### 6.3 Hover

**The cursor's caption says what a press would do** (§8): over an action it appears beside the triangle, bare type, the
verb and its key (`Export the deck · Ctrl E`). The word itself does not change: a hover that recolours words makes a row
of verbs shimmer as the pointer crosses it. On a touch screen there is no hover, as now.

### 6.4 Pressed

The cursor's triangle turns hollow while the button is held. A finger's press shows nothing until it lifts (haptics stay
for hand events only, `DeskFeel`).

### 6.5 Chosen, on and off — two honest ways (`20-selection`)

- **A · Weight and tone (recommended for up to five options).** Every option in view and in its place; the chosen one in
  **Medium ink**, the rest **Regular quiet**: `As is  Fitted  Separate`, `TCG  OCG  Genesys`. A toggle in a bar is the
  same word in the same two voices: `Groups` Medium = on, `Side` quiet = off. Costs width, never a press.
- **B · The chosen alone, the rest one press away.** The row shows the value with `…` — `Fitted…` — and a press opens the
  others as a menu. Costs a press, saves width. **Right for six or more** (the lens's tabs, palettes) **and for the
  phone's rows.** This is today's `MuSelect`, without its box.

To keep the layout still, each option reserves its **Medium** width, so choosing never shifts its neighbours. The
width comes from **one measurer with a cache keyed by word, size and weight** (`NuType.widthOf`), filled once per word
and read on every composition after; no option is laid out twice. Opening a page, a dialog or a menu is measured before
and after the kit (PLAN slice 2) and must not get slower. In forms
(Settings, dialogs) a switch is its name and two state words: `Auto save   On  Off`. The screen reader hears
`selected` / `on` (semantics, as now).

### 6.6 Focus — the keyboard's place (`21-cursor`)

**The cursor's triangle, small, in the margin, pointing at the control the keys are on.** One shape for "this is what
acts", pointer and keys alike: the pointer's triangle is where the mouse is, the focus triangle stands still before what
the keys will press, and steps when they move. It is drawn by the cursor layer (one node, not one per control), 8 dp
wide, ink, in the gutter before the control's words or, in a row of words, under the word's first letter. It never
moves by itself; it steps. The duel's focus ring (`DuelFocus`) becomes the same mark at the focused card's corner.

It is seen at 3 : 1 or better against the page and against a card (WCAG 2.4.7): ink on paper, and over a card paper with
an ink edge, as the triangle is (§8).

### 6.7 Disabled, and why

Quiet, and the cursor's not-allowed state: the triangle at half strength with the `reason` as its caption, in quiet
(unchanged hooks: `cursor(reason = …)`, `explainsWhenDisabled`). The screen reader hears "unavailable" and the reason.

**To a finger**, with no cursor, a disabled action and an unchosen option look alike (both quiet). So a **tap on a
disabled action says its reason** as a note (`LocalReasonNote`, which `explainsWhenDisabled` already raises), and nothing
else happens; a tap on an unchosen option chooses it. Every disabled control that a finger can reach carries a `reason`
(the law test checks `enabled =` without `reason` in touch-reachable kit calls). Where the two could stand side by side
— a row of options with one unavailable — the unavailable one is written out of the row and its reason said under it
("Genesys · needs a Genesys list"), never left quiet among quiet siblings. The phone boards hold no such row.

### 6.8 Choosing one of many: selects and menus

A select is its label above and its value with `…` (§6.5 B). It opens a **menu** (§6.9) under the value, the chosen
entry in Medium.

### 6.9 Over the page: menus, tips and notes stand on paper

**Paper is the only ground.** A menu, a tooltip, a note (toast) stands on a ground of paper reaching one line's padding
(16) past its words, with **no edge**: over the page it is invisible, and the menu's words simply appear on a page
cleared for them; over cards it is the page coming through. Entries are lines of 24 (48 to a finger); groups of entries
are half a line apart; a key or a hint stands right in Label quiet. The entry under the pointer is the one the cursor's
caption names; the entry the keys are on has the focus triangle (§6.6).

The alternative, boarded as `23-menu-veil`: a menu over the **veil**, the whole window receding as for a dialog.
Clearer, heavier, and it hides the card the menu is about. **Recommended: the ground** (`05-menu`). On Material the
ground is the ground's own `hold` (§9.2), never a patch of paper.

**Tooltips** move into the cursor's caption on the desk (§8): one place beside the pointer for words about what is
under it. Where the cursor steps aside (a native field's menu), the tip stands on paper. A tip near the window's foot opens
above, as now.

### 6.10 Interrupting: dialogs and drawers

A dialog is **words on a paper field** (kai, 2026-12-08): its title in Title, its words in Text, its fields with labels
above, its actions at the foot on the right, the one to press last and in Medium. The veil makes the page recede to 12 %,
and the dialog stands on an **opaque field of the paper colour**, a margin wider than its words — **no edge, no shadow, no
radius**, so a busy page (the duel's zones, a full deck) never runs through its words. (On Material the veil is the
ground's own `recede`, §9.2, and the field is `hold`.) It is laid on the grid — its words five modules wide (584) by
default, centred on the window's modules, its top on a line. Esc, Back and a press on the veil close it, as now
(`Overlays.dialogs`). A drawer stays words over the veil, from the window's right edge, a whole pane wide (kai, 2026-12-08:
the drawer keeps its veil; the paper field is the dialog's alone).

### 6.11 Fields — where to type

A field is **its label above (12 Medium) and its value (Text) on the line below**, on the field's hit area — the whole
line. Empty, the value is a **placeholder in quiet** that says what goes there ("Search 14,709 cards"). Focused, the
**caret** is the field's one mark; the cursor's text state (a caret the height of the type) shows where a press will
type. No underline: the label above and the placeholder or value below are the field. A multi-line field (the Ai
composer) is the same, growing by lines.

**A value that cannot be typed into is told apart at rest by type and spacing alone** (the rule for forms, 2026-12-08;
board 08 is silent, so this is the rule): an editable value stands **in Text on its own line under its Label**, as above;
a value that is only shown (a date worked out, days left, a count) is **set in Label, in its row**, beside the words it
belongs to (Prep's countdown: `Decklist due · 2026-12-18 · in 10 days`). Nothing else marks the difference: no box, no
tint, no icon.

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

**The cards stay still during a drag.** Keep the measured slots and group order from pickup. Scrolling moves
the grid origin. Show the insertion edge in ink on paper and name the destination above the deck. In Fitted and
Separate, mark the edge of the whole copy set. A refused group stays refused through the gap. Apply the marked
order once on release. See [the builder review](phone-review.md) for mouse and touch checks. The duel's zones are §12.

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
  right, grouped by purpose. Builder has `Guide`, `Undo Redo History`, a single format menu (TCG, OCG or Genesys),
  `Import Export Picture` and `Auto save Saved`, followed by Ai's face and Full screen. Within a group the actions' own
  padding separates them. The bar has no rule under it.
- **The rail** (2 modules): the pages as numerals in Label and names in Text, the current page in Medium; it still folds
  away and comes out *over* the page.
- **The phone** has the bar (title, `Guide`, `Undo Redo` when space permits, `More…`), the deck, the dock with `Cards  Groups` and the search, the tab bar of
  words along the bottom on a ground of paper (`Builder Decks Duel Prep More`, the current page in Medium).
- **Every page** puts its subject in the bar at the deck's edge and its body on the modules. Boards: `01`–`10`.

## 8. The cursor: a triangle with a bare caption (`21-cursor`)

kai, 2026-12-07: *"We'll make a new cursor, a triangle, that will still have captions but no box around the caption so it
aligns with our new UI."* It replaces Crop caption (`core/input/CropCaption.kt`, `neue/cursor/FamilyCursor.kt`,
`docs/master-ui/CURSOR.md`); its own spec, `docs/neue-ui/CURSOR.md`, comes with slice 2. The hooks stay —
`Modifier.cursor(…)`, `cursorPointer(…)` with `caption`, `label`, `reason`, `value`, `showsWords`, `emphasis` — and their
labels stay the screen-reader names.

**The triangle is the system's own cursor where that is clean** (the coordinator's ask, 2026-12-07): a custom cursor
image per state — solid, hollow, half strength, the caret, the two triangles — set on the window by the platform, so a
pointer moving over a page whose cards are still asks the app for **no frames at all**; the app draws only the caption.
Today the family cursor is drawn by the app and every pointer move repaints the whole window (`docs/PERFORMANCE.md`).
Slice 2 checks each platform honestly — Windows, macOS and Linux (alpha at the edges, HiDPI scale, the size limit), Android
with a mouse, the browser (a CSS cursor image) — and records the pictures in `CURSOR.md`. Where a platform's cursor is not
clean, the triangle is drawn by the app in the cheapest way (one cached path, in an overlay layer of its own that
re-records alone), and `CURSOR.md` says so.

**One drawing for every ground**: a solid isosceles triangle, 16 dp tall and 11 dp wide, its tip the hotspot, leaning 20°
left as a pointer does, **in paper with a 1 dp ink edge** — legible on paper, on ink, on card art and on Material's
mid-tones, where `difference` would not be (and a system cursor cannot blend in difference). No trim marks, no frame
round the target, no box round the caption.

**The caption.** Label (12 Medium), never boxed, in ink on a flat ground and in paper with a 1 dp ink edge round each
glyph over a card, a picture or a ground that is not flat. **It stands by the target, not by the pointer**: placed at the
target's foot when the pointer enters it, and moved only when the target changes, so a pointer crossing a word redraws
nothing. A wide target (a card, a pane, a list row) places its caption by the pointer **in steps** — redrawn only when
the pointer has moved a whole line (24 dp) from where it was placed — never tracking it frame by frame. It flips left near
the window's right edge and above near the foot, and never leaves the window.

**The measure**, written into `CURSOR.md` and proved in the studio: the frames asked for while the pointer crosses
Settings (a scripted sweep, `FrameAskers` naming who asks), before and after. The target is **zero frames** for a sweep
that crosses no target, and **one frame per target entered** for one that does.

| State | Triangle | Caption |
|---|---|---|
| **At rest** (nothing to press) | solid | none |
| **Over a target** | solid | what a press will do, and its key: `Export the deck · Ctrl E`; over words that already say it, the key alone, or a fuller sentence |
| **Pressed** | hollow (its 1.5 dp outline) | the caption stays |
| **Disabled** | at half strength | the `reason`, in quiet: `Nothing to redo` |
| **Carrying a card** | hidden: the carried card is the pointer | the drop's words (`DuelDrop`, the deck's): `Into the Side Deck` |
| **Over text** | a caret the height of the type, capped by a small triangle | `Edit` until the field has focus |
| **Resizing** | two triangles pointing apart along the axis | the name and the live value: `Pool · 3 modules` |
| **Busy** | solid | `Working 48%` |
| **Focus** (§6.6) | a small triangle in the margin, pointing at the focused control | none |

**Chessy's paw stays hers** (`CursorMode.PAW` in her room). The crash reporter keeps the system arrow. Where the
toolkit cannot hide the system pointer, the arrow stays, as now. `CropCaption`'s placement arithmetic (flip near the
edges, wide targets follow the pointer) carries over to the caption; its frame and arms go.

## 9. Light, Dark and Material

### 9.1 Light and Dark

**Light** is paper `#FFF` and ink `#000`; **Dark** is the exact inversion, as Master UI's Paper and Ink are. High
contrast moves `quiet` and `veil` in both (§4). Every screen is boarded `-light` and `-dark`.

### 9.2 Material — the brief

kai, 2026-12-07: *"A fully digital feeling pixel matrix in color but is subtle and not distracting that feels layered and
alive/animated, the idea is that users can choose between light dark and something inbetween, so we offer an option for
all users. We can hold a separate design session that calls for me to provide feedback and directions for proposals."*

Material is **the in-between version**: neither light nor dark, a coloured, digital pixel matrix as the ground, subtle,
layered, alive. Its proposals are a design round of their own with kai (the session on `claude/neue-ui-material`), which
ends in `docs/neue-ui/MATERIAL.md` (final for building, round five: Halftone, ambient Weather, pointer Part, Wake and
Light, kai's own colour; its code in `tools/neue-ui-material/` is normative); this branch builds it from that spec, as its
own slice after the pages and the builder's layout. Whether Material may relax `ink`'s 7 : 1 to 4.5 : 1 over its band is kai's to decide there;
until kai says, this section's 7 : 1 stands. **This system's type and grid are its
authority**: Material changes the ground, never the words, the sizes, the grid or the kit.

**Constraints every proposal meets** (engineering, not taste):

- **Body text keeps at least 4.5 : 1** over every state of the animation, at every point text can stand (and the quiet
  step its 4.5 : 1 as well).
- **Card art stays the strongest colour on screen.**
- **It does not distract**: slow, low-contrast motion, and **a still frame when the system asks for reduced motion**.
- **It is cheap**: it keeps to `docs/PERFORMANCE.md` §1's budget for motion that is meant to be there (cited in the
  never-do list below); it runs on a phone and in the browser (the Lounge's page); it is something a shader or a small
  tile can draw, and it states its frame budget, which the studio's `tools/budgets.json` then holds.
- **It is two new exceptions on kai's word** — motion that is not a card, and colour in the chrome's ground — so it lives
  in its own file (`neue/theme/MaterialGround.kt`, or a shader beside it) with its own entry in the law (§13), as the foil
  and zen's shadows have.

**The slots a ground fills.** The kit draws on a *ground*, not on white or black. Light and Dark are two flat grounds;
Material is a third. A ground provides:

| Slot | What it is | Light / Dark fill it with |
|---|---|---|
| `draw` | the ground itself, under everything, at its declared frame rate (0 for a flat ground) | paper, flat |
| `band` | the luminance range the ground stays within, everywhere and at every moment — **two figures**: the band itself, and the contrast `quiet` (62 %) keeps over it, which must still clear 4.5 : 1 | 1.0 / 0.0; quiet 6.2 : 1 / 7.8 : 1 |
| `ink`, `quiet` | the two word colours that clear 4.5 : 1 (ink 7 : 1) against every luminance in the band | black and black at 62 % / white and white at 62 % |
| `selection`, `caret` | the text field's two marks, from `ink` | from ink |
| `recede` | how the ground settles under a dialog, the palette or a drawer: **the ground's own quieter state** (slower, closer to one end of its band), drawn by the ground. **A dialog stands on a `hold` field over `recede`** (kai, 2026-12-08, §6.10): the field is the dialog's own paper, a margin past its words, never a scrim over the page. The Material session finds 92 % rather than Light's 88 % may be wanted there | the veil, paper at 88 % |
| `hold(rect)` | how the ground calms locally under a menu, a tip or a note: the ground's own still, even state inside the rect, with **no edge** | paper inside the rect |
| `still` | the frame it shows at rest (`Ambient`: unfocused, hidden or idle), for reduced motion, and while it yields to card work | itself |
| `budget` | its declared step rate (≤ 15 a second) and its measured cost a step (≤ 2 ms), held in `tools/budgets.json` | 0 and 0 |
| `isDarkish` | which way its band leans, for the content that needs to know (the foil's light, Chessy's ink) | false / true |

**What a ground may never do**: put a box, a scrim or a shadow behind type; draw an edge; break the budget for motion
(`docs/PERFORMANCE.md` §1: `Ambient.awaitAwake()`, at most 15 steps a second, at most 2 ms a step at 1920 × 1080 in
software, its own `graphicsLayer`, nothing native allocated per step, still while a card is carried, a list scrolls or
the deck re-fits, and a setting that turns it off besides reduced motion); draw anything inside the deck's cards.
**Chrome never samples the ground**: it is handed `ink` and `quiet` and sets its words in them. Whether a ground takes
its hue from the cards near it is a matter of taste for kai's Material round, not a rule here; if it does, it is
**handed a small cached texture** (for example the cards' light) that is rebuilt only when the layout settles — never
per frame, never during a scroll, a drag or the wheel's re-fit.

**What a proposal shows** (for kai): the ground animated, with a real screen of the app laid over it in this system's
type — the builder at desk size and a list page at phone size — its `recede` under a dialog and its `hold` under a menu,
its still frame, its frame budget, and the contrast of `ink` and `quiet` measured over its band.

The tokens are a struct chosen by `look` (§14); Material is one more constructor and its ground, and nothing else in the
kit changes. Settings offers Light, Dark and Material; Material appears there when it is built.

## 10. Accessibility

- **Contrast**: ink 21 : 1; quiet 6.2 : 1 (light) and 7.8 : 1 (dark); nothing is set fainter than quiet, and nothing in
  quiet below 12 Medium. `NeueUiLawTest` computes each token over its paper as `MasterUiLawTest` does today.
- **A focus the keys can see**: §6.6, the focus triangle in ink, 3 : 1 or better against the page and, in paper with an
  ink edge, against a card.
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

## 12. Marks on cards and play surfaces stay, redrawn to sit quietly (`22-play-marks`)

kai's answer, 2026-12-07: the rule is for chrome. Bars, panels, buttons, inputs, menus, dialogs and tables obey it. The
marks on cards and play surfaces stay, redrawn to sit quietly with the new style:

| | Master UI today | Redrawn for Neue UI |
|---|---|---|
| **The selected card** | framed outside its edge in 3 dp of paper and 1 dp of ink, standing up | stands up as now (the lift is `DeskLean`'s); **one 2 dp ink line, 4 dp outside its edge**, no paper ring — a single line, the weight of the triangle's edge |
| **Group outlines** | 5 dp in the group's colour, in the gap round each piece | **3 dp** in the group's colour, hugging the piece, so the whole gap round it is space again; the colour is the group marker's (kai's exception) |
| **Group name tabs** | a block of the group's colour rising from the piece's top edge, its name in micro caps | **the name in Label (12 Medium), sentence case, on a tab exactly its words' height (16) and its words plus 6 each side**, standing on the outline; letters black or white by the colour's luminance, as now |
| **The duel's zones** | 1 dp outlines; names (Banished, Extra) in micro caps | **1 dp outlines in quiet**, their names in Label quiet, sentence case; the chain's well and its words in the Neue type; the ATK/DEF plate in Text Medium on the card's foot (a mark on a card) |
| **Ai World's windows** | an ink title bar, a 3 dp keep-out edge, micro-caps title | **the ink title bar keeps**, its title in Label, sentence case; **a 1 dp ink edge** in place of the 3 dp keep-out band; the taskbar and launcher are chrome and follow Neue UI |

They are content in the law (§13): drawn in named files with their own allowances.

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
| two fills, one quiet | any colour but the `NuColors` tokens; `ink.copy(alpha` and `.copy(alpha =` on a token in chrome (a receiver the file declares with a type that is not a colour, a slide element's state, is no colour) |
| no capitals for emphasis | `.uppercase()` on words the kit draws (`Micro` is gone) |
| the old law, kept | radius, shadow, blur (but `ZenShadows`), gradient, colour literal, Material, `spring(`, animated movement in chrome and in `world/` (but `DeskAvatar`), `Thread(` |
| contrast | every token over its ground's band, every look and High contrast: ink ≥ 7 : 1, quiet ≥ 4.5 : 1; no words in a fainter token |
| Material's two exceptions | motion and colour in the ground only in `MaterialGround` (or its shader); its declared frame rate and its `still` are read by a test |
| the cursor | the triangle and its caption drawn only in `neue/cursor/`; no `drawRect` or box round a caption there |
| play marks (§12) | lines only in the named files: the deck's piece outlines and tabs (`builder/Pieces.kt`, `GroupMarkers.kt`), the selected card's line, the duel's zones (`DuelTable.kt`), World's windows (`WindowFrame.kt`, `WorldPaint.kt`) |
| content in chrome's tree | each in a file of its own, named with the laws its drawing needs and no other (the lead's ruling, 2026-12-08); a named file holds nothing else, and an allowance it no longer needs fails |

Since slice 8 the test refuses outright; the ratchet that counted breaches through slices 2 to 7 is gone. The content
named in chrome's tree, with what each may break:

| File | Draws | May break |
|---|---|---|
| `shootout/ShootoutCharts.kt` | the rule at zero or the base rate, an estimate's square and its 80 % and 95 % ranges, the turn's draw hollow, the agreement bar | boxes and lines |
| `mapper/MapperCharts.kt` | the boards' points by count, the training curves | boxes and lines |
| `ai/ChartMarks.kt` | a reply's chart: bars, lines, points, hatching, ink12 rules, the legend's swatches | boxes and lines, fills, alphas |
| `ai/ScoreCharts.kt` | Test scores' puzzle scale, the ladder's bar, the living doc's session bars and swatches | boxes and lines, fills, alphas |
| `duel/ReplayCharts.kt` | the replay's timeline and marks, the misplays' monthly bar | boxes and lines |
| `ai/EvalPictures.kt` | the decklist pictures Test scores shows a model, as a person's notes, photo or screenshot would be | boxes and lines, alphas, family, weights, sizes, capitals |
| `ai/reader/DrawingView.kt` | the reader's guide's pictures, painted from the book's drawings | boxes and lines, alphas, sizes |
| `prep/DecklistPdf.kt`, `pages/GuideExport.kt`, `ai/AiDocs.kt` | the PDFs, in the PDFs' fonts (JetBrains Mono for code) | family |
| `shot/ShotDesigns.kt` | the screenshot's picture: its filled planes | fills |
| `qr/QrCode.kt` | a QR code, black on white | boxes and lines |
| `art/CropMarks.kt` | the crop box, its veil and handles | boxes and lines, alphas |
| `CrashReport.kt` | the crash report, before and without the theme (held free of the kit and theme) | fills, family, sizes |
| `WindowIcons.kt` | the windows' icons for the system | icons |
| `shell/NeueMark.kt` | the app's basic mark (the screenshot's picture), from `mark.py`'s numbers | boxes and lines |

The cards' marks (`cards/CardMarks.kt`) also draw a position's glyph and an empty zone on a board Ai draws; the deck's
(`builder/Pieces.kt`) also the landing ring and the drop bar; Present's stage ground and blank screens, its style
diagram and its in-place text style are the slides' own paint (`present/paint/SlidePaint.kt`).

`ScreenReaderTest` moves to the new kit unchanged in what it asks. The guide's own laws (`BookFrameATest`,
`BookLayoutLawTest`) are untouched.

## 14. Tokens in code, and the migration map

The new theme lives where Master UI's does (`app/table/src/commonMain/kotlin/com/kaiharimoto/neue/theme/`), so the
Lounge's web page takes it too. Names are `Nu*`.

| Master UI | Neue UI | Note |
|---|---|---|
| `MuColors(paper, ink, ink70, ink45, ink25, ink12, ink06, overlay, isInk, high)` | `NuColors(ink, quiet, selection, high)` over a `Ground(draw, band, recede, hold, still, isDarkish)` | `ink70` → `ink`; `ink45` → `quiet`; `ink25`, `ink12`, `ink06` → nothing (their users go); `overlay` → `veil` |
| `MuColors.of(ink, high)` | `NuTheme(look, high)` picks the ground and its colours | `look` = Light, Dark, later Material |
| `MuType` (8 sizes, Inter, Mono, micro caps) | `NuType.label`, `.text`, `.textMedium`, `.title` | Instrument Sans; tabular by default |
| `MuSpace` | `NuGrid.unit` (4), `.line` (24), `.module` (104), `.gutter` (16), `.margin` (24 / 16), `.pane` (32) | |
| `MuShell.top`, `.rail` | `NuGrid.bar` (48), `NuGrid.rail` (232; kai, 2026-12-08) | |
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
| `FamilyCursor`, `CropCaption`, `docs/master-ui/CURSOR.md` | the triangle cursor (§8): `NeueCursor`, its placement arithmetic in core, `docs/neue-ui/CURSOR.md` | the `cursor(…)` hooks and their labels unchanged |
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

## 15. Chessy: `chessy`, lower case, an emoticon, set like a terminal (`24-chessy`)

kai, 2026-12-07: *"For chessy let's just remove the name and logo entirely, just have it as chessy (lower case) with a
japanese emoticon in a terminal style since shes a hacker."*

- **Where her name and her ears mark stand today** — `AiName` with `ChessyMark`, `ChessyTag` in the bar and in spots under
  104 dp, `ChessyGlitchName`, the panel's head, a reply's byline, Settings — Neue UI writes **`chessy`**, lower case, with
  an emoticon, in a terminal style. **The ears mark goes from chrome entirely** (`ChessyEars`, `ChessyMark` in chrome).
  **Her face stays** — in the chat box, her room, her copies, the takeover: that is not "name and logo", it is her
  (the coordinator's reading, told to kai).
- **Terminal style is a monospace face: JetBrains Mono**, the one face in chrome that is not Instrument Sans, held by the
  law to `chessy`'s line alone (and to code, which is content: §3.2). Sizes stay the system's: 14 in the bar and the
  panel's head, 12 Medium in a byline.
- **Four treatments for kai to pick** (board, Light and Dark, in the bar, the panel's head, a byline and the phone's bar):
  A bare `chessy (=^·ω·^=)`; B bare with a block caret; C a prompt, `chessy:~$ (=^·ω·^=)`; D a prompt with a block caret.
  On the phone's bar the prompt shortens to `~$ (=^·ω·^=)█`. **Recommended: D, still.**
- **The emoticon follows her mood.** Her twenty moods (`Expression`: Idle, Listening, Thinking, Working, Reading, Speaking,
  Found, Done, Waiting, Oops, Surprised, Wink, Sad, Sleeping, Waking, Delighted, Love, Shy, Angry, Crying) each wear one
  (`CHESSY_MOODS` in `boards/src/boards.py`, to move into core as `ChessyFaces` with a test), so the line says how she
  is. It changes only when her mood does: one frame each time.
- **Every glyph is JetBrains Mono's**, which the app already carries on every platform, the Lounge's browser page
  included (no system font is reached for). The emoticons are chosen from what it covers — `ω`, `·`, `•`, `°`, `º`, `˘`, `´`, `‿`, `×`, the
  block `█` and ASCII — and a test holds every emoticon and the caret to the face's map. It has **no** `･ ・ ≧ ≦
  ⌒ ♡ ♥ ☆ ★ ♪`, which most kaomoji lean on: those are refused, never fallen back to.
- **Still or moving.** Still is the recommendation: the caret drawn, never blinking. A blinking caret (530 ms on, 530 off)
  or a glitch on a mood change is ambient motion: it waits on `Ambient.awaitAwake()` and keeps `docs/PERFORMANCE.md` §1's
  budget, still at rest; both are on the board for kai.
- **Stored data: nothing is renamed.** `AiState.name` while she is the assistant stays `Chessy` in what is stored and in
  prose (a sentence that names her, the system words, her own lines), because prose is not chrome; only chrome writes
  `chessy`. Her persona key (`AiPrefs.persona = chessy`) is unchanged.


## 16. The app's icon is Ai

kai, 2026-12-07: *"the app itself's logo should be Ai, and toggle-able in settings to be the basic one if they don't like
it."* Then, 2026-12-08: *"top left corner doesnt need the logo. just 01 builder title is good, otherwise its redundant with
the ai icon. the app icon itself though should be Ai"*.

- **The corner has no logo.** The bar's left end is the page's numeral in Label and its name in Text, alone (`Shell.Place`),
  on every page and every form; Ai's face at the bar's other end (`AiBadge`) is the only mark in the chrome. The title took
  the logo's job: a press opens the index, or folds it, or with the index pinned goes to the Builder (1.0.89), captioned
  `The index` and named to a screen reader with what the press does (`01 Builder: Open the index`).
- **The app's icon is Ai's still mark** (the real traced art, `AvatarGeometry`, drawn by `docs/neue-ui/mark/make_mark.py
  --app`), in its own colour: it is an icon, not chrome. The window's icon, and with it the taskbar's (Windows, Linux) and
  the Dock's while running (macOS); the installers' icons (`.msi`, both `.dmg`, `.deb`); and the APK's launcher icon,
  adaptive, the face on paper inside the 66 dp safe zone, with a monochrome layer (its silhouette, the eyes cut out) for
  Android 13's themed icons.
- **No setting.** The `Logo  Ai  Basic` row left Settings on 2026-12-08. `NeuePreferences.logo` stays a stored field, read
  and written back as it was and never offered (`AiSettings.INTERNAL`; `OldDataTest` holds a stored `"basic"`).
- **With Ai disabled** (`AiPrefs.enabled` off, which hides every trace of Ai) the window's icon is the basic mark
  (`NeueMark`, `icons/neue.png`); the installed icons are fixed at install and stay Ai's.
- **The browser** (the Lounge's page): its favicon follows §17's mark.

## 17. One mark for outside the app

kai, 2026-12-07: *"I see the cori nawcq prep thumbnail sometimes for labrynth.info and our connector on claude. lets have
them be our new styling instead."*

- **The mark**: Ai's still mark, alone, on paper (Light) — no box, no border, no gradient — with, where there is room
  (the link thumbnail), the words in Instrument Sans: the deck's guide title in Title and `Neue Master Tool` as a label.
  One SVG source and PNGs at the sizes each place needs: favicon `favicon.svg` + 32 and 16 px; `apple-touch-icon.png`
  180 px; the link thumbnail `og.png` 1200 × 630; the connector's icon 512, 256, 128 and 64 px square.
- **The published page** (`core/site/SitePublish`, the book's HTML head in `BookHtml`): its head gains
  `<link rel="icon" href="favicon.svg">`, the PNG fallbacks, `apple-touch-icon`, `og:title`, `og:description`,
  `og:image` (absolute, from the site's address) and `twitter:card`; the asset files are written beside `index.html` in the
  same publish (the contents API, one commit per file, as the page is). **Publishing stays kai's click alone** (`SiteLawTest`).
- **Where the old picture comes from** (checked 2026-12-07): labrynth.info's head has no icon and no `og:image`, and
  `/favicon.ico` is a 404, so a previewer falls back to something else — most likely **the GitHub repository's own social
  preview** (`CORI-NAWCQ-Prep`), which GitHub serves for the repository, or a previewer's cache. **What kai's Update will
  replace**: the page's head and the asset files beside it, so previewers that read the page get the new mark. **What it
  will not**: the repository's social-preview image (a repository setting, Settings › Social preview, kai's to change or
  remove) and a previewer's cache (they refresh on their own schedule).
- **The connector's icon on Claude**: the asset and its sizes go to the coordinator; the operator session wires it into
  the operator's MCP server.
