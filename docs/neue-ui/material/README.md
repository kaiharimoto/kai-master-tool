# Neue UI · Material: design rounds

Material is Neue UI's third version, between Light and Dark: a ground that is a pixel matrix, digital and in colour,
subtle, layered and alive (kai, 2026-12-07). These are proposals for kai to react to; nothing here is app code.
`MATERIAL.md` is the app's side, a skeleton until kai answers round two.

## Round two (2026-12-07): Tide, without the grid

kai on round one: *"I also chose tide and the fine tuned settings, but im not solid on the fined tuned settings thats just
what looked best to me, there probably are better combinations we can do. i don't like the background grid, it feels a
little boring, lets do another round based on my choices"*

`round-2.html` keeps Tide (the duotone, one ink washing into the other, the slow band) and asks three things of it, each
one switch away: **a structure** (six that replace the plain lattice, keys 1–6; round one's lattice is 0, for reference),
**a tuning** (six whole combinations with their reason, Shift 1–6; every slider stays to push further), and **ink's
contrast** (C: the spec's 7 : 1, 4.5 : 1 nearer the middle, or both side by side). It opens on my pick. *Your settings* is
one line to copy back; the page also exposes `window.materialState` (`get()`, `set(obj)`, `onChange(fn)`) so a published
copy can remember where kai left it. Every number is measured live, as in round one. At phone width it opens on the phone.

**Structures** (all in Harbour, the band mid-window; cost at 1920 × 1080 in headless Chromium's software canvas, the proxy
for the app's software renderer; the budget is 2 ms of drawing a step, PERFORMANCE.md §1):

| | What replaces the grid | Draws a step | Drawing | Arithmetic | Fastest change |
|---|---|---|---|---|---|
| 1 Mosaic | blocks of 32, 16, 8 and 4 px: fine where the wash is busy and the band passes, merged where calm; no gaps | 1 | 1.8 ms | 3.4 ms | 0.026 |
| 2 Drift | three layers: far squares (the slow wash), translucent pixel dots (the band), near specks; each drifts its own way and parts with the pointer | 2 | 3.7 ms | 5.5 ms | 0.044 |
| 3 Grain | dashes on staggered rows, turned along the wash's flow, combed level by the band | 2 | 2.9 ms | 6.5 ms | 0.031 |
| 4 Dither | square pixels of the two inks chosen by an 8 × 8 ordered threshold; no cells or gaps | 1 | 1.9 ms | 3.5 ms | 0.031 |
| 5 Screens | two halftone screens at 15° and 75°, one per ink, dots made of pixels | 1 | 2.2 ms | 8.8 ms | 0.217 |
| 6 Loom | Tide's dashes in rows of varied rhythm, brick-offset, each row sliding sideways at its own pace | 2 | 3.7 ms | 4.0 ms | 0.023 |
| 0 Round one | the lattice kai saw | 2 | 2.7 ms | 4.0 ms | 0.021 |

Arithmetic is the step's field and structure in this page's JavaScript; in the app it fills a bitmap made once and can run
off the frame thread, so the repaint the budget measures is the drawing alone. Fastest change is relative luminance a
second at the worst point. Every structure keeps ink at 9.6–10.7 : 1 and quiet at 4.9–5.3 : 1 under every word, and the
ground's colour at most 0.033 chroma against card art's median of 0.046.

**Under words, changed from round one.** Round one flattened the ground under text toward its base colour. With blocks
and pixels that made a visible patch, a box behind type. Now the fine octave goes and the slow wash and band are halved,
so the ground under words keeps its average and only loses its detail: no edge.

**Tunings** (ground is the spec's 7 : 1 position, middle the 4.5 : 1 one):

| | Inks (OKLCh hue, chroma) | Ground · middle | Cell | Intensity · speed | Band | Why |
|---|---|---|---|---|---|---|
| 1 Harbour | 250° 0.040 → 58° 0.044 | 0.35 · 0.44 | 8 | 0.45 · 1.0× | 40 s, 0.42, level | round one's Slate and ember, re-balanced: the band carries the warm ink, so it passes as light |
| 2 Night tide | 200° 0.034 → 282° 0.038 | 0.29 · 0.44 | 10 | 0.32 · 0.6× | 75 s, 0.62, 15° | neighbours on the wheel, lower, slower, wider: for long evenings |
| 3 Aurora | 165° 0.040 → 305° 0.046 | 0.33 · 0.44 | 7 | 0.62 · 1.2× | 30 s, 0.28, −28° | the lively end, a narrow bright leaning band |
| 4 Hearth | 22° 0.036 → 72° 0.044 | 0.34 · 0.44 | 9 | 0.45 · 0.8× | 52 s, 0.50, level | warm only, sits with the orange and violet card frames |
| 5 Graphite | 245° 0.010 → 70° 0.012 | 0.36 · 0.44 | 6 | 0.50 · 1.0× | 40 s, 0.40, level | almost no colour: the structure carries Material alone |
| 6 Fog | 215° 0.030 → 85° 0.034 | 0.81 · 0.66 | 8 | 0.45 · 0.9× | 44 s, 0.45, level | the light side, black ink |

**Ink's contrast, measured over all six structures and tunings** (the sweep counts every colour drawn under words, at three
moments of the animation):

| Rule | White ink up to | Black ink from |
|---|---|---|
| Spec: ink 7 : 1, quiet 62 % at 4.5 : 1 | L 0.36–0.38 | L 0.76–0.80 |
| Ink 7 : 1, quiet 70 % | L 0.40–0.42 | L 0.70–0.72 |
| Ink 4.5 : 1, quiet 80 % (the page's "nearer the middle") | L 0.44–0.48 | L 0.62–0.66 |
| Ink 4.5 : 1, no quiet step at all | L 0.52 | L 0.58–0.60 |

At the middle grounds the page shows (Harbour at L 0.44, Fog at L 0.66), ink measures 6.7 : 1 and 6.5 : 1 and quiet 5.0
and 5.3 : 1. So it is quiet, not ink, that holds the ground at a dusk or a mist: relaxing ink alone buys almost nothing,
and what moves the ground is letting quiet sit at 80 % of ink instead of 62 %, which narrows the step between the two
kinds of words. The true middle (about L 0.55) stays out of reach even with no quiet step at all.

**My pick: Mosaic in Harbour.** It answers "boring" with structure that means something: the grid has a hierarchy, and
the tide arrives as a wave of resolution, which is the most digital idea here (it is how video divides a picture). It is
layered by scale without stacking layers, the stills read at a glance, and over minutes it changes shape rather than
blinking. It is the cheapest to draw (one image a step, 1.8 ms in software) and among the calmest (0.026 a second).
Dither is the runner-up, as cheap and more literally a pixel matrix, but its crosshatch is busier at arm's length. Screens
is the most beautiful still and the worst in motion: its dots grow a whole pixel at a time, ten times round one's change.

**For kai to decide:** the structure; the tuning (or a line of their own from the sliders); and the contrast rule: the
spec's 7 : 1 at a dusk (or a mist), or quiet at 80 % with the ground nearer the middle. The Fog side by side
(`c-fog-7-beside-4.5.jpg`) is the clearest picture of that choice: L 0.66 is the first ground in two rounds that reads as
neither light nor dark.

`round-2/`: each structure in Harbour on the desk (`<n>-<structure>-desk.jpg`, 2x) and the phone (`-phone.jpg`, 2x); each
tuning on Mosaic (`t<n>-<tuning>.jpg`); 7 : 1 beside 4.5 : 1 in Harbour and Fog (`c-*.jpg`, 2x); Mosaic under a menu and a
dialog (`m-*.jpg`); the page at desk and phone width (`0-page-*.png`). The band is mid-window in every still.

Rebuild: `python3 tools/neue-ui-material/build.py --round 2 --data-from docs/neue-ui/material/round-1.html` (the card
pictures and fonts lifted from round one, no download), then `node tools/neue-ui-material/shoot-2.js` for the stills and
each structure's numbers.

## Round one (2026-12-07, revised the same day to NEUE-UI.md at `claude/neue-ui` afe4376)

kai chose Tide (proposal 4) and tuned it by eye; the grid under it was "a little boring". Round two follows from that.

`round-1.html` is one self-contained file (fonts and card pictures inlined, no network). Open it from disk. It shows six
grounds under two screens set in NEUE-UI.md's type and grid (labels 12/16 Medium, text 14/20, titles 20/28, modules of
104): the builder at 1920 × 1080 (board 01) and the phone's Decks list at 412 × 916 (board 10). Controls: proposal (keys
1–6), intensity, cell size, speed, hue or palette, where colour comes from (Phosphor and Cast light), the ground's
lightness, quiet words at 62/70/78 %, quieting under words, a menu or a dialog over the page (the slots `hold` and
`recede`), screen on or off, desk or phone, a still frame, freezing the clock. Every number is measured live.

| | Cell | What moves | Where colour lives | Sits |
|---|---|---|---|---|
| 1 Strata | square pixel | three noise fields at three scales and speeds, parallax | everywhere, faint; hue turns every 8 min | dusk, L 0.35, white ink |
| 2 Phosphor | LED dot with glow | an excitable medium: slow rings of light | lit dots only: its own hue, or the nearest group's marker | deep, L 0.30, white ink |
| 3 Triad | RGB sub-pixel stripes | a domain-warped flow | only in the stripes' balance (grey from afar) | mist, L 0.84, black ink |
| 4 Tide | raster dash | two noise scales and a wide band passing every 36 s | a duotone, four palettes | dusk, L 0.35, white ink |
| 5 Type case | a mark (point, dash, cross) | a slow field, each cell easing between marks | one low hue drifting over 10 min | mist, L 0.84, black ink |
| 6 Cast light | square pixel, two depths | coarse far and fine near layers, parallax; light breathing | only light thrown by the deck: the group markers' colours | dusk, L 0.37, white ink |

**What the measuring found.** With white or black ink at 7 : 1 and quiet at 62 % reaching 4.5 : 1 (NEUE-UI.md §9.2's
slots), a ground can sit at OKLab lightness 0.40 or below, or at 0.78 or above. Quiet at 70 % widens that to 0.44 and 0.70,
where ink's 7 : 1 becomes the limit; nothing in 0.44–0.70 reads. So "in-between" means a dusk or a mist, not a mid-grey.

**Against NEUE-UI.md §9.2:** "take a colour from a card" is ruled out there. Cast light and Phosphor take the group
markers' colours by default (the user's own, content under §11); the cards' art colour is kept as an option for kai to
judge (`6-castlight-desk-cardart.jpg`). Nothing is drawn inside a card, and no box or scrim stands behind type: a menu
stands on the ground's own still state (`hold`, feathered, no edge), and a dialog on its `recede`, painted over the page
at 88 % like the flat looks' veil.

`round-1/`: each proposal on the desk (`-desk.jpg`), under a menu (`-desk-menu.jpg`) and a dialog (`-desk-dialog.jpg`),
and on the phone (`-phone.png`), at 2x, 40 s in at intensity 0.5; `0-page.png` is the page. Desk stills are JPEG at
quality 92 because a 3840 × 2160 PNG of card art is about 8 MB.

Rebuild: `python3 tools/neue-ui-material/build.py --cache <dir>` (downloads the card pictures once), then
`node tools/neue-ui-material/shoot.js` for the stills and each proposal's numbers.
