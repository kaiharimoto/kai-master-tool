# Tools for the Rust rewrite

For the sessions that port, review and merge ([the fleet](../../docs/harness/FLEET.md)). Run them from a clean commit.

- **`maven.sh`**: Kotlin's packages from Google's mirror of Maven Central, each held to the SHA-256 of Maven Central's own
  file (`maven-files.tsv`) before Gradle sees it. Maven Central limits how much one address may ask, and many sessions share
  one. Half a minute, once a machine. `--off` takes it away. kai allowed this mirror, and no other, on 23 December 2026.
- **`studio-setup.sh`**: what Kotlin's studio needs of the Android SDK, each file held to its SHA-256. Once a machine, and only
  where Android's licence is accepted already: it stops where it is not, since that is kai's to do. Then
  `tools/rust/page_shots.py <page> --out <folder>` draws a page's reference pictures, with no network and made-up cards.
- **`gate.sh`**: every check at the commit checked out here, Kotlin's answers included. Forty to sixty minutes.
- **`ulp.sh [lanes]`**: the parity lanes on another system's maths library. A lane that differs holds the last digit of `ln`,
  `exp`, `pow` or their kind, which is each system's own. Five minutes for all, seconds for one.
- **`beside.sh <ref> <kotlin dir> <rust dir> <Name:name>...`**: a Kotlin file and its port, without comments, to read together.
- **`manifest-union.py`**: `fixtures/parity/manifest.json` in conflict during a merge: the lanes of both sides. Then Kotlin
  writes the answers again.

A merge that touches `app/` or `fixtures/parity` ends with Kotlin writing its answers:

```
cd app && NEUE_PARITY_WRITE=1 ./gradlew -Pmastertool.android=false :core:jvmTest --tests '*ParityFixturesTest' --rerun
```

It takes about ten minutes. After it, each new lane's floor in `rust/crates/neue-lanes/src/lib.rs` is set to the number of
cases the manifest gives.
