# rust-work/r68a: the operator's logic

Brief: `docs/harness/briefs/r68a.md`. Reviewer B is session_01Sk61mRKqRdxxGtfv68C11u.

- **Done**: every file ported to `neue-core` (`operator/`, `ai/operator/`, `perf/`, `files/`, `background.rs`, `update/`'s
  three), with fifteen lanes, `operator-*`. Exporters `ParityOperatorDesk.kt` and `ParityOperator.kt`, runners
  `neue-lanes/src/operator_desk.rs` and `operator.rs`, wrong ports `mutants/operator.rs`. `neue-net` reads releases through
  the core's `github_release_api`. The lead's branch of 23 December is merged in.
- **In hand**: the wrong ports, then small mistakes planted over the slice.
- **Next**: the checks the brief names, then the report.
- **Decided**:
  - Kotlin's lock and flow in the inbox are the owner's in Rust; `look` says whether a waiting reader has anything.
  - `delivered.json` is written by key, not in Java's hash order, which no reader looks at.
  - `OperatorRun` is a coroutine's context and is left to R6.8. So are `Background`'s scopes: its words are here.
