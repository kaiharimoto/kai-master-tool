# rust-work/r68a: the operator's logic

Brief: `docs/harness/briefs/r68a.md`. Reviewer B is session_01Sk61mRKqRdxxGtfv68C11u.

- **Done**: every file ported to `neue-core` (`operator/`, `ai/operator/`, `perf/`, `files/`, `background.rs`, `update/`'s
  three), with fifteen lanes, `operator-*`. Exporters `ParityOperatorDesk.kt` and `ParityOperator.kt`, runners
  `neue-lanes/src/operator_desk.rs` and `operator.rs`, wrong ports `mutants/operator.rs`. `neue-net` reads releases through
  the core's `github_release_api`. The lead's branch of 23 December is merged in.
- **Next**: the reviewer's findings. Nothing else is in hand.
- **Checks run**: fifteen lanes, 7,064 cases, none differing, and none on random inputs 1000 to 1599 and 2000 to 2799.
  All 239 wrong ports are caught. Of 3,874 small mistakes 3,725 are caught, 22 do not compile and 127 get through. Those
  were read one by one: they change nothing, or only the words of an error the lanes hold as "it throws". Format, clippy,
  `coverage`, `stale`, `deps`, the kit's law test and `ulp.sh` pass.
- **Checks not run**: clippy for Android passes on `neue-core`, and could not be run on `neue-net` for want of the NDK. The
  whole `xtask parity` passed on the merged tree (348 lanes, 58,882 cases), but its negative controls were not waited for.
- **Decided**:
  - Kotlin's lock and flow in the inbox are the owner's in Rust; `look` says whether a waiting reader has anything.
  - `delivered.json` is written by key, not in Java's hash order, which no reader looks at.
  - `OperatorRun` is a coroutine's context and is left to R6.8. So are `Background`'s scopes: its words are here.
  - `GitHubReleaseApi`'s Rust half reads an answer; asking the network stays in `neue-net`.
- **Copied from Kotlin as it is, though odd**:
  - `OperatorLock.prefsChange` reads `{"operator":{"on":"false"}}`, in quotes, as turning the server off, and
    `OperatorPatch.refusal` refuses it.
  - `OperatorInbox.post` compares what it is given with what it kept, cut at 600 characters and made one line, so a long
    message, or one whose subject has a line break, is kept again each time it is said.
  - `OperatorFiles.refusal` tells folders apart by their capitals. The host asks it of the real path too, so the wall holds.
