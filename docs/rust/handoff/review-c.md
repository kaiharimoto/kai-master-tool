# review/c: reviewer C

Reviews slices as [the brief](../../harness/briefs/review-a.md) says, on `review/c`.

- **R7.3e's later commits** (`rust-work/r62-book` to `b3915b445`, and the test mended in `4e0c5ca4`): read beside Kotlin and
  merged. The ten new pictures laid beside ours say the same words, all of them made up. 34 mistakes planted, five not
  noticed: three have a test now, two change nothing. The record is in [R7](../R7.md).
- **Next**: R7.13 or R7.8a, whichever the lead sends first.
- **How the mistakes were planted fast**: `neue-pages` alone at `opt-level=0` and 256 units
  (`--config profile.dev.package.neue-pages.opt-level=0`), half a minute each where it was two and a half. Run `--lib` too:
  the slice's own unit tests caught two that its test programs did not.
