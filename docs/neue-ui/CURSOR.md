# Neue UI — the cursor

kai, 2026-12-07: *"We'll make a new cursor, a triangle, that will still have captions but no box around the caption so it
aligns with our new UI."* It replaces Crop caption (Master UI's `docs/master-ui/CURSOR.md`, now history). NEUE-UI §8 is
the brief; board `21-cursor` is the picture; this file is the spec for what is built (slice 2).

| | Where |
|---|---|
| The arithmetic: states, captions, placement, steps, the shapes | `app/core/.../core/input/TriangleCursor.kt`, `CursorTarget.kt` — tested in `TriangleCursorTest` |
| The holder, the hooks, the caption layer, the shell's pointer | `app/table/.../neue/cursor/NeueCursor.kt` (`NeueCursor`, `Modifier.cursor`, `cursorPointer`, `cursorTip`, `CursorIconBox`, `CursorLayer`) |
| The triangle as each platform's own pointer | `NeueCursor.jvm.kt` (AWT), `NeueCursor.android.kt` (`android.view.PointerIcon`), `NeueCursor.wasmJs.kt` (none) |
| The Linux record | `cursor/` (the probe, and what X11 showed) |

## 1. The drawing

**One drawing for every ground**: a solid isosceles triangle, 16 dp along its axis and 11 dp across its base, its tip the
hotspot, its axis leaning 20° from vertical as a pointer leans, **paper with a 1 dp ink edge**. It reads on paper, on ink,
on card art and on Material's mid-tones; a system pointer cannot blend in `difference`, and paper edged in ink needs none.

| State | Pointer (`TriangleCursor.Pointer`) | Caption |
|---|---|---|
| At rest | `SOLID` | none |
| Over a target | `SOLID` | what a press does, when the words do not say it: the target's `caption`, an icon's `label`, or a `Tip` round it with its key — `Export the deck · Ctrl E` |
| Pressed | `HOLLOW` (its 1.5 dp line) | the caption stays |
| Disabled | `HALF` (half strength) | the `reason`, in quiet: `Nothing to redo` |
| Over text | `CARET` (a 20 dp caret capped by a small triangle) | `Edit` until the field has focus |
| Dragging, resizing | `RESIZE_H` / `RESIZE_V` (two triangles pointing apart along the axis) | its name and live value: `Pool 3 modules` |
| Busy | `SOLID` | `Working 48%` |
| Chessy's room | `HIDDEN`; the paw is drawn by the layer | her verb |
| A native field's menu (`NATIVE`) | the system's arrow | none |
| Focus (§6.6) | the focus mark: a small ink triangle (8 × 9 dp, ►) in the gutter before the control | none |

The caption is **Label** (12/16 Medium), never boxed: ink on a flat ground, quiet when it says why something is off, with
**a paper halo round each glyph** (`TriangleCursor.HALO`, 2 dp outside the letter, the ground's colour, shaped by the
letters and never a rectangle) so it reads over a dense column of words; and **paper with an ink edge round each glyph**
over a card (`emphasis`), where ink alone would sink into the art.

## 2. Where the caption stands

`TriangleCursor.captionAt`, `byPointer`, `stepped`:

- **By its target**: at the target's foot, `GAP` (4) under it, its words starting `BESIDE` (14) right of where the pointer
  came in. Placed when the pointer enters the target and **moved only when the target, its words or its bounds change** —
  a pointer crossing a word redraws nothing.
- **By the pointer, in steps**, for a target that is wide or tall (≥ 480 × 72 dp: a pane, a list row), a card, a field, a
  drag, busy, or a tip over nothing: under the triangle's base, beside it, and moved only when the pointer is **a whole
  line (24 dp)** from where it was placed — never frame by frame.
- It flips left of the pointer near the window's right edge, above near its foot, and never leaves the window.

## 3. What it costs — the budget

The rule (the coordinator, 2026-12-07): **no frame for a move that stays on its target; one frame per target entered.**

How it is met:

- **The triangle is the system's own pointer** where the platform can show a custom image (§4): `CursorIconBox` wears it
  on the window's root, in a scope of its own, so a new pointer (a press, a field entered) recomposes that box alone.
- **Nothing that changes on every move is read in a draw.** `NeueCursor.moved` writes `position` (a state, read only by the
  drawn fallback, Chessy's room and — polled, never observed — Ai's eyes) and works out the target and the caption in plain
  fields; it writes `pointer` and the caption (`shown`) only when they change. The hovered list and the hooks' bounds are
  plain fields too (Crop caption kept them in states its layer read on every frame).
- **The caption layer is a `graphicsLayer` of its own**, redrawn only when `shown` or the focus mark changes.
- **Where the platform cannot show the triangle** (the studio, headless; a browser), the layer draws it — one cached path,
  scaled in the draw, in a second layer of its own that alone reads `position`. That costs a frame per move, as Crop
  caption did for every move everywhere; it is the fallback, not the desk.

**Measured** in the studio (`tools/shoot.sh --page=settings --sweep=true [--sweep-rows=N] [--cursor=system|drawn]`): the
pointer swept across Settings at 1920 × 1080 in 8 px steps, row after row; after each move, whether the window would draw
(`FrameAskers.wantsFrame`), who waited for it (`FrameAskers.of`), and how many frames the cursor itself asked for
(`NeueCursor.framesAsked`: each write of a state its layer or the shell reads). Before is Crop caption at 2ee03ec, whose
layer read the pointer in its draw: one frame a move by construction, and the window's count agrees.

| | rows | moves | targets entered | **the cursor's frames** | the window's frames |
|---|---|---|---|---|---|
| Crop caption (before, 2ee03ec) | 4 | 952 | — | **952** (one a move) | 952 |
| The triangle as the platform's pointer (`--cursor=system`) | 4 | 952 | 4 | **26** | 952 |
| The same, a denser sweep | 24 | 5,712 | 31 | **100** | 5,712 |
| The triangle drawn by the app (`--cursor=drawn`, the headless fallback) | 4 | 952 | 4 | **978** (one a move) | 952 |

- **A move within a target, or over nothing, costs the cursor nothing.** Its frames are about three a target: one to
  place the caption on entering, one to take it away on leaving (moving straight from one target to the next is one), and
  one a step on a wide target whose caption follows the pointer a line at a time.
- **The window still draws on every move**, and the cursor is not why: every one of those frames was waited for by Ai's
  face in the bar (`AiAvatar.kt:120`), whose eyes follow the pointer while input keeps ambient motion awake
  (`docs/PERFORMANCE.md` §1), and a few hundred by page code's own `animate*AsState` (hover colours not yet moved to the
  kit). That is the next cost of a moving mouse, and it is not the cursor's.
- At rest the page asks for nothing (`restFps` 0 in `settings-paper.measure.json`, the studio's rest budget).

## 4. Each platform, honestly

| Platform | The triangle | Verified |
|---|---|---|
| **Linux (X11, and XWayland)** | an AWT custom cursor per state. **Java's X11 cursors have two colours and a one-bit mask**: the triangle is drawn without anti-aliasing (paper and ink are its only two colours anyway), and **half strength is a checker dither**, since a 50 % alpha is shown fully opaque | **Yes**, under Xvfb, the cursor X showed read back through XFixes (`cursor/Probe.java`, `cursor/read.py`): `cursor/x11-aa-solid.txt` — 24 × 24, hotspot 1,1, alphas {0, 255}, colours {black, white}, the triangle as drawn; `cursor/x11-noaa-dither.txt` — the dithered half. A 50 % triangle came back opaque, which is why the dither exists |
| **Windows** | an AWT custom cursor at the size the toolkit reports best (`getBestCursorSize`, 32 at 100 %, larger at higher scales), drawn anti-aliased at the screen's scale, alpha as drawn; drawn smaller rather than cropped where the best size is fixed | **No** — no Windows here. kai's machine is where it is seen first; if the alpha or the scale is wrong there, `-Dneue.cursor=drawn` puts the app's own drawing back |
| **macOS** | the same AWT path (NSCursor underneath), alpha as drawn, at the main screen's scale | **No** — no Mac here. Same switch |
| **Android with a mouse** | `android.view.PointerIcon.create(bitmap, hotspot)` at the display's density, wrapped by Compose's `PointerIcon(android.view.PointerIcon)` | **No** — the CI emulator has no mouse. A finger has no pointer; on a tablet a mouse sees the triangle, and the caption stays the desk's (the window's pointer watcher passes no position on a touch-first device, as before) |
| **The browser (the Lounge's page)** | none: the page installs no cursor and keeps the browser's arrow, as today | — (slice 7 owns the page) |
| **The studio (headless)** | drawn by the app (`drawsTriangle`), which is what its pictures show | the shots |

## 5. The hooks, unchanged

`Modifier.cursor(mode, caption, label, showsWords, reason, value, fontSize, singleLine, focused, slider, emphasis,
holdOnPress)` and `cursorPointer(…)` keep their parameters and meanings, and **`label` is still the screen-reader name**
(the hook is the semantics node; `ScreenReaderTest`). New: `Modifier.cursorTip(words, keys)`, which `Tip` now is on the
desk — a tip's words become the caption over anything inside that says nothing of its own.

What went: Crop caption's frame and arms, its snap and fade (180 ms and 120 ms), the busy marks ticking and the breathing
square, the difference-mode drawing, and `CropCaption` itself (its easing lives on as `FamilyEase`, for Ai World's
avatar). `FamilyCursor` is an alias of `NeueCursor` until slice 8.

## 6. Not yet

- **Carrying a card**: the carried card should be the pointer and the caption the drop's words (`DuelDrop`, the deck's).
  `NeueCursor.carrying` hides the triangle when set; nothing sets it yet (slices 4 and 6, where the deck's and the duel's
  carries are redrawn).
- The duel's focus ring (`DuelFocus`) becomes the focus mark at the focused card's corner in slice 6.
