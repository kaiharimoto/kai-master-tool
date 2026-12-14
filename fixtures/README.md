# Fixtures

What the Kotlin app answers, written down so that other code can be held to it.

## `parity/`

Kotlin's answers for the Rust rewrite (`docs/perf/RUST-PLAN.md`, `docs/rust/R0.md`). Each file is a lane: one piece of
Kotlin behaviour, asked a list of questions.

- **Written only by Kotlin.** `ParityFixturesTest` (`app/core/src/jvmTest/.../core/parity/`) computes every answer by
  calling the Kotlin code. Never edit a file here by hand: the manifest holds each file's SHA-256, and the test
  compares the folder byte for byte with what Kotlin answers.
- **Synthetic only.** Every input is a value written in `ParityLanes.kt` or drawn from a seeded generator there. The
  exporter reads no file, no profile and no environment, and a test holds it to that. This repository is public:
  nobody's decks, guides, artwork or keys belong here.
- **Read by Rust.** `rust/crates/neue-lanes` answers every case from the ported code and compares
  (`cargo xtask parity`, from `rust/`).

To write them again after a deliberate change to Kotlin's behaviour:

```bash
cd app && NEUE_PARITY_WRITE=1 ./gradlew -Pmastertool.android=false :core:jvmTest --tests '*ParityFixturesTest' --rerun
```

Then port the change to `rust/` and commit the Kotlin change, the fixtures and the port together.
