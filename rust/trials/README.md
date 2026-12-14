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

What a render aims at, beside the brief:

- Colours are 8 bits a channel and blend source-over on the encoded values, with no conversion to linear light. The
  tokens step has no room: a swatch one level off is wrong.
- Text is antialiased in grey (no LCD colour), with Skia's Slight hinting and glyphs placed at fractions of a pixel.
  Kerning and the fonts' standard ligatures apply. There is no fallback face and no synthetic weight: Label and Text
  Medium are the Medium file, Text and Title the Regular file.
- A style's line height is the line box's height. The text is centred in it, and nothing is trimmed above the first
  line or below the last. Letter spacing is in thousandths of an em.
- Places are in dp: a pixel is a dp at density 1 and half a dp at density 2.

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
```
