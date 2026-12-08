# Neue UI · the builder's layout: design rounds

kai, 2026-12-08: *"next, let's focus on the layout of the deck builder."* These are proposals for kai to react to;
nothing here is app code. The rules they keep are `docs/NEUE.md` §3 ("every pixel of chrome is a pixel off every card"),
CLAUDE.md's builder rules, and `NEUE-UI.md`'s grid: panes in whole modules of 104 with gutters of 16, 32 between panes,
margins 24, the bar 48, the deck fitted and never scrolled.

**kai chose on 2026-12-08**: layout 2, One side column (*"Layout r1 · One side column · Desk 1920 × 1080 · groups on · pool
shown · inspector shown · Ai docked · ground Light · main card 95 (today 82)"*). The build spec is `../LAYOUT.md`; its
reference page is `layout-2.html`, with stills of every state in `layout-2/`.

## Round one (2026-12-08): where everything goes

`round-1.html` is one page: pick a layout (keys 1–5), a window (desk 1920 × 1080, laptop 1366 × 768, phone 412 × 916
upright), groups on or off, the pool, the inspector and Ai shown or hidden, and the ground (Light, Dark, or Material at
kai's settings, drawn by `tools/neue-ui-material/material.js`). The cards are the real lab deck in board 01's four groups:
Labrynth engine 22, Handtraps 6, Breakers 8, Rollback 4.

There is a notes field, and the settings line is copied the same way as the Material rounds. `window.layoutState` (also
`window.materialState`, the name the rounds used) has `get`, `set` and `onChange`. The state is `{ round, kind:
"builder-layout", layout, window, groups, pool, inspector, ai, ground, card, today, notes, edited }`, and an identical
`set` does nothing.

**Card width is measured, not drawn by eye.** The page fits the deck as the app does:
- One content width for every section; the main deck's rows decided by the deck.
- With groups on, Fitted's bands: every group a block of at most four rows, the blocks in bands a whole gap apart, a name
  over each band. Every block shape and every way of breaking the groups into bands is tried, and the largest card wins.
- The card width is solved so the whole deck is on screen.

**Today, as the app is** uses the app's own pane widths (`PaneBudget`, `NeuePreferences`: pool 440, inspector 400, the
Groups panel 288, 7 px rules). It measures **82 px** at 1920 × 1080, against **80** in Neue UI's slice-2 shot
(`origin/claude/neue-ui`, `shots/slice-2/builder-paper.png`). The app's band solver also weighs how blocks read, so its
card can be a little smaller than this page's.

### The five layouts

| | Layout | The pool | Groups panel | Inspector | Ai | Extra and Side | The deck's row | Phone |
|---|---|---|---|---|---|---|---|---|
| 1 | **Columns**, today on the grid | left, 3 modules | its own column, 2 modules | right, 3 modules | takes the inspector's place, 4 modules | below, 15 across | its own line | deck on top, dock below: Cards · Groups |
| 2 | **One side column** | left, 3 modules | top of the right column | under the groups in the same column, the card beside its words | the whole right column | below | its own line | the dock gains Card |
| 3 | **The deck first** | a layer over the deck from the left edge | a layer from the right | a layer at the right edge | a layer from the right | beside the main deck, 3 across and 5 down, a decklist sheet | in the bar where it fits | the deck fills the screen, 6 across; Extra and Side behind a switch; the rest a sheet from the bottom |
| 4 | **The pool as a shelf** | a shelf along the bottom: search, then one row of cards | top of the right column | bottom of the right column | the right column | behind a switch: Main · Extra · Side | its own line, with the switch | deck, shelf, groups |
| 5 | **One dock** | the dock's Cards tab | the dock's Groups tab | the dock's Card tab, taking it while a card is chosen | the dock's Ai tab, 4 modules | below | its own line | the dock with four tabs |

### The main deck's card, measured

Width in px (dp on the phone), the Extra and Side Deck's after the slash where they show.

**Groups on**, the pool and inspector shown:

| | Desk 1920 × 1080 | Laptop 1366 × 768 | Phone 412 × 916 |
|---|---|---|---|
| Today, as the app is | **82** / 45 | **33** / 13 | **35** / 25 |
| 1 Columns | 91 / 58 (+11 %) | 44 / 19 (+33 %) | 35 / 25 |
| 2 One side column | 102 / 75 (+24 %) | 58 / 38 (+76 %) | 35 / 25 |
| 3 The deck first | 128 / 86 (+56 %) | 86 / 57 (+161 %) | 61, Extra and Side behind a switch (+74 %) |
| 4 The pool as a shelf | 129, Extra and Side behind a switch (+57 %) | 79 (+139 %) | 37 (+6 %) |
| 5 One dock | 112 / 87 (+37 %) | 73 / 58 (+121 %) | 35 / 25 |

**Groups off**: today 104 / 49 / 38. Columns and One side column 112 / 57 / 38. The deck first 130 / 91 / 66.
The shelf 139 / 85 / 38. One dock 119 / 79 / 38.

**With Ai docked** (groups on): today 82 / 33, One side column 95 / 53, One dock 112 / 69.

What the numbers say:
- **The laptop is where today hurts.** At 1366 × 768 today's panes leave the deck 200 px, and a main-deck card is 33 px
  wide, an Extra Deck card 13. Every layout here more than doubles that except Columns, because Columns still keeps four
  panes side by side.
- **The deck first** gives the largest cards that keep Extra and Side in view. Its numbers do not change when a pane comes
  out, because the panes cover the deck instead of narrowing it.
- **The shelf's** large card comes partly from hiding Extra and Side. kai said in 1.0.38: *"I can't see the side deck
  cards anymore"*.

### My pick: 2, One side column

It keeps everything kai uses together in view (the pool, the groups, the card being read), moves nothing when the pointer
moves, and makes nothing a layer. It is a quarter larger at 1920 × 1080 (102 against 82) and three quarters larger on the
laptop (58 against 33), from one change: the Groups panel and the inspector share a column, the groups on top and the
card under them.

What it costs:
- The inspector's card is smaller: 140 px beside its words, against 232 above them.
- The Groups panel keeps its questions and groups. "Share of the deck" and the palette move into Groups' own menu.

**Runner-up: 3, The deck first**, when kai wants the cards as large as they can be. It is 56 % larger on the desk, 161 %
on the laptop and 74 % on the phone, and Extra and Side stay in view as a decklist sheet. But the pool and the card cover
the deck while you search and read, which is the builder's main loop. It suits a person who mostly arranges and studies
a deck, and less one adding cards to it.

### For kai to decide

1. The layout, or a mix of two: for instance One side column on the desk and The deck first on the laptop and the phone,
   where the room is shortest.
2. Where Extra and Side sit: below (today), beside as a sheet (3), or behind a switch (4).
3. Where the deck's row goes when it has no boxes: its own line (today), in the bar beside the deck's name (3, where the
   bar has room), or in the dock's head.

`round-1/`:
- each layout at desk and laptop size at 1x and on the phone at 2x (`<n>-<layout>-<window>.jpg`);
- today's builder at the same sizes (`0-today-*.jpg`);
- my pick on Dark and Material (`2-column-*-dark.jpg`, `-material.jpg`);
- the page at desk and phone width (`0-page-*.png`).

Built by `tools/neue-ui-layout/build.py`; the stills by `tools/neue-ui-layout/shoot-1.js`.
