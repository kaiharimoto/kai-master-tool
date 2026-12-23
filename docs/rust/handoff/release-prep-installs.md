# release-prep/installs

The release's installs, updates, moved data, slower devices and crash reports (`docs/harness/briefs/rel-installs.md`).
Nothing here is released, and no workflow was started.

| Part | Where | State |
| --- | --- | --- |
| The switch (R8) | `docs/rust/R8.md` | Written. Six decisions in it are kai's |
| Moving data | `docs/release/DATA.md`, `STORES.md`, `cargo xtask stores`, `neue-store`'s `adopt` and `files`, `neue-profile`'s `lock` | Done and tested with made-up homes |
| Installers | `docs/release/INSTALLERS.md`, `SIGNING.md`, `rust/packaging/app/`, `.github/workflows/rust-switch-trial.yml` | The Linux trial passed here with the real 1.3.0. Windows, Mac and Android wait for CI |
| Updates | `docs/release/UPDATES.md` | Done and tested, once against GitHub itself |
| Slower devices | `docs/release/SLOW.md`, `rust/budgets.json`, `tools/rewrite/slow.sh` | See the page |
| Crash reports | `docs/release/CRASHES.md`, `neue-host`'s `crash_report` | Done. Where a report goes is kai's to choose |

**To run:** `gh workflow run rust-switch-trial.yml --ref <branch> -f version=1.90.0`.

**CI should also** run `cargo xtask stores --check` when `app/**` changes, watch `OldDataTest.kt` and
`MacScriptsExportTest.kt`, and set `NEUE_NEEDS_JAVA=1` for the Rust tests, so a missing Java fails them.

**Decided.** The switch is proposed as 2.0.0 on both tracks. The week's build is 1.90.n and is never published. A crash's words
never go in a report. A copied crash is the report, where Kotlin copies the whole trace.

**Missing before the switch.** Rust has no reader for the ladder, the puzzles, and the Mapper's boards and suites, so `adopt`
moves them unread (`STORES.md`, "none"). The diagnostics file has no Rust twin.
