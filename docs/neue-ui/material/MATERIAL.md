# Material — the spec (draft, waiting on kai's choice of motion and colour)

Material is Neue UI's third look (`NEUE-UI.md` §9.2): a ground that is a coloured pixel matrix, subtle, layered and
alive, between Light and Dark. The design rounds are in `README.md` (round one, six grounds; round two, Tide's structures,
tunings and contrast; round three, Drift's far layer in single pixels, which kai found grey; round four, round two's
Drift with its far layer drawn on purpose; round five, kai's Halftone in motion: ambient, the pointer and colour). This file is what the app builds once kai has chosen; `NEUE-UI.md` §9.2 points here.

**Material changes the ground and nothing else.** The kit's type, grid, components and every rule of §1–§12 are the same
on all three looks. Everything below is the ground and the two tokens it hands the kit.

## 0. kai's answers

kai, after round four (2026-12-07), verbatim: *"Material r4 · Halftone · kai's Graphite, edited · far 4× · boldness 0.67 ·
specks +0.070 · intensity 0.65 · pixel 1.5 · speed 2.0× · inks 320° 0.016 / 36° 0.020 · ground 0.31 · band 40 s, 0.40, 0°,
×1.0 · words nothing · ink 7:1 · quiet 62 %"*, and "let's go with my current choices". The structure is settled.

| Question | Answer |
|---|---|
| The structure | **Drift with a Halftone far layer** (round four): round two's translucent dot matrix and specks over clusters on a 45° screen. Settled; no other structure is offered again |
| The tuning | **kai's Graphite, edited**: far 4×, boldness 0.67, specks +0.070, intensity 0.65, pixel 1.5 pt (cell 3), speed 2.0×, ink A 320° chroma 0.016, ink B 36° chroma 0.020, ground L 0.31, the band every 40 s, width 0.40, level, strength 1.0 |
| The contrast rule | **the spec's**: ink 7 : 1, quiet 62 % at 4.5 : 1 |
| Under words | **nothing changes**; kai's specks at +0.070 hold ink at 10.2 : 1 and quiet at 5.1 : 1 over every word, every reaction included, readable up to L 0.34 (§6) |
| Unfocused | keeps going (only a hidden window holds its frame) |
| Motion and colour | **kai's to choose** from round five: the ambient, the pointer's reactions and the character (§3½), and the palettes (§7). Recommended: Wander; Part, Light and Wake at 0.6; character 0.75; kai's colour, with Deep dusk, Ink blue and Ember offered beside it |

**Decided by the coordinator, 2026-12-07:** the contrast proof assumes no calming under words, which is comfort only
(§6); a structure that needs a second full-window draw bakes its mask into the tile, and the 2 ms budget is not relaxed
(§4); the Lounge's page offers Light and Dark only in the first build (§10).

## 1. The slots, filled (NEUE-UI §9.2)

| Slot | Material fills it with |
|---|---|
| `draw` | the three layers (§3), baked into one image a step (§4); the pointer changes the image, never adds a draw (§3½) |
| `band` | the luminance the ground can take anywhere at any moment: the proof's extremes (§6), not under words alone |
| `ink`, `quiet` | white; quiet at 62 %, proved over the band (§6) |
| `selection`, `caret` | from ink, as Light and Dark |
| `recede` | the step slows to 0.4×, every layer falls to 30 % of its tone, the ground moves 0.03 darker; drawn again over the page at 88 % |
| `hold(rect)` | the flat ground inside the rect, the layers fading out over 28 dp, no edge; drawn again over the page there |
| `still` | the last frame drawn; at rest, while it yields (§5), and with motion turned off |
| `budget` | 15 steps a second, by real time; at most 2 ms of repaint a step in software at 1920 × 1080 |
| `isDarkish` | true (ground L 0.31) |

## 2. Where it lives

- **`core` (commonMain, tested in commonTest)**, `core/look/material/`: the field (two noise octaves and the band, as
  pure functions of a clock), the layers' rules, the colour table, kai's tuning as data, and the contrast proof (§6). No Compose, no platform: the arithmetic is the design, and it is tested the way
  the rest of `:core` is.
- **`table` (commonMain)**, `theme/MaterialGround.kt`: the one file allowed motion and colour in chrome (§13's
  "Material's two exceptions"). It owns the step loop, the two bitmaps and the draw, and fills `Ground` and `NuColors`
  through `NuTheme(look = MATERIAL, …)`. It compiles for the desktop, Android and the Lounge's wasm page.
- **One seam, `GroundPixels`** (expect/actual): writes an `IntArray` into a bitmap made once. On Skia (desktop, wasm)
  that is `Bitmap.installPixels`; on Android, `Bitmap.setPixels`. Compose's common `ImageBitmap` has no write.

## 3. The field and the layers

As round five's page draws them (`tools/neue-ui-material/round-5.template.html`, `ENG`), one image at the pixel's size
(`pixel` points, kai's 1.5; a cell is two pixels, kai's cell 3):

- **The field** is the page's: a 300 pt octave and an 80 pt octave on coarse grids (48 and 16 pt), and a Gaussian band
  crossing the window once a period, read at nodes about 16 pt apart. Every colour a pixel can take is worked out per
  node, from a table over (lightness, mix) built once; a pixel only picks one.
- **The far layer, Halftone**: clusters 0.055 × `range` darker than the ground on a 45° screen. The unit is
  `F = 1 + (2 × farScale − 1) × boldness` pixels (5.7 at kai's), the screen's pitch `Q = F√2`, continuous (a fractional
  pitch, so the screen moves by fractions of a pixel too). A cluster's area is its darkness × Q², darkness
  `0.42 − 0.7 × slow wash` clamped to 0.03–0.8, plus what the ambient and the pointer add (§3½). `range` is
  `(0.15 + 0.85 × boldness) × (0.025 + 0.10 × intensity) / 0.075`.
- **The middle layer**, Drift's dot: one pixel in every 2 × 2, translucent (59 %) over whatever far tone is beneath it,
  0.024 above the ground plus the band and the fine octave (round two's `PL + 0.024`).
- **The near layer**, Drift's specks: at most one in each cell, 0.09 above the ground, fading in over three strengths
  (35, 60, 90 %) as the band raises their chance.
- **The near layer's specks** at kai's +0.070 (their brightest strength; 0.09 was round four's margin).
- **The layers travel** by integration, `offset += velocity(ambient, layer, t) × dt × speed`, never `velocity × t`, so a
  change of speed or ambient never jumps a layer. Round two's velocities are the base: far 0.7 and 0.25 pt a second,
  middle −0.45 and 0.12, near 0.15 and −0.35. The far layer and the dots move by fractions of a pixel set by the
  character (§3½), Drift's dots shared between the four pixels of their cell by area; the specks by whole pixels.

## 3½. Motion: ambient, the pointer, character

**Ambient** is a row of numbers, `drift` (fixed directions, one current, or wandering), `speed`, `wash` (how fast the
octaves change), `grow` (the band swelling the clusters), `bright` (the band lifting the dots), `shear` (the band leaning
the screen), `breath` (an 11 s swell travelling as a wave) and `gust`. Round five offers Still, Drift, Current, Wander,
Breath and Weather (`README.md`); kai chooses one. Wander turns each layer's direction on a 7, 11 and 13 minute cycle.

**The pointer** has eight reactions, each `on`, a strength and a radius, each changing only the nodes (the colours and
cluster sizes a pixel near the pointer can take), so a step is still one image:
- Swell (clusters swell under it), Part (parallax by depth, 3, 8 and 16 pt × strength × 1.6 at the window's edge),
  Wake (a trail of up to 40 points, one per quarter radius, clears clusters and closes over 1.6 s), Ripple (a press sends
  a ring across the far layer, 2 s), Light (clusters shrink, more specks), Lean (the screen leans toward the pointer),
  Scatter (specks step aside), Calm (the band, breath and other reactions fade under it).
- **An envelope** eases them in as the pointer arrives and moves (τ = 0.08 + 0.5 × character seconds) and out three times
  slower when it leaves the window or rests 3 s. At rest the envelope is 0 and the ground keeps its own pace.
- **Where it is read**: the pointer's place is written by the window's pointer watcher into a plain value the step reads
  at its start; nothing in composition reads it (`NEUE.md` §4q), and a pointer moving over a still window does not
  wake Ambient on its own (the app's input does that already).
- **The phone**: a finger is the pointer while it is down and moving, a tap a ripple; Part follows the tilt sensor where
  the platform gives it (on Android `SensorManager`'s rotation vector, sampled at the step's rate, released when the ground
  holds its frame), else the last touch.
- **Cost**: the reactions cull by distance before any falloff, the wake by its trail's bounds; the nodes at 1920 × 1080
  measured 1.7 ms with none and 1.5–2.1 ms with any one of them (JavaScript, off the frame thread in the app).

**Character** (0 stepped … 1 fluid) is one number: the offsets' quantum is `2^(−4 × character)` of a pixel (whole pixels
at 0, a sixteenth at 1), and the envelope's τ above. kai's to choose; recommended 0.75.

**Colour over time** (the inks turning ±28° over twenty minutes) and **the pointer's tint** (the mix leaning toward ink
B near it) are options, off by default. Both move within the duotone the proof already sweeps.

## 4. A step

- **Waits on `Ambient.awaitAwake()`** (`docs/PERFORMANCE.md` §1). At rest, unfocused, hidden or away it holds its last
  frame and asks for nothing. `restFps` stays 0 on every page with Material on.
- **15 steps a second, by real time**: one step every 66.7 ms, never every vsync. The remainder is kept (a steady cadence),
  a late step is never made up twice, and a step's `dt` is capped at four steps' worth.
- **The arithmetic runs off the frame thread** (`Dispatchers.Default`, inside `Background.scope("material ground")`), in
  the order the page's job keeps: the field, the nodes, the rows, the specks. (The page, which has one thread, spreads
  those over frames in slices of at most 6 ms; the app does not need to.) It fills the back `IntArray`. Writing it into the back bitmap and swapping happen at the frame. The two arrays and two
  bitmaps are made once per window size (a resize settles first) and reused. **Nothing native is made per step.**
- **The draw is one `drawImage`** of the tile, scaled to the window with `FilterQuality.None`, in the ground's own
  `graphicsLayer`, so a step re-records the ground alone and the cards are replayed untouched. All three layers are baked
  into that one tile (decided; round two's Drift drew three things and measured 6.0 ms). The studio measures the real
  figure: the page's median repaint with Material on minus off, held at 2 ms in `tools/budgets.json` (a `groundMs` per page).
- **The pixel size is a budget decision.** The tile is the window divided by the pixel: at 1920 × 1080, kai's pixel 1.5
  is 1280 × 720. Round four measured (headless Chromium, software canvas, which includes the tile's upload): drawing
  1.8 ms at pixel 4, 2.0–2.3 ms at pixel 2, 2.3–2.9 ms at pixel 1. Round five's step at kai's settings on a 1136 × 639 pt
  stage at 2x (a 1136 × 639 tile): about 13 ms of arithmetic a step in JavaScript (field 0.5, nodes 1.7, rows about 9,
  specks 0.2, after the specks learned to test their chance before placing themselves), the draw 1.0. The app's software
  renderer draws straight from the bitmap's memory, so its figure should be lower; the studio decides whether pixel 1.5
  holds 2 ms.
- **Nothing measures on the frame.** Contrast and change are read from the `IntArray` the step just wrote, never from the
  bitmap (round four's readback cost 7.9 ms).

## 5. It yields

It holds its frame (`still`) while:
- a card is carried, a list or the pool scrolls, the deck re-fits or zen arranges;
- the app is past its memory warning;
- the person turned motion off (a setting), or the system asks for reduced motion (Android's animator scale at 0;
  the desk has no system signal, so the setting is the switch there).

One flag, `GroundRest`, is raised by those places. The loop reads it with Ambient's.

## 6. Contrast, proved

- **The proof is in core**: `MaterialContrastTest` sweeps the field over moments of the animation and every colour the
  layers can draw, **every pointer reaction at full strength with the pointer anywhere**, takes the band's luminance
  extremes, and holds ink at 7 : 1 and quiet at 4.5 : 1 over them. A reaction only moves, grows or shrinks marks the
  ground already draws, so it can never reach a colour outside the table; the proof's sweep says so by construction. `NeueUiLawTest`'s contrast law reads the same band from `Ground`.
- **Nothing changes under words** (decided, and kai's: round two's calming read as a codec's smoothed patch). The
  ground is tuned so words pass over every pixel it can draw, unaided.
- **Round two's Drift does not quite**: with nothing calming, its near specks (90 %, +0.11) fall under words at the
  band's crest and bring quiet to 4.5 : 1. Round four found +0.09 the brightest that passes. **kai's +0.070** passes with
  room: ink 10.2 : 1 and quiet 5.1 : 1 over every word in every ambient and reaction, readable with white ink up to
  L 0.34 and with black from L 0.80. A brighter speck, a lighter ground or a higher intensity spends that margin, and the
  core proof is what holds it.
- **The middle rule** (round two): ink 4.5 : 1 with quiet at 80 %. Two of round five's palettes use it and say so (§7);
  kai's own is the spec's.
- A designed parting round type (the layers stepping back from words along a grid-aligned edge) was considered and
  dropped: it needs the words' places as they move, and an edge that lags a scroll is itself an artifact.

## 7. Colour stays under the cards'

The ground's chroma, measured on what it draws (OKLab, median pixel / 98th percentile), is 0.013 / 0.017 in kai's colour,
against card art's median of 0.046 and top tenth of 0.120. Round five's fourteen palettes reach at most 0.029 (Ember), the
two near the card frames 0.027 (Spell and trap's teal and magenta, Monster's orange and umber).
**Palettes** are inks and a ground (and, for one, ink B's turn under the band, `bandHue`); the app ships the ones kai
chooses as data in `core/look/material/`, each held by the contrast proof and this chroma test. A core test holds each tuning's peak chroma below card art's median (§9.2: "card art stays the strongest
colour"). Nothing is drawn inside a card. Material takes no colour from cards; the group markers stay content (§11).

## 8. Over the page

- **A menu, a tip, a note** stand on `hold(rect)`. `MaterialGround` draws the still tile again inside the rect, under
  the menu's words, with a feathered edge. The feather is a gradient, allowed in this file alone.
- **A dialog, the palette, a drawer** stand on `recede`. The ground draws itself again over the page at 88 %, the veil's
  alpha, and fades in over `NuMotion.FAST` like the flat looks' veil.

## 9. Stored, and shown

- `NeuePreferences.look` gains `"material"`. An older build reads an unknown look as Light (`NuLook.of`). `theme` is
  written as the nearest flat look: `INK` for a dusk, `PAPER` for a mist.
- Material's own settings are one object, `material`: far scale, boldness, pixel, speed, specks, intensity, the inks,
  ground and band (kai's by default), the palette's name, the ambient, each reaction (on, strength, radius), the
  character, colour over time, the pointer's tint, and motion on or off. The page's `materialState` is this object's
  shape (round 5), so kai's line from the page reads straight in.
  It is synced, except motion (device-only: a phone may want it off where the desk does not). Every field is sorted in
  `SyncedPrefs` and described in `AiSettings`. `OldDataTest` holds the shape the first build writes.
- Settings › Look offers Light, Dark and Material. Material's choices sit under it: palette, ambient, the pointer, character,
  speed, motion.
- The studio photographs it: `tools/shoot.sh --look=material --material=<palette>,<ambient>,<pixel> --material-pointer=x,y`.

## 10. Open

- kai's ambient, reactions and character (§3½), and which palettes ship (§7).
- The pixel size the studio's budget allows (§4): kai's 1.5 is a 1280 × 720 tile at 1920 × 1080.
- Tilt on the phone (§3½) is Android's; the desk has none, and the Lounge's page would need the browser's permission.
- **The Lounge, a follow-up.** The first build offers guests Light and Dark only. The ground stays in `:table`, which the
  Lounge's page already compiles, so offering Material there later is a choice, not a port.
