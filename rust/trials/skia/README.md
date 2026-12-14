# Trial: skia-safe

skia-safe 0.93.1 (Skia milestone 145, the nearest release to the m144 the app's Compose draws with) with SkParagraph
(`textlayout`), drawing the type specimen from the brief on a CPU raster surface. MIT, as both crates declare.
574 lines of Rust, 63 packages in its lockfile. A clean `cargo build --release --locked` took 18 seconds on a machine
that already held the prebuilt Skia archive; the twelve pictures took 0.22 seconds in all.

## Round 1

Its writer was stopped before it reported, and no audit ran. The source here is the writer's last draft, unchanged;
built clean into an empty folder it draws the twelve pictures and sidecars byte for byte as the writer's own copy did
(`round-1/pictures.sha256`). The transcript shows no read of `fixtures/ui/specimen/`: every one of the reference's
measures it holds first appears in what the trial measured of its own pictures.

Judged once against its committed bar, `eighth` (`round-1/report.json`, `round-1/judge.txt`):

| Step | Result |
| --- | --- |
| Presence | 12 of 12 pictures |
| Tokens | No pixel of any swatch or page wrong |
| Layout | 0 problems: every line's ink, width and baseline where the reference's are. Ink mass 1.00 to 1.01: the right cut |
| Raster | `beyond`: the largest difference is 134 levels. 14,624 of 164,868 pixels of ink differ at all, 4.29 % by more than 32 levels and 0.98 % by more than 64; mean 3.09 levels |

Not within `eighth`. The differences pictures were not opened, and there is no round 2: one would be allowed only for
a mistake in the trial's own code (`../README.md`).
