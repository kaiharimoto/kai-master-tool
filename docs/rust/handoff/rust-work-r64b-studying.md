# R6.7a, the rest of the harness's logic

- **Done.** `rust/crates/neue-core/src/ai/`: `web/`, `usage/`, `vision/`, `video/`, `advisor/`, `latest_writes.rs`, `meta/`
  (what was left), `library/`, `mcp/`, `cli/`, `eval/`, `ai_demo.rs`. Sixteen lanes: `web-guard`, `ai-spend`, `ai-pictures`,
  `ai-video`, `ai-advisor`, `ai-writes`, `field-words`, `ai-library`, `ai-mcp`, `ai-cli`, `ai-eval`, `ai-eval-sets`,
  `ai-trust`, `ai-trials`, `ai-puzzles`, `ai-optimize`.
- **Left out**, for the slices that open sockets, processes and files: `UrlGuard.get` (whoever follows a redirect must ask
  `url_guard::refusal` of every hop), the MCP server's HTTP side, starting the command-line apps. `EvalItem`'s
  serialisation too, which only a Kotlin test uses.
- **Decided.** `McpServerCore` never runs a tool: `begin` answers, or gives the call to run and what waits for it, and
  `answered` goes on. `LatestWrites` is a queue its host drives (`take_next`, `written`). A search's cancel is a closure.
- **Where Rust does not throw as Kotlin does**: a kept field's name with more days than an Int holds, a stream's end whose
  `is_error` or cost is a list or an object, a decklist's row with a count past an Int. Each is passed by; those inputs are
  not in the fixtures.
- **Small mistakes**, 4,237 planted: 3,826 caught, 326 got through, 15 never reached, 70 do not compile. What is left
  is nearly all the same answer another way, a bound held twice, or a table the puzzles' own cards cannot make. A few are
  words no lane shows: a puzzle card's type line, and the titles the optimization's own bounds propose.
- **Next**: R6.7b, once the lead hands it out.
