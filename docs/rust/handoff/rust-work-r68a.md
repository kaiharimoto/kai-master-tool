# rust-work/r68a: the operator's logic

Brief: `docs/harness/briefs/r68a.md`. Reviewer B is session_01Sk61mRKqRdxxGtfv68C11u.

- **Done**: every file ported to `neue-core` (`operator/`, `ai/operator/`, `perf/`, `files/`, `background.rs`, `update/`'s
  three). It compiles and clippy is clean. `neue-net` reads releases through the core's `github_release_api`.
- **In hand**: the lanes. Exporters `ParityOperator*.kt`, runners `neue-lanes/src/operator*.rs`, wrong ports
  `mutants/operator*.rs`.
- **Next**: Kotlin writes the answers, then wrong ports, coverage, random inputs, planted mistakes.
- **Checks run**: clippy on `neue-core` and `neue-net`. No lane has run yet.
- **Decided**:
  - Kotlin's lock and flow in the inbox are the owner's in Rust; `look` says whether a waiting reader has anything.
  - `delivered.json` is written by key, not in Java's hash order, which no reader looks at.
  - `McpServerCore.originAllowed` is a private copy in `operator_door.rs` until R6.7a brings its own.
  - `OperatorRun` is a coroutine's context and is left to R6.8.
