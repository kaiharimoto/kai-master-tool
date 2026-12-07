# Neue UI · Material: design rounds

Material is Neue UI's third version, between Light and Dark: a ground that is a pixel matrix, digital and in colour,
subtle, layered and alive (kai, 2026-12-07). These are proposals for kai to react to; nothing here is app code.
`MATERIAL.md` is the app's side, a draft until kai chooses round four's far layer.

## Round four (2026-12-07): round two's Drift, its far layer drawn on purpose

kai on round three: *"round two's drift is steps above all the new layers because the new ones just look like a gray
background"*. kai still stands by round two's complaint (the big blocks and the quiets read as compression), so round four
keeps round two's Drift as the thing itself, at kai's settings, and fixes only what made two parts of it look accidental.

**What round three lost, measured** on the stills (OKLab lightness, ground only, the range between the 2nd and 98th
percentile after averaging over squares of each size):

| | 2 pt | 8 pt | 16 pt | 64 pt | variance at 8 pt and up | largest mark |
|---|---|---|---|---|---|---|
| Round two's Drift | 0.044 | 0.043 | 0.041 | 0.035 | 43 % | 16 pt squares (8 × the 2 pt dots) |
| Round three's Stipple | 0.051 | 0.010 | 0.007 | 0.005 | 3 % | 2 pt (every mark) |

Round three kept the contrast of a single pixel and lost everything at viewing distance: five to eight times less tone
once averaged over 8 pt or more, and no scale contrast between layers. That is "a gray background". Round four is aimed
at round two's numbers: at least 0.03 at 16–64 pt, and a far layer several times the dots' size.

`round-4.html` keeps Drift whole: its translucent dot matrix, its specks fading in over three strengths, its parallax and
drift, its tonal range. Only the far layer is redrawn, four ways (keys 1–4; round two's Drift itself is 0), all baked into
one image a step. Controls: **Far scale** (the far unit against a cell: 4 × as round two, 6 ×, 8 ×), **Boldness** (from
round three's single fine pixels and narrow range at 0 to round two's size and range at 1), **Pixel** (down to half a
point) and **Speed** (to 4 ×), and **Specks** (their brightness). It opens on Plates at kai's settings.

| | The far layer | Why not compression | Why not flat grey (16 pt · 64 pt) | Arithmetic, pixel 2 | Drawing, pixel 2 · 4 |
|---|---|---|---|---|---|
| 1 Plates | squares of one size on an exact pitch, each one flat tone of five, a pixel of ground between them | codec blocks are mixed in size, softly and unevenly stepped, gapless; these are one size, five exact tones, crisp, with grout | 0.031 · 0.027 (8 ×: 0.040 · 0.034) | 7.7 ms | 2.2 · 1.8 ms |
| 2 Halftone | clusters of the dot's own pixel on a 45° screen, larger where the wash is dark | round clusters on a diagonal screen are print's most familiar deliberate texture | 0.024 · 0.019 | 7.3 | 2.0 · 1.8 |
| 3 Terraces | the slow wash as four flat terraces, each edge a one-pixel stepped contour | accidental banding has no edges; a contour says the steps are the point | 0.046 · 0.037 | 11.0 | 2.3 · 1.8 |
| 4 Lipped plates | plates without gaps, a one-cell drop of tone on each lower and right edge, drifting at 0.4 × | every plate shares the same lip and the layer moves as one surface, slower than the dots | 0.043 · 0.036 | 8.3 | 2.2 · 1.8 |
| 0 Round two's Drift | soft squares of continuous tone | (what kai saw) | 0.041 · 0.035 | 16.6 (cell 4) | 6.0 |

Arithmetic is JavaScript at 1920 × 1080 plus 0.4 ms of field, off the frame thread in the app; drawing is headless
Chromium's software canvas, upload included. Halftone is the one that keeps the least large-scale tone: its clusters
carry the wash at the scale of a cell, so it reads as texture more than as forms.

**Words.** No patch stops the pattern. *Nothing changes* is the default; *The whole window quieter* lowers every layer to
60 %; *The far layer dims* lowers only the far layer's range, window-wide; *Round two's calming* is offered on round two's
Drift alone, for reference. Measured: round two's Drift at kai's settings with nothing calming sits at the edge. At the
band's crest its near specks (90 % strength, 0.11 above the ground) fall under words, quiet words drop to 4.5 : 1, and the
sweep over the animation fails kai's ground of 0.31; round two's calming had hidden the specks under words. **The smallest
global change that passes is the specks at 0.09 above the ground instead of 0.11**, the page's default: every far layer
then holds ink at 9.4–9.5 : 1 and quiet at 4.8–4.9 : 1 over every word, and stays readable up to L 0.32. Round two's own
sweep still reads 0.30 because it counts its translucent dots at full strength; its live worst is quiet 4.8 : 1.

Fastest change reads 0.21–0.29 against round two's 0.011, for the reason given in round three: the layers move whole
pixels in one image now, and round two's figure read only its middle layer's colours.

**My pick: Plates, at far scale 4 × and full boldness.** It is the smallest change to what kai liked: round two's squares,
at round two's size and nearly its range, with exactly the three things that made them look accidental taken away (mixed
tones become five exact ones, soft edges become crisp, adjacent blocks become tiles with a gap). At 8 × it matches round
two's large-scale range exactly. Lipped plates is the runner-up, a touch more depth for a touch more pattern. Terraces
is the boldest and most designed, and the furthest from Drift; Halftone reads as a patterned wallpaper.

**For kai to decide:** the far layer; its scale (4, 6 or 8 ×) and boldness; and whether the specks at 0.09 above the
ground (the contrast fix) still feel like Drift's.

`round-4/`: each far layer and round two's Drift on the desk and phone (2x), all at kai's settings; Plates at boldness 0
and 0.5 on the phone and at 8 × on the desk (`b-*.jpg`); Plates under a menu and a dialog (`m-*.jpg`); the page at desk
and phone width (`0-page-*.png`). Rebuild: `python3 tools/neue-ui-material/build.py --round 4 --data-from
docs/neue-ui/material/round-1.html`, then `node tools/neue-ui-material/shoot-4.js`.

## Round three (2026-12-07): Drift's far layer, without blocks

kai on round two: *"I settled on Drift and graphic edited [Graphite, edited] … the big ish pixelated blocks and quiets
seem to look like compression artifacts and not as intentional designed effects, lets reexplore that."* kai's settings,
read back from the page: Drift in Graphite at intensity 0.50, cell 4, speed 2.0×, inks 292° 0.016 into 36° 0.020,
ground L 0.31, the band every 40 s, ink 7 : 1 and quiet 62 %.

`round-3.html` holds all of that fixed and redraws only what read as compression. What makes an artifact look like one
is irregular block edges, mixed block sizes, smoothing beside detail, and banded tone. Round two's Drift had the first
three: its far squares stepped softly and irregularly beside fine dots, and under words the dots stopped. So in every
candidate:

- **every mark is one pixel of one size**, on a **flat ground**: the wash lives only in the marks (how many, how dark,
  which ink), never in a soft patch;
- **the middle and near layers are Drift's as kai chose them**: the translucent dot matrix carrying the band, and the
  bright specks; **only the far layer is new**, five ways (keys 1–5; round two's Drift is 0, for reference);
- **nothing changes under words** (the switch W offers "quieter everywhere", which is the intensity over the whole
  window, never a patch); a parting round type along a grid-aligned edge was dropped, since it needs the words' places as
  they scroll and an edge that lags is itself an artifact;
- **all three layers are baked into one image** a step, each drifting by whole pixels.

kai drove cell to its least and speed to its most, so both reach further: **Pixel** goes down to half a point (one device
pixel on a 2× screen) and **Speed** to 4×. Pixel 2 is kai's own scale (Drift's dots were two points on a pitch of four),
and the page opens there, on kai's settings, with my pick. Copy and `window.materialState` work as in round two.

| | The far layer | Why it does not read as compression | Layers' arithmetic, pixel 4 · 2 · 1 | Drawing, pixel 4 · 2 · 1 |
|---|---|---|---|---|
| 1 Stipple | single pixels scattered evenly (Roberts' R2), the wash in their density | tone by the density of identical points is how print and engraving draw on purpose; nothing steps | 2.1 · 3.7 · 12.3 ms | 1.8 · 2.2 · 3.0 ms |
| 2 Lattice | a grid of single pixels three apart, the wash in their depth | every pixel on an exact pitch; where it crosses Drift's dot matrix, an exact, moving interference | 1.4 · 2.6 · 6.5 | 1.9 · 2.8 · 2.7 |
| 3 Scan | a line of single pixels on every third row | the most legible regularity a screen has; also the most visibly a pattern | 1.6 · 3.2 · 8.3 | 1.9 · 2.3 · 2.8 |
| 4 Constellation | sparse single pixels at random | isolated pixels on a flat ground, which no codec makes; random points risk reading as dust, so they stay dim | 2.0 · 4.7 · 20.1 | 1.8 · 2.3 · 3.4 |
| 5 Ordered | an 8 × 8 threshold matrix, density in one-bit steps | the same 8 × 8 tile everywhere: a pattern that is obviously one | 1.7 · 3.4 · 11.9 | 1.6 · 2.1 · 2.7 |
| 0 Round two's Drift | big squares carrying the wash | what kai saw | 15.9 (cell 4) | 5.9 |

Costs are at 1920 × 1080 in headless Chromium's software canvas, the field adding 0.4–0.9 ms to each step. Drawing
includes the tile's upload, which the app's software renderer does not pay (it draws from the bitmap's memory), so the
studio decides whether pixel 2 holds the 2 ms budget; pixel 4 does here. Each step of arithmetic grows with the square of
how fine the pixel is, and runs off the frame thread in the app.

**Contrast, with nothing calming under words**: ink 10.9 : 1 and quiet 5.3–5.4 : 1 over every word for all five, and the
readable range reaching L 0.36, so kai's 0.31 has room. Colour at most 0.016 against card art's median of 0.046.

**Fastest change is 0.14–0.16 a second for all five, against round two's 0.027**, and that is the measure, not the
motion getting faster: the layers now move by whole pixels, and a pixel that a mark arrives at or leaves counts as a
change. Round two's figure read only its middle layer's colours, never its moving layers. Each step moves a layer at
most one pixel, so it reads as drift, not flicker.

**My pick: Stipple, at pixel 2.** Its far layer is an irregular, even scatter behind Drift's regular dot matrix, and that
contrast (soft behind, exact in front) gives the clearest depth of the five; the wash shows at a glance as clouds of
grain, which is how engraving draws a shadow. Ordered is the runner-up and the most "one-bit digital", but its far and
middle layers are both regular, so they merge into one fabric. Lattice is the calmest and shows the wash least; Scan is
the most stylised; Constellation sits closest to noise.

**For kai to decide:** the far layer; the pixel size (2 is theirs; 1 is finer and costs about four times the arithmetic);
the speed (2× is theirs; the page reaches 4×); and whether "quieter everywhere" is wanted at all.

`round-3/`: each far layer and round two's Drift on the desk (`<n>-<name>-desk.jpg`, 2x) and the phone (`-phone.jpg`,
2x), all at kai's settings with the band mid-window; Stipple at pixel 1 (`1-stipple-pixel-1-*.jpg`); Stipple under a
menu and a dialog (`m-*.jpg`); the page at desk and phone width (`0-page-*.png`). Rebuild:
`python3 tools/neue-ui-material/build.py --round 3 --data-from docs/neue-ui/material/round-1.html`, then
`node tools/neue-ui-material/shoot-3.js`.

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
