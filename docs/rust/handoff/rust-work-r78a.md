# R7.8a: Ai's face, Chessy, and the sounds made in code

Branch `rust-work/r78a`, from `6df27d6`. The brief is `docs/harness/briefs/r78a.md` on the lead's branch.

- **Done:** the port of `ai/avatar`, `ai/chessy` (toys and gifts too) and `audio` into `neue-core`; `cargo xtask traced`, which
  writes `avatar_geometry.rs` and `chessy_ears.rs` from the `traced-art` lane; Kotlin's exporter for the avatar (`ParityFace.kt`).
- **In hand:** the lanes. Every exporter, runner (`neue-lanes/src/face.rs` and beside it), wrong port and coverage entry.
- **Next:** the lanes for Chessy, her room and the sounds; then random inputs, wrong ports, `tools/mistakes`, `ulp.sh`.
- **Decided:** a float is held as Kotlin writes it, since one through `sin` and its kind is a double's answer cut to a float, which
  takes the last place off. A double through them (a turn, a solid's corners, a sample) is held `near`, at R4's ceiling
  (relative 1e-9, absolute 1e-12), set before any lane ran.
- **Checks run:** none on a finished tree yet.
