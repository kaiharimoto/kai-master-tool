# R6.7b, the command-line apps and the app's own MCP server

On `rust-work/r67b-apps`, from `rust-work/r64b-studying` and the lead's branch. Brief: `docs/harness/briefs/r67b-apps.md`.

- **Done.** Starting a program: `rust/crates/neue-ai/src/programs/` (`find`, `run`, `lines`, `terminal`, `tree`), with
  `neue-net`'s `Stop` able to tell something that is no request (`Stop::tells`).
- **Done.** `CliBackend`: `neue-ai/src/cli_backend.rs`, both apps, held by a stand-in program (`tests/cli_backend.rs`).
- **Done.** The server: `neue-net/src/door.rs` is an HTTP server and nothing more (bounds, who may come in judged by the head
  alone, TLS a seam), and `neue-ai/src/mcp_desk.rs` the app's MCP server on it (`own`, `start`, `McpHandle`). The remote's
  and Claude's at the desk can stand on the same door.
- **State.** All three pieces stand and are reported; critic A reviews. Mend what comes back, on this branch.
- **Decided.**
  - `process-wrap` gives a program a session of its own (Linux, the Mac) or a job (Windows): those calls are unsafe, and this
    workspace's code never is. On Linux and the Mac a small shell beside each program ends its group when the app is gone.
  - A program asked to end has half a second, then is made to. What it leaves running has two seconds after its own end;
    Kotlin waits for ever. What leaves the group on purpose (`setsid`) is out of reach, where Kotlin walks the tree; it no
    longer holds a run's end.
  - The first session had built this piece too (`bb3d015d3`) and gave it over: its files are gone here, its `Stop::also` kept.
  - The queue is looked at only from the app's first line, so nothing is told as delivered that nobody hears (B422, in Kotlin
    too). A picture's name that leads out of Ai's folder is no picture.
  - The login shell has five seconds in all: Kotlin waits for ever for one that never ends.
  - A line longer than 32 MB ends the program. A folder is no program, where Kotlin takes one as a hint.
  - On Windows a sign-in's window is asked of the system, not of `start`.
- **The stand-in** is `neue-ai/stand_in/main.rs`: it does what the file `plan` beside it says. Neither app is ever run.
- **Checks** on the final tree: `neue-ai` and `neue-net` whole, clippy over both, `neue-kit`'s law, `deps`, `stale`, `coverage`,
  `ulp.sh` and parity for `ai-mcp` and `ai-cli`, and 49 of 49 wrong ports of `ai-mcp`. Windows, the Mac and Android are
  type-checked here by a small crate that takes these files with a stand-in for `live`, not by the whole workspace.
- **CI's one run** (51454216421, at `688571725`): Windows ran every test of `neue-ai` clean and failed two of `neue-net`: a
  silent caller was never timed out (a timeout on a copied socket is not heard of there; mended at `03d8110ed`, not run on
  Windows since) and a port's race in `tests/live.rs`, told to its session. macOS on Apple's processor was cancelled,
  and on Intel's had not ended. Linux passed its tests and parity; `anthropic-request`, not this slice's, differs in one random
  input.
- **Small mistakes** over the slice's own files: 378 planted, 208 caught, 111 through, 59 do not compile. The ones that
  changed an answer have a test now; the rest are sizes, times, and ways for a thread that cannot be started.
- **The server's own choices**: `Host` is asked (Kotlin does not), `/mcp` alone is answered (Kotlin's answers whatever begins
  so), 16 MB a body, 30 s to arrive, 64 at once, one request a connection. `authorised` compares in constant time now, so two
  wrong ports of `ai-mcp` moved with its line.
- **For whoever wires it** (R6.7b's conversation): hold the `McpHandle` for as long as the run, and hand `CliBackend` its
  `reaches()`. `ToolRunner`s are made one a call, on the call's own thread.
  **A tool that waits for the person is not told when the run or the server ends**: its runner must hold the run's `Stop`.
- **Known and left**: a program already on this computer can hold all 64 places for 30 s each by saying nothing; Ai's own
  calls are then told 503.
- **Pins**: `neue-ai/tests/kotlin_pins.rs` follows `AiPlatform.jvm.kt`, `CliBackend.kt`, `AiConnections.kt`, `CliQueueTest.kt`
  and `AiEndToEndTest.kt` under `app/neue`.
