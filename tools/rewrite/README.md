# Tools for the Rust rewrite

For the sessions that port, review and merge ([the fleet](../../docs/harness/FLEET.md)). Run them from a clean commit.

- **`maven.sh`**: Kotlin's packages from Google's mirror of Maven Central, each held to the SHA-256 of Maven Central's own
  file (`maven-files.tsv`) before Gradle sees it. Maven Central limits how much one address may ask, and many sessions share
  one. Half a minute, once a machine. `--off` takes it away. kai allowed this mirror, and no other, on 23 December 2026.
- **`backup.sh`**: a backup made by the Rust app, restored by Kotlin's own `BackupCenter` and held to what went in. No Android SDK.
- **`power-cut.sh <empty folder> [plain | hot | wal | a folder stores.sh --home wrote]`**: every disk a power cut could leave in the move of a person's
  data and the way back, and a disk that fills, each started again. Linux, root, `strace`. Ten seconds; two minutes on Kotlin's folder. Kotlin
  reads the same disks with `NEUE_CUT_KOTLIN=<folder>/first:<folder>/back neue-tests.sh '*PowerCutTest'`.
- **`neue-tests.sh`**: Kotlin's own tests of `:neue` on the desktop, one class or `--all`, with no Android SDK. It refuses where
  one would be picked up: its licence is kai's to accept, so only CI builds and lints for Android.
- **`../rust/page_shots.py <page> --out <folder>`**: a page's reference pictures, drawn by Kotlin's studio with made-up cards,
  no network and no Android SDK.
- **`operator-walk.sh`**: Claude at your desk, walked as a client walks it in both apps as they really run, and their answers side by
  side: every tool, the door through a pretend tunnel, a turn with Ai, a crew and a restart. A minute and a half once both are built. Run it after a change to the operator, to a tool of Ai's or to what a page can press.
  On Windows and the Macs it is `rust-operator-walk.yml`, the Rust app alone, which nothing starts but a dispatch.
- **`operator-night.py`**: twelve hours of Claude at your desk in twelve minutes, the Rust app's clock and waits hurried
  (`walk_clock.c`): crews and a Heavy Swarm campaign on a pretend model, clients that stop answering, a tunnel that ends, a restart
  and an end by force, and what the app held every half hour. Under `xvfb-run`, as `operator-walk.sh` calls the walk.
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
