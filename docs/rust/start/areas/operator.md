# Claude at your desk: the operator

Paths are under `rust/crates/`. The design: `docs/phases/K.md`, `docs/operator/REDTEAM.md`.

**What it does.** A server in the app, on this computer, for Claude working for kai from outside it: what the app did and why something failed,
its window, its files, and most of what kai can press. It is off until kai turns it on, and everything asked is written down for kai. It is
not Ai, and shares none of Ai's tools.

## The files that matter

| File | What |
| --- | --- |
| `neue-core/src/operator/operator_tools.rs` | Every tool's words, and what a client is told as it connects |
| `neue-core/src/operator/operator_door.rs`, `operator_files.rs`, `operator_reach.rs`, `operator_lock.rs` | Who may come in; what is never opened; what is never done; what waits until Ai's message is read |
| `neue-core/src/operator/unattended.rs` | The scripts that update and restart the app, tested as text |
| `neue-operator/src/server.rs`, `life.rs`, `center.rs` | The server, what keeps it open, what was asked |
| `neue-operator/src/tools/`, `operate/`, `sight.rs` | What reads, what acts, what it sees of the window |
| `neue-pages/src/pages/settings/operator.rs` | Its switches, and the only rows that turn them on |

## Add a tool that reads

1. Its name and its `ToolSpec` in `operator_tools.rs`, beside the others that read, and its name in `served()` in
   `neue-operator/src/tools/mod.rs`.
2. Its answer in `run` in the same file: `paged(…)` cuts a long one into pages. Files go through `Files::resolve`, never by a path of your
   own.
3. `cargo test -p neue-operator`, then `cargo xtask parity --lane operator-tools`.

## Add one that acts

The same with `served()` and the match in `neue-operator/src/operate/mod.rs`. It has a place in `operator_lock.rs` (`reach`), so that it waits
while a message of Ai's is unread; it takes a `request_id`, so that asking twice does it once; and it asks the 30-day law
(`neue-core/src/operator/decision_log.rs`) if it could take back what kai decided. What it does goes through the person's own function, with
all its checks.

## What breaks when done wrong

- **A key in an answer.** Every value the app keeps secret is taken out of every answer. A new place for a secret outside `secrets/` joins
  `operator_files.rs`.
- **The operator turned on, or widened, by anything but kai's own rows.** `neue-operator --test law` reads every source for it.
- **Its words taken for the person's.** What Claude writes into a conversation is marked as Claude's, and proves nothing.
- **A model's words in the head of a message.** Those fields are stamped by code, one line each, or a page Ai read could give Claude orders.

Its tests: `neue-operator/tests/`; the lanes that start `operator-`.
