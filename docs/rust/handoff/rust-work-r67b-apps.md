# R6.7b, the command-line apps and the app's own MCP server

On `rust-work/r67b-apps`, from `rust-work/r64b-studying` and the lead's branch. Brief: `docs/harness/briefs/r67b-apps.md`.

- **Done.** Starting a program: `rust/crates/neue-ai/src/programs/` (`find`, `run`, `lines`, `terminal`, `tree`), with
  `neue-net`'s `Stop` able to tell something that is no request (`Stop::tells`).
- **Done.** `CliBackend`: `neue-ai/src/cli_backend.rs`, both apps, held by a stand-in program (`tests/cli_backend.rs`).
- **Done.** The server: `neue-net/src/door.rs` is an HTTP server and nothing more (bounds, who may come in judged by the head
  alone, TLS a seam), and `neue-ai/src/mcp_desk.rs` the app's MCP server on it (`own`, `start`, `McpHandle`). The remote's
  and Claude's at the desk can stand on the same door.
- **In hand.** Small mistakes planted over the slice's files, and the checks before the review.
- **Decided.**
  - `process-wrap` gives a program a session of its own (Linux, the Mac) or a job (Windows): those calls are unsafe, and this
    workspace's code never is. On Linux and the Mac a small shell beside each program ends its group when the app is gone.
  - A program asked to end has half a second, then is made to. What it leaves running has two seconds after its own end;
    Kotlin waits for ever. What leaves the group on purpose (`setsid`) is out of reach, where Kotlin walks the tree.
  - The login shell has five seconds in all: Kotlin waits for ever for one that never ends.
  - A line longer than 32 MB ends the program. A folder is no program, where Kotlin takes one as a hint.
  - On Windows a sign-in's window is asked of the system, not of `start`.
- **The stand-in** is `neue-ai/stand_in/main.rs`: it does what the file `plan` beside it says. Neither app is ever run.
- **Checks**: `cargo test -p neue-ai`; Windows, the Mac and Android are type-checked here, and only CI runs them.
- **The server's own choices**: `Host` is asked (Kotlin does not), `/mcp` alone is answered (Kotlin's answers whatever begins
  so), 16 MB a body, 30 s to arrive, 64 at once, one request a connection. `authorised` compares in constant time now, so two
  wrong ports of `ai-mcp` moved with its line.
- **For whoever wires it** (R6.7b's conversation): hold the `McpHandle` for as long as the run, and hand `CliBackend` its
  `reaches()`. `ToolRunner`s are made one a call, on the call's own thread.
- **Pins**: `neue-ai/tests/kotlin_pins.rs` follows `AiPlatform.jvm.kt`, `CliBackend.kt`, `AiConnections.kt`, `CliQueueTest.kt`
  and `AiEndToEndTest.kt` under `app/neue`.
