# Material — the spec (draft, waiting on kai's choice of far layer)

Material is Neue UI's third look (`NEUE-UI.md` §9.2): a ground that is a coloured pixel matrix, subtle, layered and
alive, between Light and Dark. The design rounds are in `README.md` (round one, six grounds; round two, Tide's structures,
tunings and contrast; round three, Drift's far layer in single pixels, which kai found grey; round four, round two's
Drift with its far layer drawn on purpose). This file is what the app builds once kai has chosen; `NEUE-UI.md` §9.2 points here.

**Material changes the ground and nothing else.** The kit's type, grid, components and every rule of §1–§12 are the same
on all three looks. Everything below is the ground and the two tokens it hands the kit.

## 0. kai's answers

| Question | Answer |
|---|---|
| The structure | **Drift** (round two), kept whole: its translucent dot matrix, specks, parallax, tonal range and 8 : 1 scale between layers. Its far layer's soft squares read as compression, so round four redraws that layer alone; **the far layer is kai's to choose** from round four's four (recommended: Plates at 4 ×). Round three's single-pixel far layers read as a grey background and are set aside |
| The tuning | **kai's Graphite**: intensity 0.50, speed 2.0×, ink A 292° chroma 0.016, ink B 36° chroma 0.020, ground L 0.31, the band every 40 s, width 0.40, level, strength 1.0. kai drove cell to its least and speed to its most, so round three reaches further: pixel to half a point, speed to 4× |
| The contrast rule | **the spec's**: ink 7 : 1, quiet 62 % at 4.5 : 1 |
| Under words | **nothing changes**; the near specks sit at +0.09 above the ground instead of round two's +0.11, the smallest change that passes contrast with nothing calming (§6) |

**Decided by the coordinator, 2026-12-07:** the contrast proof assumes no calming under words, which is comfort only
(§6); a structure that needs a second full-window draw bakes its mask into the tile, and the 2 ms budget is not relaxed
(§4); the Lounge's page offers Light and Dark only in the first build (§10).

## 1. The slots, filled (NEUE-UI §9.2)

| Slot | Material fills it with |
|---|---|
| `draw` | Drift's three layers (§3), baked into one image a step (§4) |
| `band` | the luminance the ground can take anywhere at any moment: the proof's extremes (§6), not under words alone |
| `ink`, `quiet` | white; quiet at 62 %, proved over the band (§6) |
| `selection`, `caret` | from ink, as Light and Dark |
| `recede` | the step slows to 0.4×, every layer falls to 30 % of its tone, the ground moves 0.03 darker; drawn again over the page at 88 % |
| `hold(rect)` | the flat ground inside the rect, the layers fading out over 28 dp, no edge; drawn again over the page there |
| `still` | the last frame drawn; at rest, while it yields (§5), and with motion turned off |
| `budget` | 12 steps a second; at most 2 ms of repaint a step in software at 1920 × 1080 |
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

As round four's page draws them (`tools/neue-ui-material/round-4.template.html`, `R4`), one image at the pixel's size
(`pixel` points, 2 by default; a cell is two pixels, kai's cell 4):

- **The field** is the page's: a 300 pt octave and an 80 pt octave on coarse grids (48 and 16 pt), and a Gaussian band
  crossing the window once a period, read at nodes about 16 pt apart. Every colour a pixel can take is worked out per
  node, from a table over (lightness, mix) built once; a pixel only picks one.
- **The far layer** (kai's choice) gives each pixel one of a few tones, `range` × the offsets below, `range` being round
  two's (−0.06 to +0.03 at intensity 0.5) times boldness. Its unit is `farScale` × a cell (4 × is round two's 16 pt).
  - Plates: one tone of five per plate, from the slow wash and some of the fine one at its centre; a pixel of ground
    between plates.
  - Halftone: clusters (−0.055) on a 45° screen of pitch √2 × the unit, darkness 0.05–0.75 from the slow wash.
  - Terraces: four tones from the slow wash, read bilinearly per pixel; a one-pixel contour (−0.07) where a tone changes.
  - Lipped plates: five tones, a lip 0.0175 darker along each plate's lower and right edge (two pixels from 8 up), the
    layer drifting at 0.4 ×.
- **The middle layer**, Drift's dot: one pixel in every 2 × 2, translucent (59 %) over whatever far tone is beneath it,
  0.024 above the ground plus the band and the fine octave (round two's `PL + 0.024`).
- **The near layer**, Drift's specks: at most one in each cell, 0.09 above the ground, fading in over three strengths
  (35, 60, 90 %) as the band raises their chance.
- **Drift**: far (−10 pt × the pointer, 0.7 and 0.25 pt a second), middle (4 pt, −0.45 and 0.12), near (16 pt, 0.15 and
  −0.33), times the speed, each by whole pixels.

## 4. A step

- **Waits on `Ambient.awaitAwake()`** (`docs/PERFORMANCE.md` §1). At rest, unfocused, hidden or away it holds its last
  frame and asks for nothing. `restFps` stays 0 on every page with Material on.
- **12 steps a second, by real time**: one step every 83 ms at most, never every vsync.
- **The arithmetic runs off the frame thread** (`Dispatchers.Default`, inside `Background.scope("material ground")`).
  It fills the back `IntArray`. Writing it into the back bitmap and swapping happen at the frame. The two arrays and two
  bitmaps are made once per window size (a resize settles first) and reused. **Nothing native is made per step.**
- **The draw is one `drawImage`** of the tile, scaled to the window with `FilterQuality.None`, in the ground's own
  `graphicsLayer`, so a step re-records the ground alone and the cards are replayed untouched. All three layers are baked
  into that one tile (decided; round two's Drift drew three things and measured 6.0 ms). The studio measures the real
  figure: the page's median repaint with Material on minus off, held at 2 ms in `tools/budgets.json` (a `groundMs` per page).
- **The pixel size is a budget decision.** The tile is the window divided by the pixel: at 1920 × 1080, pixel 4 is
  480 × 270, pixel 2 is 960 × 540, pixel 1 is the whole window. Round four measured (headless Chromium, software canvas,
  which includes the tile's upload): drawing 1.8 ms at pixel 4, 2.0–2.3 ms at pixel 2, 2.3–2.9 ms at pixel 1; the
  layers' arithmetic 2.7–3.9, 7.3–11 and 24–41 ms in JavaScript, plus the field's 0.4, off the frame thread in the app. The app's software renderer
  draws straight from the bitmap's memory, so its figure should be lower; the studio decides whether pixel 2 holds 2 ms.

## 5. It yields

It holds its frame (`still`) while:
- a card is carried, a list or the pool scrolls, the deck re-fits or zen arranges;
- the app is past its memory warning;
- the person turned motion off (a setting), or the system asks for reduced motion (Android's animator scale at 0;
  the desk has no system signal, so the setting is the switch there).

One flag, `GroundRest`, is raised by those places. The loop reads it with Ambient's.

## 6. Contrast, proved

- **The proof is in core**: `MaterialContrastTest` sweeps the field over moments of the animation and every colour the
  layers can draw, takes the band's luminance extremes, and holds ink at 7 : 1 and quiet at 4.5 : 1 over them. `NeueUiLawTest`'s contrast law reads the same band from `Ground`.
- **Nothing changes under words** (decided, and kai's: round two's calming read as a codec's smoothed patch). The
  ground is tuned so words pass over every pixel it can draw, unaided.
- **Round two's Drift does not quite**: with nothing calming, its near specks (90 %, +0.11) fall under words at the
  band's crest and bring quiet to 4.5 : 1; swept over the animation it fails kai's ground of 0.31. Its calming had hidden
  the specks there. **The specks at +0.09** pass: every far layer of round four then holds ink at 9.4–9.5 : 1 and quiet
  at 4.8–4.9 : 1 over every word, readable up to L 0.32. That is the margin; a brighter speck, a lighter ground or a
  higher intensity spends it, and the core proof is what holds it.
- A designed parting round type (the layers stepping back from words along a grid-aligned edge) was considered and
  dropped: it needs the words' places as they move, and an edge that lags a scroll is itself an artifact.

## 7. Colour stays under the cards'

The ground's chroma is at most 0.016 in kai's Graphite (rounds three and four, measured), against card art's median of 0.046
and top tenth of 0.120. A core test holds each tuning's peak chroma below card art's median (§9.2: "card art stays the strongest
colour"). Nothing is drawn inside a card. Material takes no colour from cards; the group markers stay content (§11).

## 8. Over the page

- **A menu, a tip, a note** stand on `hold(rect)`. `MaterialGround` draws the still tile again inside the rect, under
  the menu's words, with a feathered edge. The feather is a gradient, allowed in this file alone.
- **A dialog, the palette, a drawer** stand on `recede`. The ground draws itself again over the page at 88 %, the veil's
  alpha, and fades in over `NuMotion.FAST` like the flat looks' veil.

## 9. Stored, and shown

- `NeuePreferences.look` gains `"material"`. An older build reads an unknown look as Light (`NuLook.of`). `theme` is
  written as the nearest flat look: `INK` for a dusk, `PAPER` for a mist.
- Material's own settings are one object, `material`: far layer, far scale, boldness, pixel, speed, specks, intensity, the
  inks, ground and band (kai's Graphite by default), motion on or off.
  It is synced, except motion (device-only: a phone may want it off where the desk does not). Every field is sorted in
  `SyncedPrefs` and described in `AiSettings`. `OldDataTest` holds the shape the first build writes.
- Settings › Look offers Light, Dark and Material. Material's choices sit under it: far layer, scale, pixel, speed, motion.
- The studio photographs it: `tools/shoot.sh --look=material --material=<far layer>,<scale>,<pixel>`.

## 10. Open

- kai's far layer, its scale and boldness (§0, §3), the pixel size the studio's budget allows (§4), and the speed kai
  settles on (2× is theirs; the page reaches 4×).
- **The Lounge, a follow-up.** The first build offers guests Light and Dark only. The ground stays in `:table`, which the
  Lounge's page already compiles, so offering Material there later is a choice, not a port.
