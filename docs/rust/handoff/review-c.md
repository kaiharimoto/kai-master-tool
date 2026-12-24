# review/c: reviewer C

Reviews slices as [the brief](../../harness/briefs/review-a.md) says, on `review/c`.

- **R7.3e's later commits** (`rust-work/r62-book` to `b3915b445`, and the test mended in `4e0c5ca4`): read beside Kotlin and
  merged. The ten new pictures laid beside ours say the same words, all of them made up. 34 mistakes planted, five not
  noticed: three have a test now, two change nothing. The record is in [R7](../R7.md).
- **`release-prep/installs` to `950e7730f`**, with `5afa0b6e1` picked by itself: merged, and the whole gate passed at
  `d73c6a836`; it holds at `25abfb1d5`. Mended here: an installer's part file opened to append, which Windows does not let be cut; the Android trial,
  which took the real app off any device; nine new names in `stores.txt`. Open with its builder: `adopt.rs` keeps no second
  copy for somebody who went back to the Kotlin app and comes forward again. 37 mistakes planted, 13 not
  noticed. Eight have a test now, the door before the Kotlin app's own folder first of all. The other five are guarded twice,
  fail on the safe side, or change nothing I could find a way to show.
- **R7.10b** (`release-prep/installs` to `8f74f7993`): read, its six findings mended, merged. Mended here: a link in a synced
  folder was told as deleted. The record is in [R7](../R7.md). The Kotlin mends of B643 come with it, `c94041bb` and `d99f557d`
  on top of it: reviewer B read the second, and I passed the first wrongly. CI has still to run `:neue` and compile `Places.java`.
  The lead's base `f0505c472` is merged on `review/c`, the reader joined to sync and the site. Every test and
  the parity set passed there but four laws, which were mended and passed by themselves. No whole gate has passed on R7.10b yet (Maven refused two with 429: fetch with
  `:core:jvmTest` on one worker and pauses first).
- **Whoever joins the Mapper, the effects and the goldfish (R7.5) to sync**: `neue-pages/src/kept_pages.rs` has to tell their
  holders what a sync or a restore brought, as `SyncCenter.kt:321-329` does. Present's page and the ladder the same.
- **No Android SDK here**: its licence waits for kai, so my gates say that Android's clippy did not run.
- **The Android key**: `07a8340e7` on `release-prep/security` agreed to, for `release-yml.patch` and `sign-rotated.sh` alone.
- **R7.6b** (`rust-work/r76b` to `be42bf4d`, and its builder's mends picked out of `869c36c55`, `c50ddbb9a` and `76e206b52`,
  which hold half of R7.6c as well): merged onto `1804a222c`. The record is in [R7](../R7.md). The whole gate passed at
  `97560e2b7`.
- **How the mistakes were planted fast**: `neue-pages` alone at `opt-level=0` and 256 units
  (`--config profile.dev.package.neue-pages.opt-level=0`), half a minute each where it was two and a half. Run `--lib` too:
  the slice's own unit tests caught two that its test programs did not.
- **R7.5** (`rust-work/r62-book`): read at `29f722c6a`, seven findings sent to its builder, whose mends are still to come. 43
  mistakes are ready to plant. An eighth, Kotlin's too: the goldfish's end-board editor stays open across a change of deck, so
  Save puts one deck's board on another.
- **R6.7c** (`rust-work/r67c`): `tools/policy.rs` read at `e761fd917` beside `AiHost.kt` and `ToolTiers.kt`, nothing to send. The
  rest is unread.
- **Next**: R7.5's mends, then R6.7c once critic A's musts are mended. R7.6c is usability/practice's.
