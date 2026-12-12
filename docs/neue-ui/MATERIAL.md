# Material — the spec

**Final: kai's choice of 2026-12-08** (round five). The Neue UI session builds it from this file. Material is Neue UI's
third look (`NEUE-UI.md` §9.2): a ground that is a coloured pixel matrix, subtle, layered and alive, between Light and Dark.
How it was found is `material/README.md` (five design rounds).

**What is normative.**
- `tools/neue-ui-material/material.js` is the reference implementation: round five's page engine cut down to kai's
  choice. It is proved to draw exactly the page kai chose from (§9), and the goldens in `material/golden/` hold the CPU
  path to its pixels.
- `tools/neue-ui-material/material.sksl` is the same drawing as a runtime shader, **the primary path** (§4). It is held to
  the CPU path by measurement, not word for word: 99.993 % or more of every golden case's pixels are identical (§9).
- The formulas below say what both do so they can be read. **Where this text and the code differ, the code is right.**

**Material changes the ground and nothing else.** The kit's type, grid, components and every rule of `NEUE-UI.md` are the
same on all three looks.

## 0. kai's choice

kai, verbatim, the page's settings line:

> Material r5 · Halftone · ambient Weather · pointer part 1.00, wake 0.60/400, light 1.00/400 · character 1.00 · colour
> own · inks 147° 0.020 / 320° 0.016 · ground 0.30 · far 4× · boldness 0.31 · specks +0.055 · intensity 1.00 · pixel 1 ·
> speed 2.2× · ink 7 : 1 · quiet 62 %

| | kai's value |
|---|---|
| Structure | **Halftone**: clusters on a 45° screen (the far layer), Drift's translucent dots (the middle), Drift's specks (the near) |
| Ambient | **Weather**: the layers wander in gusts, a quick wash, the band swelling the clusters and leaning the screen as it crosses |
| The pointer | **Part** 1.00 (the layers part by depth), **Wake** 0.60 over 400 dp, **Light** 1.00 over 400 dp; nothing else |
| Character | **1.00**, fluid: offsets in sixteenths of a pixel, reactions easing in over 0.58 s |
| Colour | ink A 147° chroma 0.020, ink B 320° chroma 0.016, ground L 0.30; fixed over time, no pointer tint |
| Far layer | 4×, boldness 0.31 |
| Amounts | specks +0.055, intensity 1.00 |
| Pixel | **1 dp** (cell 2) |
| Speed | 2.2× |
| Band | every 40 s, width 0.40, angle 0° (it travels top to bottom), strength 1.0 |
| Contrast rule | **the spec's**: ink 7 : 1, quiet 62 % at 4.5 : 1; nothing changes under words |

**One change to kai's page setting** (the coordinator's, and kai is told): the page kept going when its window was not
focused. **In the app, Material rests with Ambient**: after a minute with no input, and at once when the window loses
focus. It freezes on its last frame, and input resumes it with time continuous (§5). Ground that kept going while
unfocused is what leaked 52 GB overnight, and the studio holds every page to 0 frames at rest.

**Decided earlier** (coordinator, 2026-12-07): the contrast proof assumes nothing calms under words; one image a step,
with any mask baked into it; the 2 ms budget is not relaxed; the Lounge's page offers Light and Dark only in the first
build (§12).

## 1. The slots, filled (NEUE-UI §9.2)

| Slot | Material fills it with |
|---|---|
| `draw` | the three layers, drawn by one runtime shader from a step's small inputs (§4); where there is no shader, baked into one image a step by the CPU and drawn with one `drawImage` |
| `band` | relative luminance **0.0174 to 0.0669** anywhere, at any moment, with the pointer anywhere (§7); quiet keeps **4.63 : 1** over it |
| `ink` | **white**, at 8.98 : 1 or more over the band (the rule asks 7) |
| `quiet` | white at **62 %**, at 4.63 : 1 or more (the rule asks 4.5) |
| `selection`, `caret` | from ink, as Dark's |
| `recede` | under a dialog, the palette or a drawer: the ground 0.03 darker, every layer at 30 %, time at 0.4×, drawn again over the page at 88 % (§10) |
| `hold(rect)` | under a menu, a tip or a note: the layers fade to the flat ground inside the rect over 28 dp, drawn again over the page there with a soft edge (§10) |
| `still` | the last frame presented; at rest (§5), while it yields (§6), with motion off or reduced |
| `budget` | 15 steps a second awake, 0 at rest. The shader path: the CPU at most 3 % of a core awake. The CPU path: at most 2 ms a frame to draw at 1920 × 1080 on software Skia, and 10 % of a core, held by a ladder (§4) |
| `isDarkish` | **true** (ground L 0.30) |

Non-text strokes of the kit (rules, outlines, the selected card's frame) use Dark's alphas of ink over the ground.
Words are only ink or quiet.

## 2. Where it lives

- **`core` (commonMain)**, `core/look/material/`: everything that is arithmetic, pure Kotlin, tested in commonTest.
  - The port of `material.js`: the tables, the field, the clock, the pointer's state, `nodes`, `rows`, `specks` and the
    band. It is the CPU path, and the goldens (§9) and the contrast proof (§7) test it.
  - `MaterialShaderInputs`: what the shader is handed each step (the port of `Ground.shaderInputs()`).
  - kai's settings as data (`MaterialSettings.KAI`).
- **`table` (commonMain)**, `theme/MaterialGround.kt`: the one file allowed motion and colour in chrome (the law's
  "Material's two exceptions").
  - It owns the step loop (§4), chooses the path, and fills `Ground` and the tokens through `NuTheme(look = MATERIAL, …)`.
  - The shader's source, `material.sksl`, is a resource beside it. It is compiled once through `:builder`'s
    `compileStageShader` (desktop `RuntimeEffect`, Android 13+ `RuntimeShader`), which answers null where there is no shader.
  - It compiles for the desktop, Android and the Lounge's wasm page.
- **The seam needs two small additions** (`:builder`'s `ShaderUniforms`):
  - `floats(name, FloatArray)` for the wake's trail (Skiko's `RuntimeShaderBuilder.uniform(name, FloatArray)`,
    Android's `setFloatUniform(name, float[])`);
  - `image(name, bitmap, repeat, nearest = true)`: today the seam samples images linearly, and the shader's inputs are
    numbers packed into bytes that must be read exactly.
- **One more seam for the CPU path, `GroundPixels`** (expect/actual): writes the `IntArray` into one of two bitmaps made
  once per size. On Skia (desktop, wasm) the bitmap's own pixel memory is written; on Android it is `Bitmap.setPixels`.
  If a Skiko call allocates native memory per call, it is not used per step: `MaterialAllocTest` holds native
  allocations per step at 0.

## 3. The routine

The units: `W × H` is the window in dp and `k` device pixels a dp. The canvas is `cw = round(W·k) × ch = round(H·k)`.

- **The tile.**
  - Its pixel is `pp = max(1, round(1·k))` device pixels, `round` being kai's pixel 1 dp.
  - It is `cols = ⌈cw/pp⌉ × rows = ⌈ch/pp⌉` tile pixels, `s = k/pp` tile pixels a dp.
  - Nodes sit every `2^sh` tile pixels, where `sh = clamp(round(log2(16k/pp)), 1, 4)` (about 16 dp apart). There are
    `nc = (cols >> sh) + 2` by `nr = (rows >> sh) + 2` of them. Node `(i, j)` stands at
    `x = min(W, (i·2^sh + 2^(sh−1))/s)`, `y` likewise.
- **kai's numbers**, derived once:
  - the far unit `F = 1 + (2·4 − 1)·0.31 = 3.17` px and the screen's pitch `Q = F√2 = 4.483` px;
  - the dots' strength `A = 0.025 + 0.10·1 = 0.125` and the colour scale `Cm = 0.45 + 0.6·1 = 1.05`;
  - the clusters' depth `range = (0.15 + 0.85·0.31)·0.125/0.075 = 0.689`.
- **The colour table** (48 mixes × 160 lightnesses), built once.
  - Mix `m = mi/47` runs from ink A to ink B: `a = (aA + (aB − aA)·m)·Cm`, the same for `b`. Ink A is
    `aA, bA = 0.020·(cos, sin)(147°)` and ink B is `0.016·(cos, sin)(320°)`.
  - Lightness is `L = 0.30 + (−0.14 + 0.32·li/159)`.
  - OKLab goes to linear sRGB (stored as 32-bit floats), then to bytes through the 4096-entry encoding table, packed
    little-endian RGBA, alpha 255. The lightness offset `dl` maps to `li = trunc((dl + 0.14)·159/0.32 + 0.5)`, clamped
    to 0…159.
- **The field.**
  - A seeded Perlin noise: an LCG from 1337 shuffles the table and turns the gradients. `n3` blends two octaves'
    planes. A fine grid of 16 dp and a coarse one of 48 dp.
  - Each step, at field time `T`:
    - the slow octave is `NC = n3(x/300, y/300 − 0.010·T, 0.022·T)` on the coarse grid;
    - the fine octave is `NF = n3(x/80 + 0.025·T, y/80, 0.06·T + 2)` on the fine grid, every row on a field's first
      step and after that **the rows of the step's parity only** (the parity is part of the state, §5);
    - the wash is `N = 0.62·NC + 0.38·NF`.
  - The band is a Gaussian front, `SB = exp(−((y − s)/w)²)`. Its width is `w = max(40, 0.2·H)`, and its position
    `s = −1.6w + frac(T/40)·(H + 3.2w)` crosses the window top to bottom once every 40 s of field time.
  - A node reads `SN` (the wash), `SNF` (the fine octave) and `SNC = (SN − 0.38·SNF)/0.62` (the slow octave) bilinearly,
    and `SB` at its place.
- **The clock** (Weather). Ground time advances `dt = awake seconds × 2.2 × (0.4 under a dialog)`.
  - `T += 1.6·dt`, the wash.
  - Each layer `l` (far, middle, near) moves `offset += v_l(t)·dt`. Its velocity is
    `v_l = speed0_l·(cos a, sin a)·1.4·(1 + 0.6·0.9·cos(2πt/37 + l))`, with heading `a = head0_l + 2πt/period_l` and
    periods 420, 660 and 780 s (`speed0`, `head0` are literals in `material.js`).
  - Offsets **integrate**, so nothing jumps when time is uneven.
- **The pointer** (kai's three). The pointer is at `x, y` (dp); `nx, ny` give it across the window, −1…1.
  - **The envelope** `env` eases toward 1 while the pointer is in the window and moved in the last 3 s (τ 0.58 s), else
    toward 0 (τ 1.74 s).
  - **Part.** `nx, ny` ease into `snx, sny` (τ 0.62 s), and each layer's offset gains `snx·depth_l·1.6` (depth 3, 8 and
    16 dp, far to near).
  - **Wake.** A trail point is kept each time the pointer is more than 100 dp from the last one: at most 40, each for
    1.6 s, weighted `1 − age/1.6 s`.
- **The nodes.** Each node works out every colour and amount a pixel near it can take. `g = 1 − max(hold, recede)` and
  `fall(d², r) = (1 − d²/r²)²` within `r`.
  - **Darkness:** `dark = 0.42 − 0.7·SNC + 0.25·SB + 0.06·sin(2πt/11 + 4·SNC)`.
    - **Light** (within 400 dp while `env > 0.01`): `dark −= 0.3·fall·env`.
    - **Wake:** `dark −= 0.6·0.45·min(1, Σ fall(d_p², 400)·w_p)`.
  - **A cluster's area:** `THR = clamp(dark, 0.03, 0.8)·Q²/π`. The band leans the screen by `LEAN = 0.5·SB·Q·0.3`.
  - **The mix row:** `M = clamp(0.5 + 0.9·SN + 0.45·SB, 0, 1)`.
  - **Two kinds of place.** Inside a cluster `fo = −0.055·range·g`; the ground between has `fo = 0`. Drift's dot there is
    `0.41·fo + 0.59·dot`, with `dot = (A·(0.7·SN + 0.75·SB·1.2) + 0.024)·g`.
  - **The specks:** a speck is `fo` mixed toward `0.055·g` at 35, 60 or 90 %. Its chance is
    `(0.01 + 0.06·SB + 0.025·max(0, SNF − 0.1))·1.4·0.8·g`, times `1 + 4·fall·env` under Light.
  - **The layers' offsets** for the step are set last, in tile pixels: the far and the middle layer in sixteenths of a
    pixel (character 1), the near in whole pixels.
- **The rows** (the far layer and the dots), for each tile pixel `(u, v)` and its node:
  - **The screen.** Coordinates run `a = (fx − v − fy) mod Q` and `c = (fx + v + fy) mod Q`, both stepping +1 per pixel
    and wrapping at `Q`. The pixel is inside a cluster when `(a + LEAN − h)² + (c − h)² < THR` (`a + LEAN` wrapped into
    `[0, Q)`), with `h = Q/2 − 0.5`.
  - **The dots.** One pixel in each 2 × 2 carries the middle layer's dot, shared between the four by the middle offset's
    fraction (bilinear). A share of 0.02 or less is the far colour alone; above that, the lightness is
    `fo + (dot − fo)·share`.
- **The specks** are in front. Each 2 × 2 cell of the near layer's grid draws its speck where `hash(cell, 3)` is under
  the chance at the speck's place. Its place in the cell and its strength (by how far the chance is passed, in steps of
  0.008·0.4 and 0.008·0.75) come from the same integer hash.

## 4. A step, two paths, and their budgets

### 4.1 The loop (both paths)

- It waits on `Ambient.awaitAwake()` (`docs/PERFORMANCE.md` §1).
- Awake, it takes **15 steps a second** by awake time: one every 66.7 ms. The remainder carries to the next step, so the
  cadence is steady, and a late step is never made up twice; `dt` is capped at four steps.
- Each step presents one new picture: **15 a second while awake**, never every vsync, and **0 at rest**.
- The pointer's ease (§3) runs each step, by the awake time between steps.
- A step not done when the next is due delays it. The cadence stretches and no frame is dropped.

### 4.2 What is state and what is not

The shader can only compute what is a pure function of the pixel and what it is handed. In kai's Material that is almost
everything:

| Part | Where it is computed | State? |
|---|---|---|
| The clock: ground time, field time, the three layers' offsets | the CPU, each step: a few doubles | **state**: the offsets integrate Weather's wandering, gusting velocities |
| The wash `N` (the slow octave and the fine) | the CPU, each step, on the 16 dp grid: the field image | a function of field time, kept on the CPU because the noise needs its tables |
| The fine octave `NF` | the CPU, the rows of the step's parity | **state**: half its rows are one step old, which is part of kai's pixels (the page did it so) |
| The band, the breath | the shader, from four uniforms and a phase | stateless |
| Each node's amounts (darkness, cluster area, lean, mix, dot, speck chance) | the shader, per pixel at its node | stateless, given the field image and the uniforms |
| Light | the shader | stateless, given the pointer and the envelope |
| The envelope and the parallax (`env`, `snx`, `sny`) | the CPU, each step | **state**: eased |
| Wake's trail (at most 40 points, each with its weight) | the CPU, each step: a uniform array | **state** |
| The far screen, the dots' share | the shader | stateless, given the offsets (reduced on the CPU, below) |
| The specks' hash | the CPU, an image of a window of cells | stateless, but integer arithmetic the shader languages do not have (§4.5) |
| The colour table | the CPU, an image, made when the settings change | stateless |
| A menu's hold, a dialog's recede | the shader, from up to two rects and a number | stateless |

### 4.3 The shader path (primary)

Where the shader is enabled and `compileStageShader` answers (the desktop on a GPU), the ground is one rectangle filled by
`material.sksl`.

- **Each step, the CPU makes** (`MaterialShaderInputs`):
  - the field image: the fine grid, two texels a point (`N`, then `NF`), each 24-bit fixed point over [−2, 2) in opaque
    RGB. That is 246 × 71 texels at 1920 × 1080, 70 KB.
  - 29 uniforms (59 floats) and the trail's 120 floats.
  - **The offsets reduced on the CPU in doubles**: the far screen's two phases `(fx ∓ fy) mod Q`, the dots' fractions and
    parities, the specks' cell parity. A 32-bit float would lose the sixteenths of a pixel against `material.js`'s large
    bias.
- **Made only when they change:**
  - the colour table (160 × 48), when the settings or the recede change;
  - the specks' hash window, the cells in view and 64 more each way. It is made again only when the near layer has drifted
    past that margin, about every minute and a half in Weather: 10.6 ms each time at 1920 × 1080.
- **The shader**, per device pixel:
  - its tile pixel (`floor(p / pp)`) and its node;
  - the node's amounts from eight texels of the field image;
  - the far screen, the dots' share, the speck's place and chance;
  - one texel of the colour table as the colour.
  The colour is the table's own bytes, so the shader's output is never a colour the CPU path could not draw.
- **Where its output is kept.**
  - The Android app uses §4.4 on all API levels. RuntimeShader stays covered by the parity test.
  - On the desktop Compose replays the ground's recorded drawing on every window frame, so the shader runs once per
    window frame. Its GPU time is then held per frame (below), and if it is over, its output is drawn once a step into a
    GPU image and that image is drawn per frame.
- **Budgets** (in `tools/budgets.json` where the studio can measure them):
  - **The CPU at most 3 % of one core while awake, 0 at rest.** Measured in V8 (`material.js`): field 0.35 ms and field
    image 1.23 ms a step at 1920 × 1080, so **2.4 %** of a core at 15 steps a second. The laptop is 1.1 %, the phone 0.4 %.
    The studio measures the port's figure by running this half alone (`groundShaderCpuPct`); it has no GPU.
  - **The frame thread at most 0.2 ms a frame** to record one rectangle with a shader brush.
  - **The GPU at most 1 ms a frame at 1920 × 1080 on kai's PC**, measured there with the palette's *Show frame times*,
    Material on minus off. Per pixel it is about a dozen texel reads (eight for the node, one colour, one hash), ~150
    arithmetic operations, and the trail's 40 points while the wake is out.

### 4.4 The CPU path (fallback)

Where there is no shader the ground is drawn as `material.js` draws it: the tile baked by the CPU, one `drawImage` a
step. That covers the Android app, a driver that refuses, desktops on software rendering (a VM, a remote desktop)
and the studio, whose software Skia runs the shader at about half a second a frame at 1920 × 1080 (51 ms at 640 × 360,
measured with skia-python).

- **The arithmetic runs off the frame thread**, in `Background.scope("material ground")` on `Dispatchers.Default`, in the
  order of §3: field, nodes, rows, specks. The rows may be split into bands on two workers and joined before the specks:
  rows are independent, so the pixels are the same.
- **Measured** (`material.js` in V8, median of 20 steps with the pointer in play):

  | Window | Tile | Arithmetic a step | At 15 steps a second |
  |---|---|---|---|
  | desk 1920 × 1080, 1x | 1920 × 1080 | 23.6 ms (rows 19.3, specks 2.4, nodes 1.5, field 0.4) | 35 % of a core |
  | desk 1920 × 1080 dp, 2x | 1920 × 1080 | 26.8 ms | 40 % |
  | laptop 1366 × 768, 1x | 1366 × 768 | 12.0 ms | 18 % |
  | laptop 1440 × 900 dp, 2x | 1440 × 900 | 14.7 ms | 22 % |
  | phone 412 × 916 dp, 2.625x | 361 × 802 | 3.5 ms | 5 % |
  | tablet 1280 × 800 dp, 2x | 1280 × 800 | 11.5 ms | 17 % |

- **Budget: at most 10 % of one core while awake, 0 at rest.** It is held by a ladder, chosen from the last 30 steps'
  measured cost and changed at most every 10 s, so it never flickers between rungs:
  1. 15 steps a second;
  2. 7.5 steps a second;
  3. 5 steps a second;
  4. 5 steps a second, the tile at twice kai's pixel **while it moves** (a quarter of the work).
  - The motion stays continuous on every rung, because the offsets integrate time: fewer steps are a coarser cadence,
    not a slower ground.
  - **Kai's look at rest is never dropped.** When the ground comes to rest on rung 4, one full-resolution step at the
    same moment is drawn before it holds, so the still frame is always kai's pixel 1.
  - Nothing else ever drops: not the colours, the structure, the reactions or the character.
  - In V8 figures, the desk at 1920 × 1080 lands on rung 4 (about 3 %), the laptop on rung 2 (9 %), and a phone on rung 1
    or 2 by its CPU.
- **The frame thread's cost: one `drawImage`** of the presented bitmap.
  - It is opaque (no blending), drawn with `FilterQuality.None` at the integer scale `pp`, in the ground's own
    `graphicsLayer`. A step re-records the ground alone, and the cards are replayed untouched.
  - Budget: **at most 2 ms a frame at 1920 × 1080 on the studio's software Skia**, as the page's median repaint with
    Material on minus off (`groundMs`). The page measured 2.63 ms in headless Chromium, which includes an upload of the
    pixels the app does not make, so the app's figure is the studio's. **If the studio measures over 2 ms, kai is told
    before it ships.** The pixel stays kai's 1.
- **Android stability**. The worker publishes a complete opaque tile and its pixel pitch together. The previous frame stays visible until its replacement is ready. This avoids partially updated shader inputs and density resampling when the tile size changes. The phone walk samples consecutive Material frames for flashes.
- **Android on this path**: the same loop and ladder. Each step writes one of two bitmaps (`setPixels`), uploaded as a
  texture: 1.2 MB a step on a phone. The emulator walk (`NeueSmokeTest` on an image below API 33) holds the rung chosen, the draw
  at most 1 ms, and 0 frames at rest.
- **Memory**: two `IntArray`s and two bitmaps of the tile, about 33 MB at 1920 × 1080, made once per window size after a
  resize settles. **Nothing native is made per step**, on either path.

### 4.5 What the shader path cannot do as the page did, said rather than approximated

- **The specks' hash.** The shader languages the app can use refuse bitwise operators and have no unsigned integers.
  Skia m144's runtime effects answer "operator '&' is not allowed", and AGSL keeps GLSL ES 1.0's limits. So `ih` cannot
  run in the shader as written. The CPU makes the hash window instead (§4.3), exactly as `ih` gives it: the specks fall
  where the CPU path's do. Nothing of kai's is lost.
- **32-bit floats.** The shader computes in 32-bit floats, the CPU path in doubles, and pixels whose decision lands within
  a rounding of a threshold go the other way. Measured (§9): 99.993 % or more of every case's pixels identical, the worst
  single step 99.976 %. The others are a pixel on a cluster's exact edge (at most 10 of 255 apart) or a lightness rounded
  to the next step of the table (1 or 2 of 255).
- **Kai's values are all reproduced.** Inks, ground, far 4×, boldness, specks, intensity, pixel 1, speed, the band,
  Weather, Part, Wake and Light, and character 1 are each a uniform or an input image. No value is changed or rounded
  beyond the above.
- **Wide-gamut Android screens**: the colour table must reach the shader as an sRGB-tagged image, so that a Display P3
  window converts it as it does every other sRGB colour. To be confirmed on a device in the first build.

## 5. Rest and resume

- **Rest** is Ambient's. It comes after a minute with no input (Ai working holds it awake up to ten minutes, by Ambient's
  rule), and at once when the window loses focus or is minimised.
  - On rest the loop stops taking steps. A step already computing finishes and is presented: at most one more frame,
    within 66 ms.
  - After that nothing is asked for. The frame on screen is the last step presented, and the state kept is the state that
    drew it: the clock, the layers' offsets, the field and its parity, and the pointer's envelope, parallax and trail.
- **Time is awake time.**
  - Everything in Material reads one monotonic clock that does not run while the ground rests: the step cadence, the
    pointer's ages and eases, and `now` in §3. In nanoseconds it is the total minus the sum of the rests.
  - So a rest of a minute or a night is no time at all to the ground.
- **Resume** comes on the input that wakes Ambient.
  - That input is ordinary input: a pointer move enters the pointer's state at the awake time.
  - The cadence starts afresh: the first step comes one step period later, with `dt` of one step.
  - The step is a normal one: no catch-up, no reset, and **the field is never recomputed whole on a resume** (only at a
    new size), so its fine octave keeps its parity. The picture continues from the frozen frame as if the rest had not
    happened. **No jump shows.**
  - The envelope continues from its frozen value: 0 after a minute's idle, or easing out if the pointer had left before a
    focus loss.
- **Held by tests.**
  - `MaterialRestTest` replays the first golden case with a gap of ten minutes of wall-clock time injected at step 30,
    and asserts the same hashes as without it.
  - The studio's `restFps` stays 0 on every page with Material on.
- **A resize** rebuilds the buffers at the new size and computes the field whole once. The clock carries on: the picture
  changes because the window did, not because time jumped.
- **Motion off, or reduced motion:** the ground shows one step at its current time and takes no more.

## 6. It yields

It holds its frame (`still`), as at rest but without Ambient, while:
- a card is carried, a list or the pool scrolls, the deck re-fits or zen arranges;
- the app is past its memory warning.

The places that raise it set one flag, `GroundRest`, which the loop reads with Ambient's. While it holds, the pointer's
state still updates (it is plain values), so the first step after takes up where the pointer is.

## 7. Contrast, proved

- **`MaterialContrastTest`** (core) sweeps what the ground can draw at 1920 × 1080:
  - the field at 25 moments over 120 s of field time;
  - the pointer at nine places with the envelope at 1 and a full trail (every reaction at full strength);
  - every node's colours (cluster, ground, dot, all three specks) through the table.
- **The result** is the band's relative luminance, **0.01735 to 0.06691**. White ink keeps **8.98 : 1** over it and
  quiet (white at 62 % over the band's bytes) **4.63 : 1**. The rule asks 7 and 4.5.
- `golden.js` writes the same figures into `material/golden/cases.json`.
- **The pointer cannot leave the band.** A reaction only grows, shrinks or moves marks the ground already draws, from the
  same table, so the proof covers it by construction.
- **Nothing changes under words** (decided). The margin is quiet's 0.13. Any change that spends it fails CI, and a change
  to Material that needs more is kai's call.
- `NeueUiLawTest`'s contrast law reads `band` from `Ground`.

## 8. Colour stays under the cards'

- The ground's chroma, measured on what it draws (OKLab): **median 0.006, 98th percentile 0.017, highest 0.022**. Card
  art's median is 0.046 and its top tenth 0.120.
- A core test holds the highest drawn chroma under card art's median.
- Nothing is drawn inside a card. Material takes no colour from cards, and the group markers stay content.

## 9. Same pixels

- **The chain of proof.**
  1. `tools/neue-ui-material/golden.js` drives round five's page (kai's state, set through `materialState`) and
     `material.js` through the same steps in Chromium: still, the pointer arriving, crossing, resting and leaving; a
     menu held; a dialog receding. The tiles are **identical, word for word, at all 91, 31 and 31 steps**. That proves
     `material.js` is the page kai chose from.
  2. It then writes the goldens from `material.js`: five cases (desk at 1x and 1.5x, a phone at 2.625x, a menu, a
     dialog), each with its inputs step by step, an FNV-1a hash of the tile after every step, and the final tile as a
     PNG. It also writes kai's colour table (`lut.json`) and the hashes of the encoding and noise tables. The pointer
     changes 80 of the first case's 91 hashes, so the reactions are covered.
  3. **`MaterialGoldenTest`** (core commonTest) checks in diagnostic order: the tables' hashes, the colour table, then
     each case step by step. It stops at the first mismatch and writes the port's tile beside the golden PNG under
     `build/material/`.
- **Regenerating.** The goldens are committed and change only when kai changes Material: run
  `node tools/neue-ui-material/golden.js`, which refuses to write if `material.js` and the page differ.
- **What the port must keep for exactness** (floating point is not associative):
  - the expressions in `material.js`'s order;
  - 32-bit floats wherever `material.js` stores into a `Float32Array` (the noise grids, the gradients, the linear colour,
    `fO`, `dO`, `dS`, `THR`, `LEAN`, `LUTY`, `CH`), read back as doubles;
  - `StrictMath` for `sin`, `cos`, `exp` and `pow` (fdlibm, as V8);
  - the wander constants as the literals given;
  - `java.lang.Math.round`, never `kotlin.math.round` (that one rounds ties to even);
  - `toInt()` for `| 0`, `Int` arithmetic for `Math.imul`, `>>`, `>>>` and `&`, and `%` on doubles as Kotlin's `rem`.
- **Performance work keeps these hashes.** That is the raster comparison CLAUDE.md asks of any change "for speed".
- **The shader path against the CPU path.** `tools/neue-ui-material/shader-parity.py` renders `material.sksl` on Skia's
  CPU raster backend (skia-python), which runs runtime effects in 32-bit floats as a GPU does. It uses the inputs
  `material.js` hands it (`shader-inputs.js`) at seven steps of every golden case, and compares pixel by pixel with
  `material.js`'s own tile:

  | Case | Identical | Largest difference |
  |---|---|---|
  | desk 640 × 360, k 1 (the pointer in play) | 99.9942 % | 10 of 255 |
  | desk 640 × 360, k 1.5 | 99.9996 % | 8 |
  | phone 412 × 916, k 2.625 | 99.9957 % | 10 |
  | a menu held | 99.9926 % | 9 |
  | a dialog receding | 99.9997 % | 3 |

  The worst single step is 99.976 %. **`MaterialShaderParityTest`** holds the port the same way:
  - on the desk (jvmTest), the shader on Skiko's raster backend against the CPU path, at every golden case's seven
    steps: at least 99.95 % identical, and no pixel more than 12 of 255 apart;
  - on Android, the same test on an emulator image of API 33 or later, through `RuntimeShader`.

## 10. Over the page

- **A menu, a tip, a note** stand on `hold(rect)`. The layers fade to the flat ground inside the rect over 28 dp: a 4 dp
  grid, `max` over the rects held, read as `g` in §3. The ground is drawn again over the page inside the rect, its alpha
  a 12 dp blur of the rect, so the menu's words stand on ground with no edge. The blur is made once per rect, in this
  file alone.
- **A dialog, the palette, a drawer** stand on `recede` alone, never `hold` as well: the ground 0.03 darker, every
  layer at 30 %, time at 0.4×. It is drawn again over the page at 88 %, fading in over `NuMotion.FAST` as the flat
  looks' veil does.

## 11. Stored, and shown

- `NeuePreferences.look` gains `"material"`. An older build reads an unknown look as Light (`NuLook.of`); `theme` is
  written as `INK`, Dark being the nearest flat look.
- Material's settings are one object, `material`, in the page's round-five shape (`material/golden/cases.json` has it),
  with kai's values as defaults. It is synced, except `motion` (on or off), which is device-only: a phone may want it off
  where the desk does not. Every field is sorted in `SyncedPrefs` and described in `AiSettings`, and `OldDataTest`
  holds the first build's shape.
- Settings › Look offers Light, Dark and Material, and under Material one switch: Motion. kai's tuning is not exposed as
  sliders; the design page is where it is tuned, and its line reads straight into `material`.
- The studio photographs it: `tools/shoot.sh --look=material [--material-pointer=x,y]`.

## 12. Open, and hand-off notes

- `NEUE-UI.md` §9.2 on `claude/neue-ui` names this file at its old place, `docs/neue-ui/material/MATERIAL.md`; it is now
  `docs/neue-ui/MATERIAL.md`.
- **The Lounge, a follow-up.** Guests get Light and Dark in the first build. The ground stays in `:table`, which the
  Lounge's page compiles, so Material there later is a choice, not a port.
- **Part on a phone** follows the tilt where it is given: on Android the rotation-vector sensor, registered on waking and
  released at rest, sampled at the step's rate. Elsewhere it follows the last touch.
- If the studio's `groundMs`, `groundShaderCpuPct`, or kai's desk's GPU time comes in over budget, kai hears it before
  anything is changed.
- The shader path's GPU time can only be measured where there is a GPU: on kai's PC (the palette's *Show frame times*)
  and on a device. The studio and CI measure everything else.
