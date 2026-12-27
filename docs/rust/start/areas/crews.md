# Crews, schedules, Sleep, Heavy Swarm and the phone remote

Paths are under `rust/crates/`. The design: `docs/phases/O.md` (crews), `X.md` (Heavy Swarm), `W.md` (a deck's brain).

**What it does.** A conversation may start agents that work at once, each a task with its own model and tools. A schedule starts a crew at a
time. Sleep tidies what Ai knows of a deck. Heavy Swarm studies one deck for days. A paired phone follows it and answers. The desk alone runs
crews and Heavy Swarm. What an agent changes stands in a review with Keep and Undo; what came from outside waits for the person's own Keep.

## The files that matter

| File | What |
| --- | --- |
| `neue-core/src/ai/crew/crew_engine.rs` | The supervisor, which is code and no model: limits, lanes, stalls, budget |
| `neue-core/src/ai/crew/crew_log.rs`, `crew_fold.rs` | A crew is its log; its state is made by going through it |
| `neue-core/src/ai/crew/agent_role.rs`, `routes.rs`, `run_profile.rs` | Who an agent is, on what model, and what this run may do |
| `neue-core/src/ai/crew/claim_board.rs`, `scope_targets.rs`, `taint.rs` | What a task may write, and whether it read from outside |
| `neue-core/src/ai/swarm/` | Campaigns: what is decided without a model |
| `neue-ai/src/crews/`, `swarm/`, `sleep/`, `remote/` | The same at work |
| `neue-pages/src/ai/crews/`, `crew/`, `swarm/` | What the person sees and presses |
| `neue-runs/src/crews.rs` | The engine joined to the window |

## Add a role

Its row in `agent_role.rs`: its name, instructions, the tools it is offered, its rounds and effort. Look at how the last one is used before
you write: `git grep` its name.

## Let a crew use a new tool

A tool that changes something says what it changes in `scope_targets.rs`, and one that reads from outside is named by `reads_outside` in
`taint.rs`. Without the first a crew is refused it. Without the second what it brings in passes for the person's own.

## Add a limit

In the engine, or in what a task's tool server hands out. **Never in an instruction**: a model may not follow it.

## What breaks when done wrong

- **Something other than the person's press that starts, keeps, undoes or answers.** `neue-ai --test person_law` and
  `neue-pages --test crews_law` name the files that may. A new name there is almost always wrong.
- **What came from outside kept by itself.** A task that read a page, a course or the web waits for the person's Keep in all it writes, and so
  does whoever it hands words to. The conversation that leads a crew the person started is held to the same.
- **Two that write one thing.** A task claims all it will write or nothing (`claim_board.rs`), inside what the person allowed; what it starts shares
  its claim. A deck's cards, undo and the window are never a task's.
- **A run begun on a looser word than the person's.** A profile is never looser than their tiers, and a budget nobody can measure stops the run.
- **A draft of Heavy Swarm's in a store before it is kept**: the table, the search and sync would use it.
- **What chooses work reading the exam**: then the exam measures nothing (`neue-lanes --test insight_law`).
- **A phone's answer that is not signed** over what the phone showed, or not checked again by the desk.
- **The window waiting for an engine.** An engine wishes for what it needs and waits; the window never does.

Its tests: in `neue-ai/tests/` `crews`, `crew_*`, `swarm`, `sleep`, `standing`, `remote`; in `neue-pages/tests/` `ai_crews`, `ai_swarm`,
`crews_law`, `tools_crews`; the lanes that start `crew-`, `swarm-`, `remote-`.
