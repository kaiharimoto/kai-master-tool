# Material — the spec (skeleton, waiting on kai's three answers)

Material is Neue UI's third look (`NEUE-UI.md` §9.2): a ground that is a coloured pixel matrix, subtle, layered and
alive, between Light and Dark. The design rounds are in `README.md` (round one, six grounds; round two, Tide's structures,
tunings and contrast). This file is what the app builds once kai has chosen; `NEUE-UI.md` §9.2 points here.

**Material changes the ground and nothing else.** The kit's type, grid, components and every rule of §1–§12 are the same
on all three looks. Everything below is the ground and the two tokens it hands the kit.

## 0. kai's answers

| Question | Answer | Round two's recommendation |
|---|---|---|
| The structure | *(kai)* | Mosaic |
| The tuning | *(kai, or a line copied from the page)* | Harbour |
| The contrast rule | *(kai)* | the spec's (ink 7 : 1, quiet 62 %) at a dusk or a mist; or quiet at 80 % nearer the middle |

The sections below hold for any answer. Where a number depends on one, it says so.

**Decided by the coordinator, 2026-12-07:** the contrast proof assumes no calming under words, which is comfort only
(§6); a structure that needs a second full-window draw bakes its mask into the tile, and the 2 ms budget is not relaxed
(§4); the Lounge's page offers Light and Dark only in the first build (§10).

## 1. The slots, filled (NEUE-UI §9.2)

| Slot | Material fills it with |
|---|---|
| `draw` | the structure, carrying Tide's field (§3), drawn as one image a step (§4) |
| `band` | the luminance the ground can take anywhere at any moment: the proof's extremes (§6), not under words alone |
| `ink`, `quiet` | white or black; quiet at 62 % (spec) or 80 % (nearer the middle), proved over the band |
| `selection`, `caret` | from ink, as Light and Dark |
| `recede` | the step slows to 0.4×, the wash and band fall to 30 %, the ground moves 0.03 toward its end of the band; drawn again over the page at 88 % |
| `hold(rect)` | the ground's still colour inside the rect, feathered 28 dp, no edge; drawn again over the page there |
| `still` | the last frame drawn; at rest, while it yields (§5), and with motion turned off |
| `budget` | 12 steps a second; at most 2 ms of repaint a step in software at 1920 × 1080 |
| `isDarkish` | true for a dusk, false for a mist |

## 2. Where it lives

- **`core` (commonMain, tested in commonTest)**, `core/look/material/`: the field (two noise octaves and the band, as
  pure functions of a clock), the structure (the mosaic's tree or the dither's threshold), the colour table, the tunings
  as data, and the contrast proof (§6). No Compose, no platform: the arithmetic is the design, and it is tested the way
  the rest of `:core` is.
- **`table` (commonMain)**, `theme/MaterialGround.kt`: the one file allowed motion and colour in chrome (§13's
  "Material's two exceptions"). It owns the step loop, the two bitmaps and the draw, and fills `Ground` and `NuColors`
  through `NuTheme(look = MATERIAL, …)`. It compiles for the desktop, Android and the Lounge's wasm page.
- **One seam, `GroundPixels`** (expect/actual): writes an `IntArray` into a bitmap made once. On Skia (desktop, wasm)
  that is `Bitmap.installPixels`; on Android, `Bitmap.setPixels`. Compose's common `ImageBitmap` has no write.

## 3. The field and the structure

*(Filled from kai's answers: the structure's rules as the page draws them, its constants, the tuning as data.)*

- The field is the page's: a 300 px octave and an 80 px octave on coarse grids (48 and 16 dp), read back bilinearly
  with their gradient; a Gaussian band crossing the window once a period.
- Colour is OKLab, through a table over (lightness, mix) built once per look and tuning. A step does no colour
  conversion outside the calm cells.
- The tuning is data: two inks (hue and chroma), ground and middle, cell, intensity, speed, the band's period, width,
  angle and strength.

## 4. A step

- **Waits on `Ambient.awaitAwake()`** (`docs/PERFORMANCE.md` §1). At rest, unfocused, hidden or away it holds its last
  frame and asks for nothing. `restFps` stays 0 on every page with Material on.
- **12 steps a second, by real time**: one step every 83 ms at most, never every vsync.
- **The arithmetic runs off the frame thread** (`Dispatchers.Default`, inside `Background.scope("material ground")`).
  It fills the back `IntArray`. Writing it into the back bitmap and swapping happen at the frame. The two arrays and two
  bitmaps are made once per window size (a resize settles first) and reused. **Nothing native is made per step.**
- **The draw is one `drawImage`** of the tile, scaled to the window with `FilterQuality.None`, in the ground's own
  `graphicsLayer`, so a step re-records the ground alone and the cards are replayed untouched. Round two measured this
  at 1.8 ms (Mosaic) and 1.9 ms (Dither) in headless Chromium's software canvas. The studio measures the real figure:
  the page's median repaint with Material on minus off, held at 2 ms in `tools/budgets.json` (a `groundMs` per page).
- **A structure that needs a second full-window draw does not fit in software.** Round two measured Drift, Grain, Loom
  and round one's lattice at 2.7–3.7 ms. If kai chooses one, its mask is baked into the tile (§3), a tile fine enough to
  carry the marks' shapes. The budget is not relaxed.

## 5. It yields

It holds its frame (`still`) while:
- a card is carried, a list or the pool scrolls, the deck re-fits or zen arranges;
- the app is past its memory warning;
- the person turned motion off (a setting), or the system asks for reduced motion (Android's animator scale at 0;
  the desk has no system signal, so the setting is the switch there).

One flag, `GroundRest`, is raised by those places. The loop reads it with Ambient's.

## 6. Contrast, proved

- **The proof is in core**: `MaterialContrastTest` sweeps the field over moments of the animation and every cell of the
  structure, takes the band's luminance extremes, and holds ink at 7 : 1 (or the rule kai chose) and quiet at 4.5 : 1
  over them, for every tuning. `NeueUiLawTest`'s contrast law reads the same band from `Ground`.
- **The proof assumes no quieting under words** (decided). The page quiets the ground under words (the fine octave goes, the wash
  and band halve), and in the app that needs the words' places. The kit can report them: `Words`, `Label`, `Title`,
  `Action` and `Field` register their bounds into a cell mask rebuilt when layout settles, never per frame. But a list
  scrolls words over unquieted ground before the mask catches up. So the quieting is comfort, never the guarantee.
- **What that costs** (swept on the round-two page, Mosaic and Dither in Harbour). With no quieting, the spec's rule holds
  white ink up to L 0.34, not 0.38, and black ink from
  0.78–0.80. Ink 4.5 : 1 with quiet at 80 % holds up to L 0.42 and from 0.64. So Harbour's ground moves from 0.35 to
  about 0.33 (or its intensity drops), and the middle grounds become 0.42 and 0.64–0.66. The final numbers come from the
  core proof, not from the page.

## 7. Colour stays under the cards'

The ground's chroma is at most 0.033 in every tuning (round two, measured), against card art's median of 0.046 and top
tenth of 0.120. A core test holds each tuning's peak chroma below card art's median (§9.2: "card art stays the strongest
colour"). Nothing is drawn inside a card. Material takes no colour from cards; the group markers stay content (§11).

## 8. Over the page

- **A menu, a tip, a note** stand on `hold(rect)`. `MaterialGround` draws the still tile again inside the rect, under
  the menu's words, with a feathered edge. The feather is a gradient, allowed in this file alone.
- **A dialog, the palette, a drawer** stand on `recede`. The ground draws itself again over the page at 88 %, the veil's
  alpha, and fades in over `NuMotion.FAST` like the flat looks' veil.

## 9. Stored, and shown

- `NeuePreferences.look` gains `"material"`. An older build reads an unknown look as Light (`NuLook.of`). `theme` is
  written as the nearest flat look: `INK` for a dusk, `PAPER` for a mist.
- Material's own settings are one object, `material`: structure, tuning, the tuning's overrides, rule, motion on or off.
  It is synced, except motion (device-only: a phone may want it off where the desk does not). Every field is sorted in
  `SyncedPrefs` and described in `AiSettings`. `OldDataTest` holds the shape the first build writes.
- Settings › Look offers Light, Dark and Material. Material's choices sit under it: structure, tuning, contrast, motion.
- The studio photographs it: `tools/shoot.sh --look=material --material=<structure>,<tuning>,<rule>`.

## 10. Open

- kai's three answers (§0), then §3's constants copied from the page and §6's grounds from the core proof.
- **The Lounge, a follow-up.** The first build offers guests Light and Dark only. The ground stays in `:table`, which the
  Lounge's page already compiles, so offering Material there later is a choice, not a port.
