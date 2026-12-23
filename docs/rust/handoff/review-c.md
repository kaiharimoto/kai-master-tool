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
- **R7.10b** (`release-prep/installs` to `d8b4be504`): read, not merged, no test run by me. Six findings are with its builder,
  the first two of which can lose work: settings not saved here but agreed, and an edit written over from the shelf. No test
  is deleted there; its base is older than R7.3e.
- **The Android key**: `07a8340e7` on `release-prep/security` agreed to, for `release-yml.patch` and `sign-rotated.sh` alone.
- **R7.6b** (`rust-work/r76b`, up to `be42bf4d`; what follows is R7.6c): read whole, no gate run. Nine findings with its
  builder; the merge waits for four: a script's data has no bound at the door nor in a result read as data, so it can end
  the app by memory; Rename ruins a file that is not text (Kotlin's too); only one copy of an unreadable file is kept.
  About 55 hostile scripts found no other way out. 44 mistakes planted in `neue-script`, 9 not noticed; 38 in the page
  being tried.
- **How the mistakes were planted fast**: `neue-pages` alone at `opt-level=0` and 256 units
  (`--config profile.dev.package.neue-pages.opt-level=0`), half a minute each where it was two and a half. Run `--lib` too:
  the slice's own unit tests caught two that its test programs did not.
