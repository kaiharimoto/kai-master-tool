# UI toolkit trials (R0)

`docs/perf/RUST-PLAN.md` asks R0 for "a small UI trial of Instrument Sans and all three looks", compared with the
studio "before committing to a toolkit". Each folder here is one toolkit drawing the type specimen
(`fixtures/README.md`, `ui/specimen/`), and `cargo xtask specimen --candidate` says how near its pictures are to
Kotlin's.

These are measurements. Nothing here ships, nothing in the workspace depends on it, and CI does not build it. Each
trial is a package of its own with its own lockfile, outside the workspace, so `cargo xtask deps` (licences, no
network package) says nothing about what a trial pulls in. Which toolkit the rewrite is built on is kai's decision;
this folder is the evidence for it.

## Protocol

Written and committed before any trial was.

1. **A trial draws from the brief.** `cargo xtask specimen --brief <folder>` writes one file a picture: the page,
   the tokens, the styles, each line's words and place, each swatch's layers, and what Kotlin's picture was drawn
   with. It holds none of Kotlin's answers. A trial reads that folder and the two font files, by path, and nothing
   else: no system font, no network, no file under `fixtures/ui/specimen/`.
2. **It writes twelve pictures and says what it measured.** `<name>.png` and `<name>.json` in the form
   `fixtures/README.md` gives. Widths, baselines and box heights come from the toolkit's own layout. A measure the
   toolkit cannot give is left out, which is wrong at the layout step and costs nothing else. `settings` lists every
   setting changed from the toolkit's defaults, and for each thing the reference was drawn with (`drawnWith` in the
   brief, and each style's line height rule) whether the trial set it, had it by default, or could not.
3. **Whoever writes a trial does not see the reference.** They do not open `fixtures/ui/specimen/` and do not run
   `--candidate`. The comparison is run afterwards, by someone else, on pictures drawn by a clean build of the
   committed source into an empty folder.
4. **The first comparison of each trial is recorded, whatever it says.** A later round is allowed only for a
   mistake in the trial's own code, and the record names what changed and why.

## The brief

One JSON file a picture, named for it. Lengths are in dp unless a key says otherwise, and a dp is `density` pixels.

| Key | What it says |
| --- | --- |
| `canvas` | The picture's size: `width` and `height` in pixels, `widthDp` and `heightDp` in dp. The whole page is `paper`. |
| `tokens` | The look's colours as `#AARRGGBB`, the alpha straight and first. |
| `styles` | `font` is one of the two files in the fonts folder. `size` and `lineHeight` are in dp (the app sets them in sp, at a font scale of 1). `letterSpacingThousandthsOfEm` is tracking in thousandths of the size. `lineHeightAlignment` and `lineHeightTrim` are Compose's `LineHeightStyle`: `center` splits the room the line height adds evenly above the face's ascent and below its descent, and `none` trims nothing above the first line or below the last. |
| `lines` | One line of `text` each, never wrapped, left to right from the box's left edge, in the style `style` and the token `colour`. `x` and `y` are the top-left corner of the line's box, and the box is `lineHeight` high. |
| `swatches` | A square `size` on a side with its top-left corner at `x`, `y`, filled with each token of `layers` in turn, the first at the bottom. |
| `drawnWith` | What drew Kotlin's picture: the engine, its surface and its text settings. |
| `fonts` | Each font file's SHA-256. |

`look`, `high`, `density`, `name`, `specimen` and `format` say which picture it is. Nothing else is in the file.

What a render aims at, beside the brief:

- Colours are 8 bits a channel and blend source-over on the encoded values, with no conversion to linear light. The
  tokens step has no room: a swatch one level off is wrong. A line whose colour has an alpha is drawn through it.
- Text is antialiased in grey (no LCD colour) with Skia's Slight hinting, which is FreeType's light mode: outlines
  are fitted to the pixel grid down the page and left alone across it. A line's baseline sits on a whole pixel row:
  Skia rounds it to the nearest when text is hinted, a half going down the page. Across the page each glyph is
  placed at a fraction of a pixel. Read from the reference's own pictures: in all 96 lines the ink of the letters
  that stand on the baseline ends at a row's edge, and the row under it holds a tenth of the ink of the row above
  it or less.
- Kerning and the fonts' standard ligatures apply. There is no fallback face and no synthetic weight: Label and Text
  Medium are the Medium file, Text and Title the Regular file.
- A style's line height is the line box's height, whatever the face's own metrics say.
- A measure is in pixels: `box` is the line's box, `measured.width` from the line's left to its right, and
  `measured.baseline` from the box's top to the baseline, as the toolkit's layout gives it, rounded or not.

## What each has to reach

`--require` is stated here, before the pictures exist, and is not changed after.

| Folder | Toolkit | `--require` | Why that class |
| --- | --- | --- | --- |
| `skia` | skia-safe 0.93.1 (Skia m145, the nearest release to the reference's m144) with SkParagraph on a raster surface | `eighth` | The reference is Skia m144 with SkParagraph on a raster surface: the same engine, one milestone and one fork apart, here with the system's FreeType where the studio has its own. Its text should fall within an eighth of a pixel. |
| `skia` built at the newest skia-safe | the same source at Skia's current milestone | `quarter` | What the rewrite would really ship with. How far 15 milestones move the text is a cost of that route. Run only if the same source builds against it. |
| `slint` | Slint, drawn offscreen through its public API | `quarter` | Another layout engine and another rasteriser. |
| `vello` | vello_cpu with parley | `quarter` | Another layout engine and another rasteriser, in Rust throughout. |

The class is the worst pixel of any line. A render that hints or places glyphs another way moves edge pixels by
most of the range, so `slint` and `vello` are expected to come out `beyond` and to fail what they are asked. That
is a finding, and the constants in `neue-specimen` stay as they are. What ranks the trials, in this order:

1. Presence and tokens: how many pictures have a problem at each.
2. Layout: how many problems, the ink's edges apart from what the toolkit's layout measured.
3. Of the pixels that are ink in either picture, the share that differs by more than 32 levels, then by more than 64.
4. The mean difference over those pixels.
5. The class.

The first of those numbers that differs between two renders decides, and less is nearer: pictures wrong at
presence, then at tokens, then the number of layout problems (how they divide between the pictures and the measures
is shown beside it and ranks nothing), then each share, the mean and the class. `cargo xtask specimen --rank` puts
reports in that order, and the order is `Ranking::order` in `neue-specimen`, written before any trial was compared.

Beside those, for the record and not for the ranking: how each line's ink mass compares (the report's `mass`), the
lines of code the trial took, what it depends on, and how long a picture took to draw on a processor.

## What the trial does not measure

Text and flat colour only. The builder's grid at a full pool, the foil shader and a card's tilt, typing and input
methods, the accessibility tree, Android and the browser are read from each toolkit's source and documents
(`docs/rust/R0.md`), and none of them was run here.

## Running one

```bash
cd rust
cargo xtask specimen --brief /tmp/brief
(cd trials/<folder> && cargo run --release --locked -- --brief /tmp/brief --fonts ../../../app/table/src/commonMain/composeResources/font --out /tmp/<folder>)
cargo xtask specimen --candidate /tmp/<folder> --require <class> --report /tmp/<folder>.json --differences /tmp/<folder>-differences
cargo xtask specimen --rank /tmp/<folder>.json /tmp/<another>.json
```
