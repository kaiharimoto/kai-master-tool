# R7.8a: Ai's face, Chessy, and the sounds made in code

Branch `rust-work/r78a`. The brief is `docs/harness/briefs/r78a.md`.

- **Done:** the port of `ai/avatar`, `ai/chessy` (toys and gifts too) and `audio` into `neue-core`; `cargo xtask traced`,
  which writes `avatar_geometry.rs` and `chessy_ears.rs` from the `traced-art` lane; eighteen lanes (`ParityFace.kt`,
  `ParityChessy.kt`, `ParityPetting.kt`, `ParitySounds.kt`), the wrong ports of each, the random groups of five, and the
  takeover's safety tests whole (`neue-core/tests/takeover.rs`).
- **Left out:** everything drawn and everything played. `chessy-room` is the slow lane, forty seconds in a debug build.
- **Decided:** a float is held as Kotlin writes it, since one through `sin` and its kind is a double's answer cut to a float,
  which takes the last place off. A double through them (a turn, a solid's corners, a sample) is held `near`, at R4's ceiling
  (relative 1e-9, absolute 1e-12), set before any lane ran. A long run is held by a digest a step, and whole now and then.
- **Dice** in the exporters are `DuelRandom.forEntry`, since a lane's source may not name Kotlin's own.
- **Untouched by any case, as in Kotlin:** a voice that ends on an "n" and one with no purr; no sound has either.
