# `rust-work/r710a-sync`: slice R7.11 (zen, the foil, screen readers, the last of the builder)

- **Branch.** The brief asks for `rust-work/r711`. This session may push to `rust-work/r710a-sync` alone, so R7.11 is here.
- **Done, all six pieces.** 1 and 2: the builder's last pieces and the phone's (`panes.rs`, `dock.rs`, `shell/focus.rs`). 3: the foil
  (`light.rs`, `foil.rs`, `showcase.rs`). 4: zen (`zen.rs`, `zen_shadows.rs`, `shell/resting.rs`, `fixtures/ui/zen/`). 5: Material's
  motion (`ground.rs`, `look/material/cadence.rs`) and `motion::stand_still`. 6: `neue-kit/src/reader.rs` reads the page,
  `neue-host/src/reader.rs` puts it in AccessKit's words, `neue-app` and `neue-android/src/reader.rs` hand it to the system.
- **Added.** The deck's name typed in the bar, which nobody had; R7.2a's leftovers: *Latest set* on the deck's picture, and on
  Android pictures chosen, pasted and shared, words copied, a decklist and a backup handed on.
- **Not tried on a machine.** Windows', the Mac's and TalkBack's readers; the APK. Linux's was, over AT-SPI.
- **Android is linted here**: NDK r27d from dl.google.com, then `cargo clippy -p neue-android --target aarch64-linux-android`.
- **Checks.** Clippy (Android too), the kit's law, deps, coverage, stale, pins, my lanes and `tools/rewrite/ulp.sh` on them, the tests of
  `neue-kit`, `neue-host` and `neue-pages`; `webs_shots` in a release build, since Shootout's arithmetic is slow in a debug one.
- **Not mine, and nobody's yet**: editing a group on its row (rename, colour, move, delete, *Edit cards*) and the questions over
  the groups. Sets of groups, lists, Filters, Advanced and the deck's lean are R7.13's, whose lean goes in as `Modifier::Layer`
  round a face and `Lights::leans` for its light.
- **Next.** Whatever the reviewer finds.
