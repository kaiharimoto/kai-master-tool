# `rust-work/r710a-sync`: slice R7.11 (zen, the foil, screen readers, the last of the builder)

- **Branch.** The brief asks for `rust-work/r711`. This session may push to `rust-work/r710a-sync` alone, so R7.11 is here,
  after R7.10a and R7.7c, both reported and merged by the lead.
- **Done.** The lead's branch at `b54196dc` merged in. Pieces 1 and 2, in one commit since they share every line of the page:
  presses on the deck's row, the pool's head and the side column; *Show cards* and the layers (`panes.rs`); Tab, Enter and
  the focus mark (`shell/focus.rs`); what a carried card says; the panes' widths at another interface size; a phone's dock
  dragged and gliding (`dock.rs`, `motion.rs`), its tabs, its four card sizes, a deck that scrolls. Twenty new pictures by
  Kotlin's studio, `fixtures/ui/ways/`, are matched whole (`ways_shots.rs`), and seven exceptions in other pages' are gone.
- **The studio draws here**: `tools/rewrite/studio-setup.sh`, `ANDROID_HOME=/root/android-sdk`, one shot with the network to
  fetch its packages, then `tools/rust/page_shots.py ways --out <folder>`. New flags: `--scene-foil`, `--phone-cards`.
- **Piece 3, the foil, is in.** `light.rs` (each card's light, the phone's tilt, faces kept while theirs stands still), `foil.rs`
  (Holo, the names stamped in it, the classic band), `showcase.rs` (a card full screen; `showcase::open` is for R7.13's viewer),
  Settings' *Card names* and *Classic*. Fifteen pictures, `fixtures/ui/foil/`, on `tools/rust/foil_scene.py`'s cards. R7.13's
  lean goes in as `Modifier::Layer` round a face and `Lights::leans` for its light, as `showcase.rs` does it.
- **Pieces 4, 5 and 6 are in**, in one commit since they share the page's tree. Zen: `zen.rs`, `zen_shadows.rs`, `shell/resting.rs`,
  eleven pictures (`fixtures/ui/zen/`). Material's motion: `ground.rs` steps the tile on a thread, `look/material/cadence.rs`; Android's
  removed animations keep everything still (`motion::stand_still`). Screen readers: `neue-kit/src/reader.rs` reads the page, `neue-host/
  src/reader.rs` puts it in AccessKit's words, `neue-app` and `neue-android/src/reader.rs` hand it to the system. Read by AT-SPI on
  Linux here; Windows, the Mac and TalkBack are not tried on a machine, and Android's half is type-checked alone (no NDK here).
- **Added**: the deck's name is typed in the bar (`DeckNameField`), which nobody had.
- **R7.2a's leftovers are in**: *Latest set* on the deck's picture (`shot::Sets`), and on Android a picture chosen, pasted and
  shared, words copied, a decklist and a backup handed on (`asks.rs`, `NeueActivity.give`).
- **Android is linted here**: NDK r27d from dl.google.com, `cargo clippy -p neue-android --target aarch64-linux-android`; its Java by
  `javac` against `games-activity` 4.4.0. Nothing was run on a device.
- **Next.** `tools/mistakes/run.py` over the slice's files, `tools/rewrite/ulp.sh`, the report.
- **Checks.** clippy, coverage, stale, the parity lanes and `neue-kit`'s law pass; so do the tests of `neue-pages`, `webs_shots` (Shootout's arithmetic) in a release build alone.
- **Not mine, and nobody's yet**: editing a group on its row (rename, colour, move, delete, *Edit cards*) and the questions
  over the groups, which the page draws and does not answer. Sets of groups, lists, Filters and Advanced are R7.13's.
- **Kotlin's faults met.** On the Builder, Enter and Space never press what Tab reached: the shortcut table takes them for the
  pool and the card (mended here). `/` while the pool is a layer brings nothing out. After `/` once, every return to the
  Builder puts the keys in the search again.
