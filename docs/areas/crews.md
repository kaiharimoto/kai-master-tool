# Crews, schedules, Sleep, Heavy Swarm and the phone remote

Paths are under `rust/crates/`. The design: `docs/phases/O.md` (crews), `X.md` (Heavy Swarm), `W.md` (a deck's brain).

**What it does.** A conversation may start agents that work at once, each a task with its own model and tools. A schedule starts a crew at a
time. Sleep tidies what Ai knows of a deck. Heavy Swarm studies one deck for days. A paired phone follows it and answers. The desk alone runs
crews and Heavy Swarm. What an agent changes stands in a review with Keep and Undo. What came from outside waits for the person's own Keep, but for
what the app would have written letter for letter itself; the rest of it is a question in [the tray](nights.md).

## The files that matter

| File | What |
| --- | --- |
| `neue-core/src/ai/crew/crew_engine.rs` | The supervisor, which is code and no model: limits, lanes, stalls, budget |
| `neue-core/src/ai/crew/crew_log.rs`, `crew_fold.rs` | A crew is its log; its state is made by going through it |
| `neue-core/src/ai/crew/agent_role.rs`, `routes.rs`, `run_profile.rs` | Who an agent is, on what model, and what this run may do |
| `neue-core/src/ai/crew/claim_board.rs`, `scope_targets.rs`, `taint.rs` | What a task may write, and whether it read from outside |
| `neue-core/src/ai/swarm/` | Campaigns: what is decided without a model. `rate/` says what a part of the deck is worth and what is proven of it, `brief.rs` what a unit is told, `keep/` what a draft has to pass, `day_stop.rs` the amount a day |
| `neue-ai/src/crews/`, `swarm/`, `sleep/`, `remote/` | The same at work. `swarm/places.rs` shares the desk's places among campaigns by turn, `swarm/chapters.rs` takes a chapter from its unit to the guide |
| `neue-ai/src/counted.rs`, `crews/cut_calls.rs` | A call that a stop or the app's end cut off, counted all the same |
| `neue-ai/src/crews/reviews/under_way.rs` | What stood before a write, on the disk before the tool runs, so that an app ended in between still has its Undo |
| `neue-pages/src/ai/crews/`, `crew/`, `swarm/` | What the person sees and presses |
| `neue-pages/src/ai/apart.rs` | A swarm's orchestrator that goes on while the panel shows another conversation |
| `neue-runs/src/crews.rs` | The engine joined to the window |

## Add a role

Its row in `agent_role.rs`: its name, instructions, the tools it is offered, its rounds and effort. Look at how the last one is used before
you write: `git grep` its name.

## Let a crew use a new tool

A tool that changes something says what it changes in `scope_targets.rs`; that is no choice, `neue-core --test crew` asks it of every one. What else it joins is in
[add a tool](ai.md#add-a-tool), step 2, with the question whether a crew may do it at all while nobody is there. One that reads from outside is named by `reads_outside` in
`taint.rs`: without that, what it brings in passes for the person's own, and no test can know it.

## Add a limit

In the engine, or in what a task's tool server hands out. **Never in an instruction**: a model may not follow it. What a limit counts has to have the
calls that were cut off in it: whoever begins a trace hands its model to `counted` (`neue-ai --test traced_law`).

## What breaks when done wrong

- **Something other than the person's press that starts, keeps, undoes or answers.** `neue-ai --test person_law` and
  `neue-pages --test crews_law` name the files that may. A new name there is almost always wrong.
- **What came from outside kept by itself.** A task that read a page, a course or the web waits for the person's Keep in all it writes, and so
  does whoever it hands words to. The conversation that leads a crew the person started is held to the same.
- **What waits known on one device alone.** A review never leaves its device; the questions do, and `waits_elsewhere.rs` reads from them what waits on another. A new kind of
  place that a crew writes joins `TOOLS` there.
- **Two that write one thing.** A task claims all it will write or nothing (`claim_board.rs`), inside what the person allowed; what it starts shares
  its claim. A deck's cards, undo and the window are never a task's.
- **A run begun on a looser word than the person's.** A profile is never looser than their tiers, and a budget nobody can measure stops the run.
- **A draft of Heavy Swarm's in a store before it is kept**: the table, the search and sync would use it. A chapter is one too: it teaches only
  what is proven, and never takes the place of one the person or another writer made or changed.
- **How many entries there are taken for how much is known.** A part's rating rests on what a run or the person's own word stands behind.
- **A tool of a run beside the panel that asks which conversation is on the screen**: it answers for its own (`apart::within`), and never moves
  the screen.
- **An amount or a budget file that does not read taken for none set.**
- **What chooses work reading the exam**: then the exam measures nothing (`neue-lanes --test insight_law`).
- **A phone's answer that is not signed** over what the phone showed, or not checked again by the desk.
- **The window waiting for an engine.** An engine wishes for what it needs and waits; the window never does.

Its tests: in `neue-ai/tests/` `crews`, `crew_*`, `swarm`, `sleep`, `standing`, `remote`; in `neue-pages/tests/` `ai_crews`, `ai_swarm`,
`crews_law`, `tools_crews`; `cargo test -p neue-runs`; what is this app's alone in `neue-core/tests/` `swarm_studies`, `day_stop`, `crew_nights`,
`crew_undo`; the lanes that start `crew-`, `swarm-`, `remote-`.
