# Phase O: the orchestra, Ai as a full harness

**kai's words (2026-11-30):** "the ai should have full control over the app and autonomously do anything (as long as it
isn't destructive) like creating code and adding to the engine. It should also be able to spawn parallel agents and other
agents/or even advisors to help it for any and all tasks that are appropriate … how messaging and agent management should
work in this orchestration feature. Let's have this app be a fully fledged harness, not just a deck builder gimmick." On
self-study: "the user can choose what the ai is allowed and not allowed to do freely."

**Status: design, waiting for kai's go-ahead.** Nothing here is built. Phase O runs beside Phase W (`W.md`, the deck's
workspace): W is *what* Ai learns and keeps, O is *how* many pieces of Ai work at once to do it. An advisor (Claude Fable
5.2, consulted 2026-11-30) proposed an independent design; its agent model, single log and supervisor are taken here, and
the places this design differs are said where they come.

**Why now.** The pieces of a harness are all in the app, each built for one job:
- **The loop**: `AgentLoop`, over three kinds of backend: Anthropic, OpenAI-compatible, and the plans' command-line
  apps.
- **Unattended work**: `studyStep`, a conversation of its own, with `StudyRun` telling `AiHost` whom it answers for, and
  `StudyRetry` waiting out a limit.
- **A tool server per piece of work**: `ownMcp`, which serves only the tools that work holds.
- **Isolation**: Ai vs Ai keeps two sessions apart and refereed.
- **The rest**: `delegate` and the fact-check (look-only helpers), the tiers, the traces, and `Background.scope`.

But there is no way to run several at once on purpose. Today there is:
- one run in the panel at a time;
- a list of background jobs that is only a cancel list;
- no budget but the match's token cap;
- helpers that refuse a plan's command-line app;
- no way to watch or steer the desk's long work from a phone.

Phase O makes one general mechanism of them, and ports what exists onto it.

**What is not changing.**
- What only the person does: their moves at the table, Shootout's answers and marks, the World editor's Run
  (`DeskAction.PERSON_ONLY`), the safeguards (`AiSettings.GUARDS`), and accepting a review.
- Destructive needs the person: never *Allow* in unattended work.
- Outside text is in an envelope.
- Numbers carry their proof, and only the game raises what Ai knows (W §4).
- `:core` is the program, and every run is traced.

---

## 1. What "done" means

| kai's words | Exactly |
|---|---|
| "spawn parallel agents" | Ai starts **tasks**, each its own conversation on its own backend, running at once within limits code enforces: how many at once per connection, how deep, how many in a crew, a hard budget in tokens and dollars. It waits for any or all of them and joins their reports. |
| "other agents" | A task has a **role**: built-in ones (scout, worker, critic, advisor, and the existing study and exam steps) and roles Ai wrote as W's `agent` packages. |
| "or even advisors" | `consult` asks a stronger model for an opinion. It goes through Anthropic's advisor tool where both ends are Anthropic, else as a request of its own on any connection. Advice is an opinion: never a proof, never a write. |
| "how messaging … should work" | One append-only **crew log** per run. Every spawn, brief, progress line, note between agents, question for the person, write, spend and report is an entry. Each agent's inbox, the person's view and the panel are folds over it. Messages reach an agent on every backend, a plan's command-line app included. |
| "agent management" | A **supervisor** (code, not a model) schedules, bounds, cancels, resumes after the app is killed, holds the claims on what each task may write, and keeps the log. The **Crew** panel shows the tree, each task's state and spend, and Stop for one task or for all. |
| "full control … anything (as long as it isn't destructive)" | Every tool the app has, on any page, through a run's **profile**. The profile allows anything below DESTRUCTIVE by default, and the person widens or narrows it per run. That includes creating code and adding to the engine (§9). |
| "self study sessions where the user can choose what the ai is allowed and not allowed to do freely" | A **self-study** is a crew started from a profile the person edits before it begins: decks, tiers, the engine, money, time, Ai vs Ai, and how it may ask. Ai may set one to recur when the person tells it to (§8.4). |
| "subscriptions also work for cli" | Every role runs on a plan's Claude Code or Codex. Each task is its own process with its own tool server (`ownMcp`) serving only what that task holds. |
| "budget is up to the user … a time, or a certain amount of usage … a weekly usage tracker … or if the user uses api … calculate pricing" | A run's budget is the person's: a time, a share of a plan's limit, a dollar amount, or none. A **usage tracker** reads each plan's 5-hour and weekly use, and a **price calculator** reads each API connection's spend. Both are checked periodically and shown, and the supervisor stops a run at the person's line (§7.5). |
| "runs only work on desktop, never mobile … a way to control a session remotely" | Crews, schedules and self-study run on the desk alone. A phone (or a browser) **controls them remotely**: it watches the log, answers questions and confirms, starts a run from a profile, stops one, and reviews (§10.1). |
| "a fully fledged harness" | One mechanism under the panel, studies, exams, the fact-check, `delegate`, Sleep, self-study, Shootout's judging and Ai vs Ai. Each is ported onto it (§12). |

---

## 2. What it stands on, and what is missing

Surveyed 2026-11-30.

| Today | The gap | Built in |
|---|---|---|
| `AgentLoop` runs a round's tool calls one after another. | Reading tools wait for each other. | O.1: READ-tier calls in one round run at once; the others still run in order. |
| One panel run (`AiState.running`); background jobs sit in a cancel list (`backgroundJobs`). | No scheduler, no queue, no join. | O.1: `CrewSupervisor`. |
| `delegate` and the fact-check refuse a plan's command-line app (`AiHelpers.kt:139`, `:49`), because they borrow the panel's backend, whose MCP server serves every tool. | Helpers on subscriptions. | O.1: every task gets `newBackend` + `ownMcp(grant)`, the pattern `studyStep` and Shootout already use. |
| Study steps, exams and Shootout requests keep their turns in memory only. | A killed app loses the conversation; nothing can resume it. | O.2: a task is a stored `AiSession` (`MODE_AGENT`), resumed from its part's start. |
| Studies already need the desk (the browser, the MCP server). | — | kai: runs are the desk's; the phone is a remote (§10.1). |
| Spending is counted (`Course.spent`, `AiState.spent`, `Prices`) but bounds nothing except the match's 500k tokens. | Runaway cost. | O.1: a hard pool per crew, carved for each child. |
| Tiers per person, and a ceiling per connection. | No per-run limits ("this study may write this deck only"). | O.2: `RunProfile`, narrowing only. |
| `ask` / `ask(Question)` suspend the one run and open the panel. | Several agents with questions. | O.2: the Questions tray. |
| One MCP server per app instance with one token; `ownMcp` per piece of work. | — | Kept: per task, its own port and token. |
| Android has no command-line apps and no MCP server (`startMcp` returns null). | — | kai: runs are the desk's alone. A phone keeps its ordinary chat and controls the desk's runs remotely (§10.1). |
| Only Claude Code's `total_cost_usd` is read, and it is a list-price estimate, not the plan's quota. | Nothing knows how much of a plan's week is left. | O.2: the usage tracker (§7.5). |
| The advisor tool is not used. | — | O.3: `consult`'s API wire. |

---

## 3. Rules this phase keeps

1. **Policy is code, never a prompt.**
   - Budgets, depth, how many at once, grants and claims are enforced by `CrewSupervisor` and by what each task's tool
     server physically serves.
   - The orchestrator is a conversation that holds the crew tools. It can ask; the supervisor decides.
   - A law test: every spawn goes through `Grant.narrow`, and no tool widens a grant.
2. **One log, many views.**
   - A crew's state is a fold over its log (`CrewFold`, pure, in core, tested). There is no second store of task
     statuses that could drift from it.
   - Resuming is reading the log again.
3. **A report is not a proof.**
   - An agent's report, a note between agents and an advisor's advice arrive in `Untrusted.wrap`.
   - None of them is a `Proof`, and none raises a W state.
   - Their numbers go through `Evidence.judge` like prose.
4. **Grants only narrow.** A child holds at most its parent's grant, which is at most the run's profile, which is at most
   the person's tiers and the connection's ceiling. A message can never carry a permission.
5. **One writer per thing.** A task writes only what it claimed. Two tasks never write the same deck, playbook, guide,
   world file or brain at once, and the screen is a thing too (§8.5).
6. **Destructive is the person's.** In unattended work, DESTRUCTIVE is *Ask* (it parks the task) or *Off*. It is never
   *Allow*, whatever the profile says.
7. **Every task is traced** (`tracedFor`, mode `agent:<role>`). The log keeps headers and reports; transcripts stay in
   each task's session; traces never hold words.

---

## 4. The agent model

### 4.1 Roles, tasks and crews (`core/ai/crew`)

```
AgentRole(
  name, summary,             // "scout": "reads and reports; writes nothing"
  instructions,              // frozen system words (cached across every task of the role, §7.4)
  tools,                     // an allow-list of tool names, intersected with the grant at spawn
  route,                     // default ModelRoute (§7.3)
  effort, maxSteps, budget,  // defaults a spawn may lower, never raise past the role's
  spawns,                    // which roles it may start (scouts: none)
  result,                    // the Report shape it must end with
)
Task(id, crew, parent, role, brief, grant: Grant, claims: List<Claim>, budget: Budget, route, session, part)
Crew(id, root, profile: RunProfile, budget pool, started, by: person | schedule)
```

- **Built-in roles:**
  - `scout`: look-only;
  - `worker`: writes what it claimed;
  - `critic`: look-only, and judges a draft against its brief;
  - `advisor`: look-only, and answers `consult`;
  - `study-step`, `exam-position`, `fact-check`, `shootout-judge`, `match-seat` and `sleeper`: today's unattended jobs,
    ported (§12).
- **Roles Ai writes** are W's `agent` packages (W §5.6): admitted, with tools pinned. A written role may not name a tool
  outside the agents' allow-list (W §5.6). It may hold `worker` writes only through a profile that allows written roles
  to write.
- **States** are computed from the log, never stored: `QUEUED → RUNNING → (WAITING_PERSON | WAITING_CHILD |
  WAITING_RETRY) → DONE | FAILED | CANCELLED`, and `STOPPED` (the app died mid-part: resumable).

### 4.2 The supervisor

`CrewSupervisor` (`neue/ai/crew`, lazy `h.crew`, on `Background.scope("crew")`) owns:
- the queue;
- a semaphore per connection;
- the budget pools;
- the claims;
- the log writer;
- the watchdog.

It is the one place a task starts. It builds the task's session, its backend (`AiState.newBackend`, never the panel's
cached one), its tool server (`ownMcp(grant.tools)` on a command-line connection), and a `CrewRun` coroutine element.
`CrewRun` makes `AiHost` answer for that task, as `StudyRun` does for a study today: its mode's bars, its claims, no panel
side effects.

### 4.3 The tools

| Tool | What | Tier |
|---|---|---|
| `agent_spawn(role, brief, claims?, budget?, route?)` | Queues a task; returns its id at once. Refused with why (depth, count, budget, grant, claim). | WRITE (CONVERSATION when the role is look-only) |
| `agent_wait(ids, any\|all, seconds?)` | Parks the caller until they end (WAITING_CHILD frees its slot); returns their reports. | CONVERSATION |
| `agent_send(id, text)` | A note to a task's inbox (children, parent, or a sibling the parent named). | CONVERSATION |
| `agent_inbox()` | Reads one's own new entries (§5.3). | CONVERSATION |
| `agent_status(ids?)` | States, one-line progress, spend. | READ |
| `agent_cancel(ids)` | Cancels a task and its children (structured concurrency; a command-line child's process is killed). | CONVERSATION |
| `consult(question, refs?)` | An advisor's opinion (§6). | CONVERSATION, debited |
| `agent_roles()` | The roles one may start, with their tools and costs. | READ |

These are new tools in a new handler group, `AiCrewTools` (one line of `AiHost.handlers`), with rows in `ToolTiers` and
`AiModes` (`MODE_AGENT`) held by the law tests. None is in `AiTools.readOnly`, so no helper can spawn.

### 4.4 Bounds, all in code

| Bound | Default | Who may change it |
|---|---|---|
| Depth | 3: root → agent → helper. Only roles with `spawns` start children. | The profile, up to 4. |
| Tasks in a crew | 24 | The profile. |
| At once, per connection | API 4, a plan's command-line app 1 | The person, per connection (`AiConnection.parallel`, device-only): a plan's limits are unknown and low. |
| Budget | **The person's choice, per profile** (kai): a time, a share of a plan's limit ("stop at 70 % of my week"), a dollar amount on an API connection, any of them together, or none. Debited from each `AgentEvent.Round` and from the usage tracker's readings (§7.5). A child's share is carved from its parent's remainder, so spawning never makes money. A warning line the person may set (none by default) raises one Ask. | The person, in the profile. |
| Wall clock | Part of the budget, the person's | The profile. |
| Steps | The role's `maxSteps` | Lowered by the spawn only. |
| Stalls | No log entry in 10 minutes, or the same tool call with the same input three times running → `FAILED("stalled")` | — |
| Consults | 5 per task | The profile. |

A refusal is a tool result the asking agent reads ("budget: $0.40 left of the crew's $5; this role needs about $0.60"),
never a silent drop.

**Plan subscriptions** are budgeted by the usage tracker's share of the plan's limits (§7.5), with time as the fallback;
`total_cost_usd` is shown only as an estimate. A plan's rate limit puts the whole connection's queue in WAITING_RETRY
(`StudyRetry`), so every task waits together instead of each failing in turn, and a run whose budget is the plan's limit
stops instead of waiting for it to reset.

---

## 5. Messaging: one log, many views

### 5.1 The log

`<data>/ai/crews/<id>/log.jsonl`, append-only, one `CrewEntry` a line:

```
CrewEntry(seq, at, device, from, to, kind, body)
  from/to: a task id, "person", "supervisor", or "all"
  kind: Spawned | Brief | Started | Progress | Note | Ask | Answer | Consult | Advice | Claimed | Released | Conflict
        | Wrote(what, where, undo) | Spent | Report | Ended(state, why) | Profile | Notice
```

- **Transcripts stay in each task's own `AiSession`** (`MODE_AGENT`, `<data>/ai/sessions/`). The log carries only
  headers, notes and reports, so it stays small, and a peer never reads another's transcript.
- **Progress** is one line, at most one entry every 20 s a task.
- **`Wrote`** carries an undo reference into the store that owns the write (`MemoryReview`'s revert, a W changeset op, a
  deck version), so the whole crew is reviewed at the end in one place (§8.6).

### 5.2 Views

`CrewView` folds the log per reader, as `DuelView` does per seat:
- **A task's inbox**: its brief; entries addressed to it; its children's reports and Ends; Notices from the supervisor.
- **The parent**: also its children's Progress and Asks (it may answer an Ask meant for the person only when the
  profile's `asks` is `parent`).
- **The person**: everything except transcripts, which open read-only from a task's row.
- **Sync**: finished crews' logs sync (a union by `seq` and `device`). A running task never moves devices.

### 5.3 Delivery to a running agent, on every backend

An agent cannot be interrupted mid-generation without throwing its work away. So delivery happens at the **next tool
result**:
- Every tool result the supervisor returns to a task carries a short footer when its inbox has new entries:
  `(2 new messages: agent_inbox to read)`.
- This reaches API backends and command-line apps alike: their tool calls come through our MCP server.
- A task that makes no tool calls finishes its turn and reads its inbox at the next.

Supervisor **Notices** (budget at 80 %, a claim granted, cancel in 60 s) on an Anthropic connection are also appended as
a mid-conversation `system` message. That is the operator channel, which keeps the cached prefix and is not mistaken
for a peer's words. Elsewhere they arrive as the same footer.

Notes, reports and advice are always read as `Untrusted.wrap("agent:<id>")` text. **No message kind can change a grant,
a claim or a budget**: only the supervisor's own code can, from a spawn it accepted.

### 5.4 The person in the loop

- **Asking.** `ask_user` from any task appends an `Ask` and parks that task alone (WAITING_PERSON, freeing its slot);
  the others carry on.
  - Asks queue in one **Questions** tray (the panel's head, the Crew panel, the bar's face showing "1 asks you"). Each
    is named by its asker, and they can be answered in any order. A question never pops over the page.
  - The profile's `asks` is one of:
    - `wait`: park until the person answers;
    - `assume`: go on with the agent's stated default, recorded in its report as an assumption;
    - `parent`: the parent may answer.
- **Confirming.** An *Ask me first* tier call parks the task the same way, as a confirm card in the tray. A
  command-line app's tool call simply blocks meanwhile (its timeout is already 30 minutes).
- **Talking to a task.** From its row in the Crew panel the person can write to it (an `Answer` with no `Ask`: "focus
  on the Snake-Eye matchup"), stop it, or open its transcript.

### 5.5 Where it shows

- **The Crew panel**: a tree of tasks with role, state, one progress line, and spend against budget; Stop for each task
  and for the crew; the Questions tray; the crew's writes. It docks beside every page like Ai's panel; on a phone it is the remote's main
  screen (§10.1).
- **The bar's face**: "3 working · 1 asks you".
- **Ai World's taskbar**: running tasks appear as windows of their own.
- Drawn in ink. States are words; there is no colour.

---

## 6. Advisors

One tool, `consult(question, refs)`, and two wires:

| Wire | When | How |
|---|---|---|
| **The API's advisor tool** (`advisor_20260301`, beta `advisor-tool-2026-03-01`) | The task runs on Anthropic and the advisor route is an Anthropic model at least as capable (Sonnet 5.5 → Opus 5.5 or Fable 5.2; Opus 5.5 → Opus 5.5 or Fable 5.2; Fable 5.2 → Fable 5.2 only). | Declared once when the task starts, never changed mid-conversation: changing `tools` breaks replayed thinking on Fable 5.2. The executor calls it mid-generation; it shares the cached prefix, so it is the cheapest wire. **Its advice comes back encrypted** from Opus 5.5 and Fable 5.2: replayable, never readable. So the log records "advice given, n tokens", and nothing may depend on reading it. |
| **The app's consult** | Any other backend (OpenAI-compatible, a plan's command-line app), a cross-vendor advisor, or when the advice must be shown or audited. | A request of its own on the advisor's connection: an `advisor` task with look-only tools and a brief built by code (the question, the refs read whole, the asker's role). It is not given the asker's history. Its words are readable and logged. |

- **Advice is an opinion.**
  - It arrives labelled "an opinion: check with tools before you write it".
  - It is never a `Proof`, and `FactCheck.ground` treats a claim traced only to advice as not looked up.
  - Advisors hold no write tools and no spawn tool.
  - Consults are capped per task and debited from the budget.
- **Default routes** (the person's to change, §7.3): Sonnet 5.5 workers with an Opus 5.5 advisor, and Haiku 5.5 scouts.
  Fable 5.2 is offered as the advisor when the person picks it (it costs twice Opus 5.5).

---

## 7. Backends, routing and cost

### 7.1 One task, one backend

Every task gets `AiState.newBackend(route.connection)`, closed when it ends.

| Backend | Task runs as | Tools reach it by |
|---|---|---|
| Anthropic (Java SDK) | `AgentLoop` in the app | The app's `ToolRunner`, filtered by the grant |
| OpenAI-compatible | `AgentLoop` in the app | The same |
| Claude Code (plan) | One `claude -p` process | `ownMcp(grant.tools)`: its own port and token, serving only the grant. The process launches with `--tools=` (none of its own: no shell, no files), `--strict-mcp-config`, `--allowedTools mcp__neue__…`, its own empty folder under `<data>/ai/crews/<id>/<task>/`. **Its own subagents stay off**, so spawning is always ours and always bounded. |
| Codex (plan) | One `codex exec -s read-only` process | The same. Codex's sandbox can read files on disk, so a role that must not see held-out material (exam, held-out Shootout) refuses Codex, as today. |

**Runs are the desk's** (kai): crews, schedules and self-study start and run only on Windows, macOS and Linux. On a
phone or tablet the panel's ordinary conversation stays as it is (one run, its own tools), and the desk's runs are
controlled remotely (§10.1). Nothing in a crew is lost to Android killing an app, because nothing in a crew runs there.

### 7.2 Parallel tool calls in one round

Today `AgentLoop` runs a round's tool calls one by one. From O.1:
- READ-tier calls in one round run at once (up to 4);
- WRITE and above still run in order, in the order the model asked;
- all results go back in one user turn, as the API expects.

### 7.3 Routes

`AiPrefs.routes` (synced, described in `AiSettings`) maps a role to a connection, model and effort, **every one the
person's choice** (kai: "in case newer models come out"):
- **The model list is read live, never typed into the app.** It comes from Anthropic's Models API (`models.list()`:
  each model's context window, output cap and capabilities), an OpenAI-compatible server's `/models`, or the model names
  a plan's command-line app accepts.
- **A preset names a family and a rank**, not an id ("the newest Opus"). It is resolved against the live list when a
  run starts, so a new model is used the day it appears, and the person can pin an exact one.
- **Prices** come from `Prices`, updated with each release. A model `Prices` does not know yet shows "price unknown"
  until the person enters it, so a budget in dollars is never computed from a guess.

Settings shows the routes as a table, with presets:

| Preset | Root | Workers | Scouts | Advisor |
|---|---|---|---|---|
| Balanced (default) | the panel's connection | the newest Sonnet, medium | the newest Haiku, low | the newest Opus |
| Best | the newest Opus, high | the newest Opus, medium | the newest Sonnet, low | the newest Fable (kai: yes) |
| Plan only | the plan's Claude Code | the same, 1 at once | the same | the same, app's consult |
| Cheapest | the newest Sonnet | the newest Haiku | the newest Haiku | the newest Sonnet |

- An agent may ask for a route in `agent_spawn`, but only one whose tier ceiling is at most its own
  (`ToolTiers.switchRefusal`'s rule): it cannot route itself onto a connection that may do more.
- Mixing is ordinary: a plan's Claude Code as the root, with Haiku 5.5 scouts on an API key.

### 7.4 Cost

- **Caching.** A role's instructions and tool list are frozen and sorted, and the brief goes in the first user message.
  Every task of a role on the same model then shares one cached prefix (`usage.cache_read_input_tokens` is checked in
  the trace).
- **Batches.** Tool-less fan-outs that can wait (W's Sleep answer probes, exam grading, a hundred hand judgements) go
  through Message Batches at half price, as a task whose WAITING_RETRY is the batch. Anthropic only.
- **Task budgets.** On Anthropic models that take it, a task's remainder is passed as the API's advisory `task_budget`,
  so the model paces itself. The supervisor's pool is still the hard limit.
- **Effort per role**, from the route.

### 7.5 The usage tracker and the price calculator

kai: "a weekly usage tracker parser for the claude cli/desktop app (claude plans have a weekly limit … check that
periodically), or if the user uses api … calculate pricing."

**`PlanUsage`** (`core/ai/usage`, pure, tested on captured outputs) reads a plan's use from the best source available,
in this order. Each source is said beside its numbers.

| Source | What it gives | Status (2026-11-30) |
|---|---|---|
| Claude Code's **status-line JSON** | `rate_limits.five_hour.used_percentage`/`resets_at` and `rate_limits.seven_day.*`, for Pro, Max and Ultra, after the first response; a window may be absent. | Documented (`code.claude.com/docs/en/statusline`). Not documented to run under `-p`: the app would launch a status-line command of its own through the process's settings. **To confirm by capture.** |
| Claude Code's **`/usage` report** | `usage_report.rate_limits.limits[]`: kind, percent 0–100, `resets_at`, severity; null when the sign-in lacks the `user:profile` scope. | Documented for the Agent SDK (experimental). **To confirm under `-p`.** |
| Claude Code's **rate-limit event** | status (allowed / warning / rejected), utilisation, `resetsAt`. | Documented in the Agent SDK's types. Not listed for `-p`'s stream. **To confirm by capture.** |
| Codex | its own limits in its JSON events or status | **Not checked yet: a capture first.** |
| **The app's own tally** | Rounds, tokens and `total_cost_usd` per plan per rolling week, from the traces. A refusal for a limit is a hard reading ("at the limit until 14:00"). | Always available: an estimate, said as one. |

- **When it reads.** On opening, before a run starts, every 15 minutes while a run is going, and on the person's
  Refresh. A reading never starts a model turn just to look, except `/usage`, which costs nothing against the limit if
  it is confirmed to.
- **Codex and Claude Code each need a capture before anything is built on them.** O.2 begins with a short spike that
  records real outputs on kai's plans into test captures (no conversation in them), and the reader is written against
  those. A format change in a later CLI version falls back a row, and the change is said, never guessed.

**`ApiSpend`** prices each API connection's use: `Usage` × `Prices` (cache reads and writes apart; batches at half), per
run, per day, per week and per month. A budget in dollars reads it. An organisation's own figures (Anthropic's Usage and
Cost API) need an admin key, and are offered only if the person adds one.

**Where it shows:**
- Settings › Ai › Usage: each connection's week ("Max plan: 41 % of the week, resets Thursday 09:00"; "API: $12.30 this
  week").
- The Crew panel's budget line, and the start dialog ("this run may use up to 20 % of your week").
- `usage_status`, a READ tool, so Ai can plan its work around the line.

---

## 8. Autonomy, permission and safety

### 8.1 The run's profile

```
RunProfile(
  name,
  tiers: { read, write, outward, destructive } → Allow | Ask | Off,   // never above the person's tiers or the ceiling
  scope: decks, webs, worlds, pages,      // what it may touch ("deck:labrynth", "web:regional", "world:*")
  engine: { writeEffects: Off | Ask | Allow, effectsBudget },          // §9: the person's choice in every profile
  code: { admit: Allow | Ask, writtenRolesWrite: Boolean },
  matches: Off | Ask | Allow,             // Ai vs Ai, and series (W §9)
  outwardHosts,                           // when outward is Allow unattended: an allow-list (UrlGuard)
  budget, clock, parallel, depth, consults,
  asks: wait | assume | parent,
  resume: Boolean,                        // go on by itself after the app restarts
)
```

- **Presets**, each a starting point the person edits:
  - *Look only*;
  - *Study this deck*: writes to the deck's guide, playbook, brain and code; outward to YGOPRODeck, Yugipedia and
    YGOrganization; checks on;
  - *Free hand*: kai's "anything not destructive" — every page, write and outward Allow, destructive Ask;
  - *Overnight*: as Free hand, asks `assume`, resume on, destructive Off.
- **No preset decides the engine** (kai: "it's for them to decide"): writing card effects, and its budget, is a line
  every profile shows. It starts at Ask, and the person's last choice is kept.
- **Nothing from outside the app** (IMPROVEMENTS #74, crew 1054d497): a switch in the start dialog, `desk_crew`'s
  `inside_only` and the phone's start (#78: on the prompt and in the id it signs, so an older desk refuses it), off by default, the person's in every preset (`RunProfile.insideOnly`). The root and every agent are
  offered no tool that brings outside words in (`Taint.readsOutside`: the web, rulings sites, the community's lists, a
  course's kept pages and replays), the host refuses a call to one, the outward tier is Off and the provider's own search
  is off — so a crew writing the person's own words writes an inside write, kept by the review. It only narrows: a
  proposal may add it, never take it away. **A profile's outward tier holds the provider's own search too**
  (`RunProfile.serverWeb`): under Off — Look only — no task or root is handed it, where before it went by the person's
  settings alone and tainted every task it was handed to.
- **Who sets it.** A profile is the person's.
  - Ai can *propose* one: `profile_propose` shows it as a card to accept or edit.
  - Ai can never accept or widen one: profiles are `AiSettings.INTERNAL`.
  - The panel's ordinary conversation runs under the person's tiers as today. A crew runs under the profile it was
    started with, kept in its log (`Profile` entry) so it is the same after a restart.

### 8.2 What still gates under "full control"

| What | Why it gates | How |
|---|---|---|
| Destructive (delete a deck, empty an archive, overwrite a file unread) | Rule 6 | Ask (parks the task) or Off; never Allow unattended. |
| The person's own moves (`PERSON_ONLY`) | They are the person's | Untouched. |
| The safeguards (`GUARDS`), tiers, profiles, `trustOwnCode` | Ai may not loosen its own limits | `INTERNAL`; `set_setting` refuses. |
| Money | kai's own | The hard pool, and the Ask at 80 %, but never on Overnight nor in a campaign's unit. |
| Outward, unattended | Prompt injection arrives from the web | The profile's host list; `Untrusted.wrap`; `UrlGuard`. |
| Python on the desk, the command-line apps' own shell | They reach the computer | Python only where `WorldPrefs.python` is on and outward is Allow; the command-line apps never get their own tools. |
| The deck's cards | It is the deck kai takes to the event | `deck_propose` (W's proposals) unless the profile's scope says the deck may change, or the person asked in so many words. A change to a deck is a new deck version, so it can always be undone. |
| The open screen | One screen, one hand on it | The `ui` claim (§8.5). |

### 8.3 Runaway

All in supervisor code (§4.4):
- the pool;
- depth, count, at-once;
- steps;
- the wall clock;
- the stall watchdog;
- the consults cap.

A crew that hits a hard limit ends its tasks at their next tool result with a Notice, lets each write its report in one
more turn, and then stops. Nothing is cut mid-write: writes are whole-file and atomic (`AiFiles`).

### 8.4 Scheduled work

kai: sleep "should be suggested and manually started, or if the user tells the ai to automatically do it it has the
ability to start it on a regular basis". So:
- `schedule_run(kind: sleep | self-study | checks | …, every, profile, budget)` creates a **standing schedule**: a crew
  started on that rhythm with that profile.
- It is a WRITE-tier tool, but its **confirm card always shows**, whatever the write tier: the profile, the budget per
  run and the rhythm. The person's yes is the "user tells the ai".
- Schedules live in `<data>/ai/schedules.json` (synced, so they show on every device). They run on one desk, the one
  they were made on unless the person moves them, so two desks never both run one. A phone never runs them; it can
  start, pause or move one remotely (§10.1).
- Each run is an ordinary crew.
- Settings › Ai › Schedules lists them, with Pause and Delete. Deleting is the person's.
- The app runs a schedule only while it is open. It is not an operating-system job; a missed run happens at the next
  open, once.

### 8.5 Claims: one writer per thing

`Claim(resource, mode: read | write)`, declared at spawn, granted by the supervisor:
- **Resources**: `deck:<id>`, `playbook:<deck>`, `guide:<deck>`, `brain:<deck>`, `web:<id>`, `world:<id>/<path>`,
  `effects:<card>`, `prefs`, `ui`.
- **One write claim a resource.** A second write request gets `Conflict` and queues, or is refused if the spawn said not
  to wait. Read claims never block.
- W's H6 ("one learning job a deck at a time") and today's "a study and an exam never run together" become claims, not
  a second mechanism.
- **`ui` is the screen**: navigating, the builder's open deck, the pool's filters, the duel table. Only the task holding
  `ui` may drive them; by default that is the panel's conversation, the root. Other tasks work on data by id, headless:
  a deck edited by a worker goes through the library and its versions, never `DeckBuilderState`. Without this, three
  agents would fight over the person's screen.
- Parallel workers that would edit one deck write **proposals**; the root applies them in order.

### 8.6 The review

A crew's `Wrote` entries, each with its undo reference, are one review at its end:
- the per-change review W.1 builds (keep or undo each op);
- grouped by task;
- the reports beside them.

Writes stay applied meanwhile, so the work is usable at once. Undo stays possible until the next run of the same kind.
An unattended crew's review waits in the tray until the person comes back.

### 8.7 Injection between agents

- Every Note, Report and piece of Advice is `Untrusted`.
- A task that read outward text is **tainted** (`Report.readOutside`). A tainted task's findings can enter knowledge only
  with a proof: a W check or an app instrument.
- A report cannot carry a grant, a route or a claim.
- An agent's role and instructions are fixed when it is spawned, never edited by a message.
- The trace records which tasks read outside text.

---

## 9. "Creating code and adding to the engine"

kai's ask changes one decision of Phase D, and it is said here so it is not lost: **Ai may now write card effects
without the person's click, when a run's profile allows it** (`engine.writeEffects`).

What does not change:
- **The cost is said before.** A crew that wants N cards' effects asks once with `FxCost`'s estimate, unless the profile
  allows within `effectsBudget`.
- **The effect is data, built by Ai's JavaScript** (`<passcode>.js` → `.json`), compiled and checked by `FxTrust`, as
  today. Nothing Ai writes is Kotlin, or runs inside the engine's loop.
- **Trust is earned.** A script Ai writes is UNTESTED until its tests and the person's play say otherwise (`FxTrust`,
  `played.json`).
  - It plays in searches as written scripts do, and is counted in every coverage line.
  - It **never makes a W check CHECKED by itself**: a line checked through a card whose script Ai wrote unasked shows
    "checked on Ai's script for X", until that script is played by the person or reviewed.
- `FxAsks` keeps every write's origin: `from: profile:<crew>` beside `from: person`.

"Adding to the engine" in kai's sense is therefore four things, all data:
- **card effects**, under the profile;
- **W's code packages** (targets, classifiers, priors, instruments, agents) through admission;
- **search versions** through `value_propose` and the ladder's gate;
- **Mapper training** through its own gate (the desk only).

What Ai never adds is Kotlin, nor anything that loosens a gate.

---

## 10. Persistence, resume, Android, sync

- **Parts.** Every task works in parts, as studies do (`StudyChunks`). A part ends with a durable log entry and its
  session saved.
- **On opening:** a task RUNNING with no End is STOPPED.
  - If the profile's `resume` is on, the task is set back to its part's start and goes on from its stored session.
  - Otherwise it waits for Go on in the Crew panel.
  - A command-line task resumes in a new process, carrying its conversation (`CliCarry`) as studies do.
- **Android** runs no crews (§7.1). A desk that sleeps or closes leaves its tasks STOPPED, resumed by the same rule.
- **Sync.** Finished crews' logs, schedules and roles sync; running tasks and their scratch folders never do.
  - `ai/crews/` is merged as a union of entries.
  - `ai/crews/*/<task>/` scratch is device-only (`InboundPath.aiPrivate` grows it).
- **Backups.** Crews and schedules ride in `ai/`, scratch is left out.
- **Stored data outlives versions.**
  - The log, profiles, schedules and roles are versioned objects, read forgivingly, with `OldDataTest` cases in the
    release that writes each.
  - `MODE_AGENT` sessions open read-only in older builds as unknown modes, which `AiModes` already allows.

### 10.1 Remote control

kai: "runs only work on desktop, never mobile. although we can set up a way to control a session remotely which would
make it easier for the user." The phone (or any browser) is a remote for the desk's runs; it runs nothing itself.

- **What it does.** The remote shows:
  - the Crew panel live (the tree, progress, spend, the usage line);
  - the Questions tray, to answer questions and confirms;
  - a task's transcript, read-only;
  - the review, kept or undone per change.

  It can stop a task or a run, start a run from a saved profile, and pause or move a schedule. It cannot edit
  profiles, tiers or safeguards, which stay Settings on the desk.
- **The protocol is the crew log.**
  - The desk sends the remote the log's entries as they are written, folded by the same `CrewFold`.
  - The remote sends back only `Answer`, `Stop`, `Start(profile id)`, `Review(op, keep|undo)` and `Schedule(…)`
    entries, which the desk's supervisor applies under its own rules.
  - Nothing the remote sends is a permission: a Start runs only a profile the person saved at the desk.
- **The ways to reach the desk:**

  | Way | Where | Reuses |
  |---|---|---|
  | **Paired on the same network** | Home Wi-Fi | The two-player duel's pairing: `PairCode` (address, port, secret) shown as a QR on the desk, and its `Wire`. |
  | **Through kai's door** | Anywhere | The Lounge's server and Cloudflare tunnel (`LoungeServer`, `LoungeGate`'s throttling), under a path of its own with a device key, never the Lounge's guest passcode. |
  | **Through sync** | Anywhere, slowly | Answers and stops written as files to the synced folder and read at the desk's next sync (minutes, not seconds). It needs no open port. |

- **Pairing is per device**, with a key kept in `SecretStore` on both sides, listed and revocable in Settings › Ai ›
  Remote. An unpaired device sees nothing. A key is never in a log, a sync item or a backup.
- **The remote acts as the person.** Its answers count as the person's (`by: person, via: remote`). Because a stolen
  phone is a real risk, a destructive confirm asked through the remote needs the device's own unlock (Android's
  `BiometricPrompt` or device credential) before it is sent.
- **Notifications.** On the paired phone, a question or a finished run is a notification. That is the one thing Android
  holds a service for here, and only while paired and a run is going.

---

### 10.2 The remote's security (O.3e, written before any code; the review of the O.3 plan)

The remote can approve actions that write, reach outside and spend, so the channel is held to more than the duel's.

**What exists, and why it is not enough.** The two-player duel's link (`DuelLink`) is plain TCP, paired by `PairCode`: a LAN
address, a port and a **16-bit** secret. Anyone on the same Wi-Fi reads every message, and 65,536 guesses open it. It is
fine for a duel's moves; it is not for a crew log (deck notes, strategy) or for a yes to a write. The remote reuses the
pairing's *idea* (a code and a QR on the desk), never its channel.

**1. The channel: mutual TLS with pinned certificates** (the review of §10.2: no handshake of our own).
- A hand-built handshake has to get transcript binding, key confirmation, identity hiding, nonce discipline and downgrade
  right by itself, and vectors of our own only prove it agrees with itself. TLS 1.2+ (the JDK; Android's `SSLSocket` at API
  26) with ECDHE and AES-GCM suites gives confidentiality, integrity and replay and reorder protection, audited.
- **The desk** makes a self-signed P-256 certificate once, its key in `SecretStore`. **The phone** makes its own key pair and
  self-signed certificate, the key in the Android Keystore.
- **Pairing**: the desk shows a QR holding its address and port, a **128-bit one-time pairing secret** (one use, ten
  minutes) and the **SHA-256 fingerprint of its certificate**. The phone connects over TLS with a trust manager that accepts
  exactly that certificate and nothing else, presents its client certificate, and inside the channel sends
  HMAC-SHA256(secret, its certificate's fingerprint). The desk accepts an unknown client certificate only inside the pairing
  window and only with that HMAC, then pins it.
- **After pairing** both sides accept only the pinned certificates — mutual TLS and nothing else. Revoking a device removes
  its pin and closes its socket.
- No crypto seam, no record layer and no vectors of our own: the platform's TLS carries the messages.
- **Whoever is first with a code is paired**, so both ends say so in words (after 1.3.7): the desk puts up a note wherever the
  person is, with the name the phone gave and Unpair, and each phone's row says when it was paired; a phone that was reached and
  not let in says that the code may have been used, and to look at that list. **A message sent and not answered is "Not
  known"**, never "the desk did not answer": the desk may have done it.
- **The pairing window is opened only by the person**, from Settings › Ai › Remote, and shows its countdown. The desk
  listens for pairing only while it is open; a failed HMAC or a wrong certificate during it counts, and five failures close
  it.
- **The desk's server binds to the LAN interface**, never `0.0.0.0` on a machine with a public address, and logs each
  connection to `DiagnosticLog` — the device's name, accepted or refused, and why — never a key.

**2. Every yes is signed by a key the phone's unlock guards** (the review of §10.2: a fact, never a claim).
- An `unlockedAt` sent by the phone would be the phone saying "trust me": the desk cannot tell a real unlock from a
  changed app. So the phone holds a second Keystore key, **the approval key**, made with `setUserAuthenticationRequired(true)`
  — per use through `BiometricPrompt`'s `CryptoObject`, or valid at most 60 seconds after the device credential.
- Every yes to a write or an outward call, every destructive confirm, every **Start(profile)** and **Schedule** carries that
  key's signature over (message kind, the task or profile id, a nonce the desk sent for it, the time). The desk verifies it
  with the approval key's public half, pinned at pairing; no signature, another id, a used nonce or a stale time is refused.
  The unlock is then enforced by the phone's secure hardware, not by the app's honesty.
- The desk checks the signed time within ±2 minutes of its own clock, as well as the nonce. A nonce is single-use and
  expires with the window it was issued in.
- A Schedule from the remote writes the desk's local yes (`confirmed.json`) only on such a signed confirmation; the desk logs
  which device gave it (`by: person, via: remote:<device name>`).
- Answers that grant nothing (wait, assume no) and Stop need no signature: Stop only ever ends work.

**3. Devices are listed and revocable.** Settings › Ai › Remote lists each paired device with when it last connected.
Revoking one **closes its live connection at once** and deletes its key; an unknown or revoked key gets nothing — not the
crew list, not the handshake's reply beyond a refusal.

**4. The remote widens nothing.** It sends only `Answer`, `Stop`, `Start(profile id)`, `Review(op, keep|undo)` and
`Schedule(…)`. **Start takes only a profile id saved on the desk**; a profile is never sent from the phone. Tiers, profiles
and safeguards are the desk's Settings alone. The supervisor applies each under its own rules, as if typed at the desk.

**5. The door and sync (later slices).** Through kai's door, the same mutual TLS inside the tunnel under a path of its own,
throttled as the Lounge's (`LoungeGate`); never the Lounge's passcode. Through sync, the same messages as files, each
signed by the device (and every yes by its approval key), applied at the desk's next sync, a nonce kept per device so a file
replayed from an old folder is refused.

**Tests before it ships:** a certificate other than the pinned one refused, both ways; a revoked device refused live; the
pairing secret refused the second time and after its window; a yes with no signature, a signature over another task id, or
a replayed nonce, an expired nonce or a time outside ±2 minutes refused (desk side, in core); five failed pairings closing
the window; a Start naming a profile the desk does not hold refused; and the walk on
loopback on the emulator (pair, see the crew, answer, stop).

**The red team on 680dbe9c** (2026-12, the line, the door and sync together): no bypass of the pins, no replay, no forgery.
Six fixes, each with tests:
1. *What the phone shows is what it signs.* Nothing a print covers is clipped in the feed; the phone recomputes every print
   from what it displays (`RemoteMessages.print`, `Schedules.print` over the whole `RemoteFeed.Sched.schedule`) and shows a
   schedule's whole `Schedules.card`, in the prompt too. `Schedules.print` is SHA-256 (it was FNV-1a 64: about 2^32 to a
   collision), so every earlier yes asks again; `Schedules.read` bounds a rhythm to an hour .. four weeks.
2. *Ai off is the remote off*: `RemoteDesk.apply` refuses (`AI_OFF`), the door will not open and the Settings switch closes it;
   the Remote row stays in Settings to close and unpair. Letters already wait for Ai on (`SyncCenter`).
3. *The door cannot be held shut*: `Slots` per listener (the LAN's five, the door end's four), a whole-handshake deadline
   (`HANDSHAKE_MS`, 10 s, to a pinned certificate), the oldest unproved connection giving way when full, and
   `DoorThrottle.openPerAddress` counting open connections from one address.
4. *The lock screen*: the remote's notifications carry only "Your desk asks" / "A run finished" as their own text.
5. *A Start's deck* is in the form, the prompt and the signed id (`start → profile/minutes/sha(brief)/sha(deck)`); the desk
   refuses when another deck is open (`RemoteMessages.deckRefusal`).
6. *Letters* are checked for size before reading (`RemoteMail.LETTER_BYTES`) and read thirty at a time, those past the last
   applied first (`RemoteMail.toRead`), so made-up high numbers cannot crowd out the phone's next letters.

**Checked again** (the independent re-check of f3caf14a, 3c45f2e0): the card and the print read one field list
(`Schedules.fields`); one reaper for handshake deadlines and at most two unproved connections a LAN address (`Slots.perSource`);
the gate twice the door end's places; a bounded feed whose too-long items carry nothing to sign; sized synced reads; exact
letter names in their own folder; Ai off however it happens; whole-length prints. A handshake in the pairing window stays
unproved until its request is read (then its place is let go before the reply), so a neighbour on the Wi-Fi cannot crowd the
LAN pool while the person has the window open.

## 11. Watching and measuring it

- **The traces** gain a crew id and task id. Each task is a `RunTrace`, so the context panel's costs and the diagnostics
  bundle include crews without words.
- **The Crew panel's summary**: tasks, states, spend by role and route, cache hit rate, consults, and claims waited on.
- **Is it better?**
  - Parallel fan-out is measured on Test scores' sets: the optimization set with a crew against one loop, at the same
    budget, pass@1 and cost.
  - Advisors are measured the same way: Sonnet 5.5 with an Opus 5.5 advisor against Opus 5.5 alone. Built in O.3
    (§14.10): `AdvisorTrial` reads the two arms as pairs, CI runs it on scripted models, and the live run is
    **`NEUE_LIVE_ADVISOR=1`** with an Anthropic key in `ANTHROPIC_API_KEY`.
  - Self-study is measured by W's measures (the exam, checked share, series).
  - A route or preset becomes the default only on those numbers.

---

## 12. Ported onto it

Each existing piece of unattended work becomes a role, so there is one mechanism:

| Today | Becomes | Gains |
|---|---|---|
| `delegate` | spawns one `scout` and waits, on the desk | runs on a plan's command-line app; parallel; on a phone, today's helper |
| The fact-check | a `fact-check` task after an answer, on the desk | the same, and its budget counts; on a phone the panel keeps today's helper, since runs are the desk's |
| `studyStep` (course study, exam) | `study-step` / `exam-position` tasks in a crew per course | stored sessions, resume after a restart, the remote, claims instead of "never together" |
| Shootout's judging (`judgeHand`), priors, ablation | `shootout-judge` tasks | batches for many hands |
| Ai vs Ai seats | `match-seat` tasks under `MatchReferee` | the same isolation; its token cap becomes the crew budget |
| W's Sleep | a `sleeper` crew: code parts in the supervisor, model parts as tasks | parts, resume, review, schedules |
| W's checks | supervisor jobs (code, no model) | queued with the rest, budgeted |

---

## 13. The red team

Folded in above. Kept here so a later change sees why.

| # | Finding | Folded in |
|---|---|---|
| O1 | Policy written in the orchestrator's prompt is a request, not a limit (the advisor's first warning). | Rule 1; law test on `Grant.narrow`; tool servers serve only the grant (§3, §7.1). |
| O2 | A second store of task statuses drifts from the log, and a crew held only in memory dies with the desk. | States are a fold; parts are durable; resume is replay (§4.1, §10). |
| O3 | A command-line app's own shell or subagents would escape every bound. | `--tools=` none, `--strict-mcp-config`, its subagents off, Codex read-only and refused where held-out data exists (§7.1). |
| O4 | Agents fighting over the screen and the builder's open deck. | The `ui` claim; workers edit by id, headless (§8.5). |
| O5 | A message carrying permission ("the person said you may delete"). | No message kind changes a grant; reports `Untrusted` (§5.3, §8.7). |
| O6 | Advice laundered into knowledge as if checked. | Never a proof; `ground` treats it as not looked up; encrypted advice is never relied on (§6). |
| O7 | Spawning as a way to make budget. | Children carved from the parent's remainder (§4.4). |
| O8 | A plan's rate limit making every task fail and retry separately, burning the limit faster. | The connection's whole queue waits together (§4.4). |
| O9 | Interrupting an agent mid-generation to deliver a message wastes its turn and corrupts history (the append-only rule). | Delivery at the next tool result; supervisor notices as mid-conversation system messages on Anthropic (§5.3). |
| O10 | Changing the advisor tool mid-conversation breaks Fable 5.2's replayed thinking (400). | Declared once at the start of a task, never changed (§6). |
| O11 | Ai writing card effects unasked, then checking its own lines against its own scripts. | "Checked on Ai's script for X" until the script is played or reviewed (§9). |
| O12 | Two devices running one schedule. | A schedule runs on one chosen device (§8.4). |
| O13 | Ai routing itself onto a connection with a higher ceiling. | `switchRefusal`'s rule on routes (§7.3). |
| O14 | Parallel reading tools in one round racing on shared state. | Only READ-tier calls run at once (§7.2). |
| O15 | An unattended crew stuck forever on an Ask. | `asks: assume` for Overnight; the tray; the wall clock; the remote's notification (§5.4, §8.3, §10.1). |
| O16 | The remote as a way in: a stolen phone, a replayed message, the door open to the internet. | Per-device keys, revocable; the remote sends only five kinds of entry, never permissions; profiles only from the desk; a destructive confirm needs the phone's own unlock; the door throttled as the Lounge's (§10.1). |
| O17 | A usage reading trusted as exact, or a CLI's format change read as "0 % used". | Every reading names its source; an unreadable one falls back a row and says so; a run budgeted on a plan also stops on the plan's own refusal (§7.5). |
| O18 | A budget in dollars computed from a price the app does not know (a new model). | "Price unknown" until the person enters it (§7.3). |

---

## 14. The releases

O and W interleave: O.1 comes first because W's checks, Sleep and critic run on it.

| Release | Builds | Measured by |
|---|---|---|
| **O.1 Crews** | `core/ai/crew`: `AgentRole`, `Task`, `Crew`, `CrewEntry`, `CrewFold`. `CrewSupervisor` with the queue, at-once limits, depth, count, the hard pool, the watchdog. `agent_spawn`/`wait`/`send`/`inbox`/`status`/`cancel`/`roles` for **look-only scouts** on every backend (`ownMcp` per task on a plan). READ calls in parallel in one round. The Crew panel. `delegate` and the fact-check ported (now on plans too). | The optimization set: a crew against one loop, at the same budget. |
| **O.2 Profiles, budgets and the person** | A capture spike of Claude Code's and Codex's usage outputs, then `PlanUsage` and `ApiSpend` with Settings › Usage and `usage_status`. `RunProfile` and its start dialog with presets and the person's budget, the Questions tray, `asks`, resume after a desk restart, `studyStep` and exams ported, `schedule_run`. Self-study as a crew. | A study stopped mid-part resumes and ends the same as one not stopped (a test on a scripted model); readings against captures. |
| **O.3 Advisors, routes and the remote** | `consult` on both wires; `AiPrefs.routes` from the live model list; per-connection concurrency and retry; batches and task budgets. The remote control: paired on the network first, then the door and sync. | Sonnet + Opus advisor against Opus alone on Test scores; cost per completed task; the remote's walk on the emulator. |
| **O.4 Workers** | Write grants and claims (`ui` among them), the crew-wide review, W's `agent` packages as roles, the engine's effects under the profile (§9). | Conflicts and stalls in traces; review keep-rate. |
| **O.5 Everything on it** | Shootout's judging, Ai vs Ai seats and W's Sleep as roles; finished crews synced. | Each port keeps its existing tests green. |

How they interleave with W:

| Order | Release | Why here |
|---|---|---|
| 1 | O.1 | Crews, look-only: the mechanism W's later releases run on. |
| 2 | W.1 | The spine. |
| 3 | O.2 | Profiles and self-study. |
| 4 | W.2 | The checks, queued on the supervisor. |
| 5 | O.3 | Advisors and routes. |
| 6 | W.3 | Sleep, as a crew. |
| 7 | O.4 | Workers and claims. |
| 8 | W.4 | Ai's code, whose critic is a role. |
| 9 | O.5 | Everything ported. |
| 10 | W.5 | Insights and the search ordering. |
| 11 | W.6 | The brain measured. |

---

### 14.1 O.1 as built (2026-11-30)

- **Core** (`core/ai/crew`):
  - `AgentRole` and `Roles` (the scout);
  - `CrewEntry` and `CrewLog` (one JSON line an entry; kinds are words, so a newer build's are passed over);
  - `CrewFold` and `CrewView`, with `TaskState` including STOPPED for a log read back;
  - `CrewBounds` and `CrewRules`;
  - `CrewEngine`: lanes as semaphores, the watchdog, circling, cancel down the tree, `wait` on the log's flow.
  - `CrewTools` (seven tools, all READ tier, none in `readOnly`) and `AiSession.MODE_AGENT` with its `AiModes` row.
- **`AgentLoop`**: `together` (O.1's parallel reading).
- **App** (`neue/ai/crew`):
  - `Crews` (one engine a conversation, the log written on one IO thread, a task's backend and tool server);
  - `CrewRun`, and `AiHost`'s path for it;
  - `AiCrewTools`;
  - `delegate` ported;
  - `CrewBlock` in the chat.
- **Tests**: `CrewTest` (15: at once, lanes, any/all, limits, depth, cancel down the tree, failure, the stall, inbox and
  footer, circling, the log read back as the same crew, a task with no end read as stopped, scouts only look, together
  against alone). `AiModesTest` gains the agent's row.
- **Differences from §14's plan, said here:**
  - There is no hard budget pool yet: kai decided budgets are the person's, set in O.2's profiles.
  - O.1's limits are counts, rounds, at once and the stall watch.
  - Task transcripts are not stored yet (O.2, with resume).

### 14.2 O.2a as built (2026-12-01)

O.2 is two releases, on the review of its plan: **O.2a**, the person's budget read and held; **O.2b**, resume, the
Questions tray, self-study as a crew and schedules.

- **Core**:
  - `RunProfile` and `RunBudget` (`core/ai/crew`): the four presets, sanitised from anything (unknown words read as Off,
    destructive never above Ask, numbers within `CrewBounds`). `policy` is the strictest of the profile, the person's
    tiers and the connection's ceiling, and `narrows` is the only change a proposal may make. No preset decides card
    effects: it carries the person's last choice.
  - `CrewBudget` measures a clock, dollars or a plan's share from the log, and fails closed: an unpriced call under a
    dollar budget, or a plan budget with no reading, is spent.
  - `CrewEngine` holds it:
    - it reads the budget after every model call, before every tool and every 15 s;
    - at four fifths it asks once, and the crew is parked between calls (never inside one); Overnight and a campaign's
      unit are never asked, and stop at the budget itself (kai, 2026-12);
    - the orchestrator of such a run is held by nobody's absence either (kai, 28 December 2026): what it asks stands ten
      minutes (`Assumptions.STANDS_MS`), and its provider's bad hour is waited out, twenty minutes at a time
      (`CrewCarryOn.WAIT_MS`), by a cue that is none of the three nor of the forty. Only a call of its own is gone on
      without (`RootCall`): another swarm's budget or a course's study stands. The wait outlasts another conversation in the
      panel, and a day of waits with no answer between them ends the run, which says so;
    - the orchestrator's own word that all is done is not enough (B1399): with no list, or with its list ticked and nothing
      written, `CrewCarryOn` cues it on, within the three cues that change nothing and the forty of a run. A crew that may
      not write is done with what it ticks. Over with its answer: a lesson's own crew, which has no budget, and one that may
      not write, unless it is a night's;
    - at the end it refuses new spawns, cancels tasks still waiting their turn, refuses tools, and cuts a task off after
      one more call or three minutes, with its last words as its report.
  - The root's calls count too (`rootSpent`, `beforeRootTool`).
  - The profile is the log's first entry. The question, the go-on and the stop are `budget` entries.
  - `CrewSnapshot` folds `profile`, `limit`, `asking`, `overrun` (what the reports took after the stop, said beside
    it), `begunAt` and `unpriced`.
- **Usage** (`core/ai/usage`): `Spend` reads the traces into an API's dollars by day and week at dated list prices (a
  model with no price in tokens only) and a plan's own tally by five hours and week, said as an estimate.
  `PlanUsage` is the seam for a plan's own reading, with **no reader yet**: one lands with a real capture from kai's
  plan as its test resource, ids scrubbed, never from documentation or another sign-in. `usage_status` is a READ tool.
- **App**:
  - `Crews.begin` starts an engine under a profile. A task's tools are filtered by it, its calls priced (`priced`), its
    words kept (`draft`), and it is told the stop at its next tool.
  - `AiHost.dispatch` clamps every call by the conversation's profile.
  - `CrewStartDialog` (the panel's head, **Crew**, desk only) has the brief, the preset, minutes or dollars (a plan's
    share is shown and refused until a reader exists), the effects line, and "never refunded: Undo takes back writes".
  - `profile_propose` fills the dialog in; only the person's Start begins it.
  - `CrewBlock` shows the profile, the budget's share, the question, the stop and the overrun.
- **The review's fixes** (before the release):
  - The dialog only renders core's `CrewForm`. It refuses a plan's share, blanks and zeros, dollars the app cannot price,
    and dollars on a plan (whose figure is API-priced, not the plan's bill).
  - The dialog offers only what the engine keeps. Overnight is offered since kai's word of 2026-12-01 (§14.23), card effects are said to be never a crew's,
    and Study's scope is enforced: every changing tool declares what it touches (`ScopeTargets`, a deck, a web or an
    area such as user, settings, prep or world), the memory tool resolved as it writes, and a tool with no declaration is
    outside every scope but "*" (`everyChangingToolDeclaresWhatItTouches`). Depth and agents at once come from the profile on both lanes.
  - The grace counts from the stop and cuts only past two calls, so the report written after a clock stop is kept.
  - A crew run ends when the root has answered and no agent works (`rootDone`, a `budget` entry `over`). Its clock stops
    and the conversation goes on. `close()` stops a replaced crew's clock.
  - What the person wrote while the root did its last part is still the run's to answer (B1302). After the run's end its
    conversation keeps the profile's tighter limits and its Keep; only the counting ends, and the run says that it ended.
  - Every confirm card waits its turn (`AiState.ask` queues).
  - The clock does not count the time the person is asked, and the stall watch does not either.
  - The root's spend is counted before its next tool.
- **Tests**:
  - `CrewBudgetTest` (18): each stop on a scripted task; the question parks tools; a stubborn task cut off with its
    words; queued tasks cancelled; no preset wider than the person; a profile from anywhere safe; the report after a clock
    stop mid-call; a crew done early asks and stops nothing; a closed crew's clock; the clock waiting on the person; the
    form; the scope.
  - `SpendTest`; `OldDataTest.aCrewLogWithAProfileFromO2StillReads`; `CrewsTest`'s crew stopped at $3 through the real
    host, two cards answered in turn, and the usage lines.

### 14.3 O.2b, under way (2026-12-01)

The review cut O.2 again: **O.2b** is resume, parts and their proof, the Questions tray and the old-data cases; **O.2c**
is self-study as a crew and schedules (after Dec 7).

- **The clock counts working time** (`CrewClock`, folded from the log, never a counter): the root's turns
  (`root-busy`/`root-idle`) and the tasks' spans, less the time parked on the budget's question and waiting in the tray.
  An open span read back ends at the log's last sign of life (any entry but the marks made on reopening; `alive` once a
  minute while a budgeted crew works), so a night with the app closed is never counted.
- **Resume** (`CrewEngine(history = …)`, `resume`): opened again, the latest log is read back. What was working is
  marked stopped and what waited its turn is cancelled; the budget's question, stop and end hold.
  - A stopped task is taken up again under its own id, on the connection it began on (its `lane`; gone, it stays
    stopped and says why), with the person's tiers as they are now.
  - Its transcript (`crews/<conversation>/<task>/session.json`, device-only, capped at 2 MB, past which it is no longer
    resumable) is taken up as it stood. A call cut off mid-way is answered "interrupted … check before repeating it",
    never run again.
  - Work may declare parts (`Work.part`), and a resume starts again at the last part begun (`Work.lastPart`).
  - **Write-ahead**: a turn that asks for calls is written (whole: a file beside it, then an atomic move) before they
    run. A round's results land as one turn, so a round cut off has no answer for any of its calls, and every one, a
    read among them, is answered "interrupted" on purpose: never guessed done.
  - A transcript missing or torn is never a restart from the brief: the resume is refused and the task marked
    unresumable.
  - **One crew, one log**: a crew writes only the file it was opened with, and `Crews.of` continues the latest (by the
    time in its name) unless its run is over. Every task's spawn is in the file its later entries are. An earlier file
    (an older build began one a run of the app) is an earlier crew, read as its own.
  - On reopening, what the app left open is closed where it was last alive: a task (stopped), the root's turn
    (`root-idle`, "The app closed here."), and the budget's question (`closed`, asked again if it still stands).
  - The root waiting on its agents (`root-waiting`/`root-woke` around `agent_wait`) is not working time: the clock
    follows its agents, whose own waits on the person do not count.
- **The proof** (`CrewResumeTest.aStoppedStudyEndsAsAWholeOne`): a three-part study killed at every boundary and in
  the middle of every part, then resumed, ends with every file and its report equal to an unstopped run's.
- **The Questions tray** (`Crews.tray`, rows in the crew's block): an agent's call that needs the person's yes follows
  its crew's `asks`.
  - `wait` parks it in the tray (its own rows, never the panel's one card; the wait is in the log as `waiting` /
    `answered`, and is not working time).
  - `assume` leaves the call undone and tells the agent to assume no.
  - `parent` sends the question to the agent that started it, and leaves the call undone: an agent's yes never grants.
  - A crew without a profile assumes no, as O.1's agents did.
- **The notes of a deck in a web** have their own target (`ScopeTargets.notes`): Study on such a deck writes them,
  never the web's entries.

### 14.4 O.2c, schedules (2026-12-01)

- **`Schedule`/`Schedules`** (core): a crew on a rhythm ("daily", "weekly", "every N hours"; at least an hour), under a
  profile read through `CrewForm` (minutes only), stamped with the desk that confirmed it. `ai/schedules.json`: a bare
  array, synced and merged schedule by schedule (`SyncMerges.schedules`), so no desk's schedule is lost to another's
  write.
- **`schedule_run`** (WRITE tier, desk only, never an agent's): its whole card shows every time, whatever the tiers
  (the dispatcher's shorter card is skipped for it). The card states what, how often, on which computer, the profile,
  the budget per run, and that a run the app closed under waits for Go on.
- **`CrewSchedules`**: the desk's id in `ai/run/desk-id` (never synced), a clock once a minute while the app is open with
  Ai on.
  - It runs only what is due on this desk; one made on another desk, or arriving by sync, never runs here.
  - A run missed while the app was closed happens once.
  - Each run is a new conversation (`sched-<id>-<time>`) with a crew under the profile, clamped at each call by the
    person's settings then. Its agent's report is kept in that conversation.
  - A run is skipped, with a line in the diagnostics log, while the schedule's last crew still works.
- **A yes is kept on the desk that gave it** (the review of 933f74b3): the desk's stamp is a field of a synced file, no
  proof. On the person's yes, `ai/run/confirmed.json` (never synced; a bare object, id to fingerprint) keeps a fingerprint
  of what was confirmed: brief, profile, rhythm, desk (`Schedules.print`), never its pause or last run. A schedule runs
  only while what it is now is what this desk said yes to. Changed elsewhere, it waits, listed "changed on another
  device: confirm again to run it", with Confirm showing its whole card again.
- Settings › Ai › Schedules lists them (made on another computer said so), with Pause and Delete.
- **Before the "Study a course" switch goes on** (after Dec 7, in its own commit): the entry point gets its own scope,
  `deck:X` + `course:<id>` for that one course, never every course — ScopeTargets then gives the course tools a per-course
  target (today they are the COURSE area, which the Study preset's `deck:X` + `notes:web:W` refuses); the "stopped equals
  whole" proof re-run on a principles script and a matchup script; `MODE_PRINCIPLES` and `againstId` runs ported in
  their own commit.
- **D, self-study as a crew** (its entry point after Dec 7): a study running as a crew's task is clamped by the crew's
  profile, its own rule no exemption (the panel's course study, outside any crew, keeps its rule). The study's browser
  is a claim (`Claims`), one task driving it at a time and a second waiting its turn, released as each task ends.
- Tests: `SchedulesTest`; `SyncMergesTest.schedulesMergeByIdAndNoneIsLost`; `OldDataTest.aScheduleFileFromO2cStillReads`;
  `CrewsTest`'s card shown with writing allowed (No stores nothing) and the clock running this desk's schedule alone, a
  new conversation each run.

### 14.5 O.3a, consult (2026-12-01)

- **`consult(question, refs)`**, the app's wire (§6). An `advisor` (`Roles.ADVISOR`): look-only (`AiTools.readOnly`), no
  write, no `consult`, `delegate` or crew tool, starting no one, not among `Roles.ALL` — only `consult` starts one.
- **Its brief is code's** (`ConsultBrief`): the question, the refs read whole by the tools that read them (`brain_read` for
  `p:`/`g:` of the open deck, `card_info` for a card), each in `Untrusted.wrap`, and who asks. Never the conversation. A
  replay is never a ref: `replay_library` reads it and keeps a held-out one back (`ReplayExam.heldFor`).
- **On the desk** an advisor task of the conversation's crew (`Crews.consult`): in its lane, on its clock, its spend the
  budget's; each asking task has `RunProfile.consults` (default 3, at most 10; never written at its default, so a
  schedule's print is unchanged). **Elsewhere** a request in this loop on an API connection, three a run.
- **Its answer is an opinion**: labelled `ConsultBrief.OPINION`, the words in the envelope. `Evidence.judge` never reads a
  number from it (`Evidence.CONSULT`); the fact-check's look-ups (`FactCheck.LOOK`, `DUEL_LOOK`) never include it.
- **Barred where another model's word must not enter** (`AiModes.takesAdvice`): from first principles
  (`FIRST_PRINCIPLES_BARRED`), the duel table and an Ai vs Ai seat; the exam's own lists (`ExamBrief.toolsFor`) never hold it.
- **Its tier is `delegate`'s** (CONVERSATION), held by `ConsultTest`.
- Only the root asks today: a scout holds no `consult`, and no role's `spawns` names the advisor (workers, O.4, may).

### 14.6 O.3c, routes (2026-12-01)

- **`AiPrefs.routes`** (`RoutePrefs`, `Routes`): a preset — **Same as the panel (the default)**, Balanced, Best, Cheapest —
  or the person's own routes by role (scout, advisor). Synced, described in `AiSettings`, and a safeguard
  (`AiSettings.GUARDS`): the person's alone, since it chooses what agents spend. An older document reads as the default.
- **A family is resolved when a run starts**, against the connection's live list (`listModelsOf`: the provider's own list;
  for Claude Code its names for the newest of each; Codex none), read once a run of the app (`Crews.liveModels`). The
  newest is the highest version in the id, an undated one above a dated one of the same version (`Routes.newest`). A
  family the list does not hold, a list that cannot be read or a connection gone is refused with why — never a guess.
- **Each task's SPAWNED entry records the model it resolved to** (`CrewEntry.model`, `TaskView.model`), and a stopped task
  resumes on that model, never a newer one its route resolves to later.
- **The start dialog** says the preset ("Same as the panel" by default), each role's model and its price or "price
  unknown", refuses Start when a route cannot resolve, and says when a role's model changed since the person last started
  that profile (`Routes.changed`, the last resolutions in `<data>/ai/run/routes-seen.json`, a bare object, never synced).
  A budget in dollars needs every model priced.
- **Settings › Ai › Agents' models** chooses the preset. Your own routes are read when present; their editor is a later slice.
- No agent chooses a route: `agent_spawn` has no route argument, so `switchRefusal`'s rule has nothing to hold yet.

### 14.7 O.3b, the API's advisor tool: read, and waiting (2026-12-01)

- **What was read**: the `claude-api` skill bundled with Claude Code 2.1.333 (model table cached 2026-11-03),
  `shared/tool-use-concepts.md` § Server-Side Tools: Advisor, and `java/claude-api/tool-use.md`; and the jar of the Java SDK
  the app pins, `com.anthropic:anthropic-java` **2.66.0**.
- **What it says**: `{"type": "advisor_20260301", "name": "advisor", "model": …}` with optional `max_uses`, `max_tokens` and
  `caching`, on the beta messages endpoint with `advisor-tool-2026-03-01`; first-party API only (not Bedrock, Vertex or
  Foundry). The advisor must be at least as capable as the executor (`claude-sonnet-5-5` → Opus 5.5, Opus 5, Fable or
  Sonnet 5.5; `claude-opus-5-5` → Opus 5.5, Opus 5 or Fable; a `claude-fable-5-2` executor only Fable 5.2 or Mythos 5.2); an
  invalid pair is a 400. Advice from Opus 5.5, Opus 5, Fable, Mythos, Sonnet 5.5 and Haiku 5.5 comes back encrypted
  (`advisor_redacted_result`): replayable, never readable. The tool must stay as it was for the whole conversation — removing
  it or changing its model or caching invalidates the replayed thinking (a 400 on Fable 5.2 everywhere).
- **The SDK has it**: 2.66.0 holds `BetaAdvisorTool20260301`, `BetaAdvisorToolResultBlock` and the result and redacted-result
  blocks, all in the beta messages namespace.
- **Why it waits**: `AnthropicBackend` speaks the non-beta namespace, and it is the one backend the duel's Ai seats, the
  Lounge and every panel conversation run on. Using the tool means a beta-namespace path in it and an opaque part in
  `ChatTurn` for the encrypted advice that sessions keep and older builds still read — a change to table play's backend,
  which waits for after kai's regional (Dec 7). Until then `consult`'s own wire (O.3a) serves every case, readable and
  logged.
- **Prices** now carry Fable 5.2, Mythos 5.2 and Haiku 5.5, and Sonnet 5.5's cache reads at $0.10 (`Prices.AS_OF` Nov 2026),
  so Balanced's Haiku scouts are priced.

### 14.8 An out-of-memory on the emulator, read as a one-off (2026-12-01)

- 867afa5c's walk (android-smoke run 46591192952) died of an OutOfMemoryError in `neueOpensOntoTheTabletsDeck` on both
  devices: about 120 MB of large objects on the image loader's threads (YGOPRODeck art), within the same minute.
- The control on main f9e6d604 (run 46593622420) passed in the same hour; 481011e1, which carries everything 867afa5c did
  and more, passed twice on both devices (runs 46596108080 and 46598166282), with its Build green on every job (46596108113).
- Nothing W.2a or O.3 added runs on Android at start (the one start-path change, the re-check after a sync, returns at once
  without a playbook). Read as a one-off; a second one on the same test is traced, not rerun.

### 14.9 O.3e, the remote (2026-12-01)

- **The desk** opens the door from Settings › Ai › Remote (`RemoteDoor`, `RemoteServer`), as §10.2 says: mutual TLS
  pinned both ways, the LAN alone, a pairing window, every grant signed over the desk's nonce.
- **What is signed is what the prompt showed** (the review of 4759b373): a Start signs its profile, minutes and the
  brief's SHA-256; a schedule from the phone signs `<id>/<op>/<print>`, and the desk refuses a confirm whose schedule has
  changed since; a tray row, once shown, never changes, so an answer signs its id.
- **The phone** (`PhoneRemote` over the `RemoteKeys` seam; Android's Keystore keys with `ApprovalPrompt`) keeps the desk's
  address, port and fingerprint — never the pairing secret — and asks the system's prompt, with the message's own words,
  before every signature. Settings › Ai › Remote scans the code; Your desk shows the crews (Stop), the questions
  (Yes / No / Assume), Start under a desk profile with minutes, and the schedules.
- **The walk** (`NeueSmokeTest.theRemoteSignsOnlyAfterItsOwnerSaysYes`): a PIN set and cleared inside the test, a door from
  the app's own code on loopback (`RemoteServer` is shared code for this; only the desk's `RemoteDoor` opens one), a Stop
  done unsigned, a Start with no approval refused by the desk, a Start dismissed at the prompt sending nothing, and the PIN
  typed into the prompt signing one the desk applies. `PhoneRemoteTest` runs the same side against the door on the desk.
- **A new Android permission, `USE_BIOMETRIC`** (a4b6f6fe; a normal permission, granted at install — say so in the release
  notes): the phone's prompt before it signs, and reading whether a fingerprint is enrolled. Without it the read threw and
  closed the app as Settings composed (the emulator caught it on 914b9d92). The lock is now read only when the Remote row
  is shown or a pairing begins, through core's `ApprovalKeyPlan.read`, where a platform that throws is a refusal in words
  (the lock) or none (biometrics, leaving the credential's own screen), never a throw into the screen (`RemoteTest`).
- **The walk's first runs** (2026-12-01): the decline by a withdrawn prompt and the yes by the PIN typed into SystemUI's own
  `lockPassword` (UiAutomator) both work; the yes found a real desk bug — nonces kept by phone, dropped when any of its
  connections ended — fixed by keeping them per connection (5d93c206). `ApprovalPrompt` logs which callback answered and
  its error code under `NeueRemote` (never a key), for the next run that fails.
- **Open: the phone walk's gestures** (`aPhoneHeldUpright`, pixel_7): a double-tap and, later, a two-finger tap each failed
  once and passed in between. If any gesture step there fails again, its steps wait until the app is idle between gestures
  and the observation is retried — never the gesture's effect.
- **Review from the phone** waits; the message is defined and refused nowhere yet, since the review's changes are read
  at the desk.

### 14.10 The advisor measured (2026-12-01)

- **`AdvisorTrial`** (core `ai/eval`): every item of Hand odds, Rulings and Card truth asked twice through the app's own
  runner — by the newest Sonnet with `consult` offered, its advisor a loop of the newest Opus with the same look-ups, and
  by the newest Opus alone. Models are families resolved from the connection's live list (`Routes.newest`), never ids in
  the code. Each answer graded by code; the arms read as pairs by item, Wilson ranges, the exact McNemar test on the split
  (`PairedMath.mcnemar`), "no difference shown" above p 0.05, and dollars per passed item at list prices, the advised arm's
  executor and advisor together.
- **In CI** (`AdvisorTrialTest`, scripted): an executor that only knows what the advice says, an advisor that knows the
  key, a model alone that knows half — so the advised arm passes only if the advice crossed, `consult` is offered to the
  executor alone, and the reading calls it.
- **Live**: `NEUE_LIVE_ADVISOR=1` with `ANTHROPIC_API_KEY`, running `AdvisorLiveTrial`; the reading is printed and written
  to `app/neue/build/advisor-trial.txt`. The key is put in the store for the run and removed after. kai runs it; a route
  or preset changes default only on its numbers.
- The trial is the panel's `consult` wire (O.3a). The API's own advisor tool (O.3b) is measured the same way once it lands.

### 14.10½ Blind work never on Codex

- `BlindWork.refusal` (core) is the one refusal for work whose test is kept on this computer — the course exam, Shootout's
  exam and ablation, Sleep with Ai and Deep (`W.md` §12.8): Codex's sandbox reads any file. Claude Code runs with no tool
  of its own beside its request's own tool server, and API connections read nothing.

### 14.12 O.4 planned (approved 2026-12-01)

- **O.4a, claims in the engine** (code only): `Claim(resource, read|write)` declared at spawn and granted by `CrewEngine`;
  one write claim a resource, a second gets `Conflict` (queues, or is refused when the spawn said not to wait); reads
  never block; Claimed/Released/Conflict in the log and the fold. Sleep's one-job-a-deck and "a study and an exam never
  run together" become claims (the study's side after Dec 7). *Measure*: a canary of conflicts, queued tasks read as
  waiting by the stall watch.
- **O.4b, the worker**:
  - `AiHost` answers a write only inside the task's claims, and **a claim only inside the crew's profile scope**
    (`ScopeTargets`): a spawn claiming outside it is refused with why, and the host checks both (the review).
  - `ui` is the root's alone; workers are headless (a deck through the library and its versions, never the builder).
  - **A change to a deck's cards stays the person's** (G.9): workers' and the root's deck changes are `deck_propose`s,
    queued for the person's Apply in order, de-duplicated, the root's summary beside them — the root never applies one.
    Workers' knowledge writes (playbook, guide, brain) are what the claims hold and O.4c's review keeps or undoes.
- **O.4c, the crew-wide review**: each `Wrote` with its undo; grouped by task, reports beside; keep or undo each; until
  the next run of its kind; an unattended crew's review in the tray. *Measure*: keep-rate per crew and role.
- **O.4d, injection between agents**: notes, reports and advice `Untrusted`; **a task that read outside is tainted, and its
  knowledge writes always wait for the person's Keep**, marked "read from outside: <sources>" — never applied by "apply
  what passes" or any automatic path; numbers still go through `Evidence.judge`; a proof lifts only the mark, never the
  Keep (the review: a course study is tainted by nature). A report carrying a grant, claim or route changes nothing.
- **O.4e**, the engine's effects under a profile: after Dec 7.

### 14.13 O.4a, claims in the engine (2026-12-01)

- **`ClaimBoard`** (core): one write claim a resource across every crew and the app's own learning jobs; a read never
  blocks and is never blocked; holders by name (`<crew>/<task>`, `sleep/<deck>#n`). `Claim(resource, write)` names a
  deck, playbook, guide, brain, web, world path, effect, `prefs` or `ui`; anything else is refused at spawn.
- **In the engine**: claims are declared at `spawn` (kept on the `SPAWNED` entry, so a resume claims the same), taken
  **before the lane** — a task waiting for a writer holds no lane and reads as waiting its turn, never stuck — and let go
  at its end, however it ends. A conflict is said in the log (`CONFLICT`: "playbook:d1 is being written by crewA/t1") and
  shown as the task's `waitingFor`; a spawn that said not to wait is refused with the same words.
- **Sleep's one job a deck is a claim** now: a write on `brain:<deck>`, so a second sleep is refused and a crew's worker
  claiming that brain waits for it — one mechanism, as §8.5 asked. The study's side joins after Dec 7. The study's browser
  keeps its own one-holder lock (`Claims`, O.2c) until it folds into the board.
- **Deadlocks closed** (the review of deba05f8):
  - *all or nothing*: a holder's claims are granted together or not at all, so two tasks asking for {A, B} and {B, A}
    never each hold one and wait on the other;
  - *starter and child*: a child shares its starter's write claim (one line of work; the starter's report carries the
    child's writes); a conflict with a task further up its line is refused at spawn ("held by a task that started this
    one"), never queued;
  - *leaks*: a waiter looks again every 5 s; a holder no longer alive — a crew task ended or in no crew, a learning job
    that ended — is released and said in the diagnostic log.
- **Tests**: `ClaimBoardTest` (6: one writer, reads free, a second crew's writer waiting with why, a no-wait spawn refused,
  claims gone with their task, an unknown resource refused, crossed asks both finishing, a child under its starter's claim
  and the line above it refused while another line waits, a leaked claim let go and said); `SleepHolderTest`; the crew
  suites unchanged.

### 14.11 A slow wasm runner, read as a one-off (2026-12-01)

- 5d93c206's Build (run 46628544651): `:core:wasmJsNodeTest` failed one test of 3,986,
  `DuelScaleTest.theBriefOnAFullTableAndTheMenusSpeed` (the duel's menu read under 3,000 ms on Node). Nothing on this
  branch touches `core/duel` (`git diff f9e6d604..5d93c206 -- app/core/src/*/kotlin/**/duel` is empty). The failed job,
  rerun once, passed. Should it fail again it is recorded, and its budget raised for wasm alone only after Dec 7, on kai's
  word — it is the duel's.
- The same run's emulator walks passed on both devices, the remote's walk whole: pairing, the unsigned Stop, the raw
  unsigned Start refused, the prompt's Cancel or its withdrawal sending nothing, and the PIN's yes signed and applied.

## 15. kai's decisions (2026-11-30)

1. **The budget is the person's**: a time, a share of a plan's limit, an amount of money, or none. Hence the usage
   tracker for plans and the price calculator for API connections (§4.4, §7.5).
2. **Writing card effects is the person's choice** in every profile, not a preset's (§8.1, §9).
3. **The model is the person's choice**, read live so newer models appear without an update; Fable is in *Best* (§7.3).
4. **Runs are the desk's alone**, and a phone controls them remotely (§7.1, §10.1).

### 14.14 O.4b, the worker (2026-12-01)

- **`Roles.WORKER`**: reads like a scout and writes the brain's knowledge — `playbook_write`, `playbook_check`, `memory`,
  `brain_check`, `code_propose` — and proposes with `deck_propose`. Started by `agent_spawn` with `claims`
  ("write playbook:<deck>") and `wait`; a scout claiming a write is refused.
- **A claim only inside the crew's scope** (`ClaimScope.spawnRefusal`): each write claim's target (`deck:`, `web:`, the
  World, effects, settings) must be in the profile's scope; `ui` is never a task's.
- **A write only inside the task's claims** (`ClaimScope.needed`/`writeRefusal`, checked in `AiHost` on every changing call
  of a role that writes): the task's own claims and its starter's; a write no claim can hold (the person's memory, a deck's
  cards) is refused with why.
- **Headless**: `ClaimScope.HEADLESS` (open, save, undo, run_action, navigate, the pool, the World's windows) is never a
  task's — taken out of the worker's tools and refused at the host.
- **A deck's cards under a crew are the person's**: `edit_deck` under any crew profile — a worker's or the conversation's
  own — is refused with "propose it with deck_propose". Proposals queue as G.9's always have.
- Tests: `ClaimScopeTest` (scope, claims, a worker holding nothing it can never use).

### 14.15 O.4c, the crew-wide review (2026-12-01)

- **Each write kept with its undo** (`CrewReview`, `CrewWrite`; the app's `CrewReviews`): when an agent that writes calls a
  changing tool, `AiHost` reads the files its claims name before, and after a success keeps what changed in
  `ai/crews/<conversation>/wrote.json` (this device's) — a guide or web's notes as entries added and removed, a playbook
  entry by entry (JSON before and after), the code library's manifest whole. Brain checks are the app's own computation
  and are not reviewed.
- **Keep or Undo each**, grouped by task in the crew's panel. An undo takes back only that write: a memory file's own
  entries (`MemoryReview.revert`, the person's since left alone); a playbook's entries only while each still reads as the
  write left it, all or nothing; a whole file only while unchanged. A later write to the same place is decided first.
- **Until the next run of its kind**: when the conversation's next crew begins, what still waits is kept as it stands,
  marked "kept: the next run began". A scheduled crew's review waits in its own conversation's panel.
- **Measured**: kept of decided, per role, under the review (`CrewReview.keepRate`).
- Tests: `CrewReviewTest`.

### 14.16 O.4d, injection between agents (2026-12-01)

- **Tainted by what it read** (`Taint`, core): a task that calls a tool bringing outside words in — the web, the community's
  lists, a video, a course's kept pages and replays (`ToolTiers.OUTWARD`, `course_*`, `replay_library`) — is tainted by
  that source, kept per task in `ai/crews/<conversation>/outside.json`. A task that reads the reports or advice of its own
  agents (`agent_wait`, `agent_inbox`, `consult`) takes on their sources.
- **A tainted task's writes wait for the person's Keep**: each `CrewWrite` carries `outside`, shown as "Read from outside:
  … — it waits for your Keep"; the next run's settle keeps everything else and never these. No automatic path keeps one.
  Numbers in them still go through `Evidence.judge`.
- **Words change nothing**: notes, reports and advice reach a model inside `Untrusted.wrap` (they already did); grants,
  claims and routes are read only from the spawn's own arguments and the person's settings, so a report naming one is
  words.
- Tests: `CrewReviewTest.aWriteFromATaskThatReadOutsideWaitsForThePersonsKeepAlone`.

### 14.17 Open, and the one release (2026-12-01)

- **After Dec 7** (the regional rule: nothing that touches table play, the search seat or the matchup study path):
  - O.3b, the API's own advisor tool;
  - O.4e, the engine's effects under a profile;
  - W.4's `prior` packages, gated as a search version;
  - the study side of claims (a study and an exam never together, on the board);
  - self-study as a crew (the Study-a-course flag) and its proof re-run — and before the flag turns on, the profile's
    WAIT / ASSUME / PARENT answers hold for a study run as a crew's task exactly as for an agent's question (the review of
    7e31419e, f): a study's `ask_user` is a crew task's question, never the panel's;
  - cue cooling.
- **Decided (kai, 2026-12-01, relayed by the reviewing session after the release):**
  1. **Build the post-Dec-7 work now, on `claude/deck-brain-design`; release only after the regional, on kai's word.**
     `main` stays at 86a52aac, nothing is dispatched. Every change to table play, the search seat or the matchup study is
     behind a switch whose default keeps today's behaviour, so the release after Dec 7 changes nothing at the table until a
     gate passes or kai turns it on.
  2. **Sleep: always the person's Keep** — no "apply what passes" (`W.md` §13.7).
  3. **Sleep: suggestions only, no schedule kind** (`W.md` §13.8).
  4. **Offer Overnight** in the crew dialog and `profile_propose`: asks ASSUME, resume on, destructive Off, a minutes
     budget required; its words say plainly it runs unattended for hours, makes its own assumptions and says them in its
     report, resumes after a restart, never deletes, and every write waits for the review.
- **The build order** (each slice pushed once, CI finished, its head reviewed by the reviewing session):
  a. Overnight. b. O.3b, the advisor tool on `AnthropicBackend`'s beta path (an opaque part older builds read, both ends
  Anthropic and a valid pairing only; duel seats and the Lounge unchanged unless a seat opts in, none by default).
  c. W.2b: DECISION checks by `Review.judge` at code-found moments, RULING by engine positions; the table's retrieval
  behind a switch, off. d. O.5c, Ai vs Ai seats as crew roles (`MatchFairness`, `MatchCommunication` green, and a law test
  that nothing of one seat's session reaches the other). e. W.5c, Regret's ties by a canonical key as a new search version,
  gated on the ladder at pairing 2; replaces the one in use only if the gate passes. f. W.4 `prior` and W.5d (checked lines
  as move order) as new versions and players, off; the runner of the paired series on kai's deck built, the run kai's.
  g. O.4e, the engine's effects under the profile. h. The study side of claims; self-study as a crew (flag flip with the
  proof re-run on a principles and a matchup script, and the course-scope checklist); cue cooling (`sleepCueCooling`, off).
  i. W.5a's promotion path, behind `brainInsights`.
- **Watch**: the phone walk's gestures (§14.11): one more failure of a gesture step and its steps wait for the app to be
  idle, retrying the observation only.
- **Watch**: the tablet's opening test, `NeueSmokeTest.neueOpensOntoTheTabletsDeck` on pixel_tablet, failed twice in this
  work in two different ways, each passing on one rerun: out of memory on 867afa5c (run 46591192952) and its 600 s timeout
  on cbfd8f4b (run 46757515378). **A third time**: trace the tablet's start-up memory and time before going on — what the
  holders build at open, now that crews, the brain, the remote's Settings rows and the advisor exist.
  - **The third time, traced** (b5878741, run 46778289820; a different test, `theRemoteSignsOnlyAfterItsOwnerSaysYes`, its 600 s
    timeout at `ActivityScenario.launch`): the cause is not the new holders. The card pool's download, `fetchAllCards`,
    decodes YGOPRODeck's whole response as one string; on the emulator's 192 MB heap its 24 MB and then 48 MB buffers fail
    with OutOfMemoryError again and again through the walk (00:33, 00:37, 00:39, 00:40 in its logcat), each test in the one
    process carrying the last one's heap. By the sixth test the heap stood at 173 of 192 MB, the app drew a frame every
    ~220 ms for ten minutes, and `ActivityScenario.launch`, which waits for the main thread to fall idle, never returned.
    The out-of-memory failure on 867afa5c reads as the same. **The fix is its own slice** (an APK change in `:core`): decode
    the pool as a stream, never one string — and the remote's test launches by the clock as the walk's others should.
  - **Fixed, its own slice** (the reviewing session's call: before cue cooling and i): `YgoProDeckApi.streamAllCards` reads the
    body as a stream and splits a card at a time out of it (`JsonArrayElements`, holding one card, never the document);
    `fetchAllCards` keeps its shape on top of it. Proved by `JsonArrayElementsTest` (every chunk size, braces, escapes and
    multi-byte text in strings) and `PoolStreamTest` (a synthetic 60 MB pool through the real client, at most 16 KB held for
    a card — a counting measure, not the runtime's memory). The remote's smoke test starts the app by an intent and waits by
    the clock. One commit, applying to `main` (86a52aac) alone: `claude/pool-stream-fix`, for a hotfix if kai chooses one in
    the regional's week; the same commit on this branch.
  - **kai's choice** (2026-12-02, relayed by the reviewing session after `claude/pool-stream-fix` went green on every job,
    the tablet walk included): **no hotfix** — the fix goes out with the post-regional release, from this branch (7c2002e7).
    `claude/pool-stream-fix` stays as it is, released from nowhere.
- **The branch `claude/deck-brain-design-hold`** parked commits while CI ran; the proxy cannot delete it — kai deletes it.
- **One release at the end** (kai: "wait until everything is done"; after Dec 7, on kai's word): neue-v1.2.11 and v1.4.88,
  notes counted since neue-v1.2.10 / v1.4.87 (both shipped 2026-12-01 from `main`, now 86a52aac; neue-v1.2.10 is spent),
  in `docs/releases/neue-v1.2.11-v1.4.88.md`, given to `release-neue.yml` as its `notes_file`. Say in the notes: the
  card pool's stream fix and the switches, all off (`USE_BIOMETRIC` already shipped in v1.4.87 from `main`).

### 14.18 O.5a, Sleep as a role (2026-12-01)

- **`Roles.SLEEPER`** (not among the roles an agent may start): Sleep with Ai's sweep, and Deep's inline answer probes, run
  as the app's own task of the sleep's crew (`Crews.codeTask(…, Roles.SLEEPER)`), seen in its block and stopped by its Stop,
  in a lane of their own (`SLEEPS`, one at a time) so a sleep and a brain check never wait on each other. The model is
  reached only through the sleep's one tool on a server of its own, as before; the deck's one-job claim stays `brain:<deck>`
  on the board (`oneJob`), and every op still goes through `SleepGate` to the person's Keep.
- Deep's batch is created and waited for outside any task (it may take a day); its finish is `sleepResume`'s, as before.
- Measured: the Sleep suites unchanged and green; `SleepSweepRunTest` also holds that the sweep ran as a sleeper's task
  and ended.

### 14.19 O.5b, Shootout's requests as a role (2026-12-01)

- **`Roles.JUDGE`** (not among the roles an agent may start): a hand judged, the deck read and the ablation's answers run as
  the app's own task of Shootout's crew (`shootoutRequest` → `Crews.codeTask(…, Roles.JUDGE)`), in their own lane
  (`SHOOTOUT`, as many at once as an API connection allows), seen and stoppable. The model still holds only that request's
  one tool, on a server of its own on a plan; `BlindWork` still keeps the exam and the ablation off Codex.
- A crew holds at most 400 tasks, so Shootout's crew is a new one every 300 requests (`shootout-<run>-<k>`).
- Off the desk (no crews), the request runs as before.
- Measured: Shootout's suites unchanged and green; `ShootoutJudgeTaskTest` — a hand judged as a judge's task, offered only
  `shootout_judge`, ended.

### 14.20 O.5d, finished crews synced as history (2026-12-01)

- **`CrewHistory`** (core): once every task of a crew has ended, and at least one was a model's agent (not the app's own
  checks, sleeps or Shootout's requests), its asks, states and reports are written to `ai/crewhistory/<conversation>/<run>.json`,
  which syncs. The running crew's log, its review, its taint and its transcripts stay under `crews/`, device-only.
- **Shown, never read** (the review of the plan): the conversation's panel shows another device's finished crews as
  "Agents on another device · history, read-only" (`Crews.elsewhere`). They are never resumed or reviewed there, and no prompt,
  brief, recall, memory, brain or tool reads them, so they are never a source or a proof. `CrewHistoryLawTest` holds it: only
  the crews' writer, the panel and Forget's list name the folder, and a report carrying an instruction is only ever shown.
- Forget everything empties `crewhistory/` (`DeckLearning.FORGOTTEN`).

### 14.21 The independent review of 7e31419e, fixes 1–4 (2026-12-01)

1. **A kept distil writes the guide** (and the ledger) beside its marks and forwards (`sleepDecide`); a later Keep and a
   later sleep are not refused, and Undo puts the guide back (`SleepHolderTest.keepingADistilWritesTheGuideAndUndoPutsItBack`).
2. **Agents' words are opinions** (`Evidence.OPINIONS`: every crew tool, `consult`, `delegate`): never the proof of a
   number (`EvidenceOpinionsTest`).
3. **An agent's memory write is pinned** to the resource its claim and scope were judged on (`ClaimScope.PINNED`, put on
   after the input check so no model can send it; `scopeTargets` reads it): a deck opened while the call waits in the tray
   is never the one written (`WorkerPinnedTest`).
4. **An agent's numbers are judged on its own transcript** (`CrewRun.evidence`), in the guide, the playbook, the reader's
   guide and proposals — never the panel's conversation (`AgentEvidenceTest`).

### 14.22 The independent review of 7e31419e, fixes 5–7 and (a)–(f) (2026-12-01)

5. **A code proof obeys its switch and its deck everywhere**: Settings' "numbers from Ai's code" off stales every code
   proof (`Evidence.codeOff`) in the guide's write and its recheck; a guide written for a deck not open is stamped with that
   deck's print; the recheck never revives a code proof — only a new `code_run` of an admitted package does
   (`CodeOffTest`, `CodeProofStaleTest`).
6. **Sleep's Undo restores only what is still its own**: a reword undone only while the entry is exactly what Sleep made;
   restate, merge and reword never bring back a record a newer one has replaced (`SleepUndoTest`).
7. **The remote's door is bounded**: a line read to a limit (2,000 characters pairing, 8,000 talking) and the connection
   closed past it; a pinned phone's silence closes its line after 30 minutes (it opens again on its next message); five
   connections at once, the next closed (`RemoteServerTest`: a 1 MB line with no end closes, memory flat; the cap).
- (a) A revoke and a connection can never pass each other: the pin's lookup and the socket's place among the live ones are
  one step under the lock, the revoke takes them under the same lock, and a message whose phone was revoked after its check
  is dropped, never applied.
- (b) Nonces are pruned as they are issued, at most eight a connection, the oldest going first.
- (c) A full list of phones refuses pairing in words ("10 phones are paired: unpair one first"), never "paired".
- (d) A signed id's parts never hold '/' (`RemoteMessages.ambiguity`): the phone refuses to sign one, the desk to check one.
- (e) **Admitting is its own call**: `code_run` only reads, and refuses a package not admitted here; `code_admit` (a write,
  under the brain's claim) runs the gates and the critic, on the calling agent's own connection.
- (f) The self-study flag's checklist (§14.17) names the profile's WAIT / ASSUME / PARENT for a study as a crew's task.

### 14.23 Slice a: Overnight offered (2026-12-01, kai's word)

- **`CrewForm.OFFERED`** holds Overnight, and so do `profile_propose`'s enum, the remote's profiles and the schedules' presets.
  The form admits it with minutes alone (`CrewForm.MAX_MINUTES`) and refuses money or a blank time. The preset asks ASSUME,
  resumes, has destructive Off, and reaches what Free hand reaches.
- **Its words** in the dialog say it runs unattended for hours, makes its own assumptions and says them in its report,
  resumes after a restart, never deletes, and that every write waits in the review for Keep or Undo.
- **Its assumptions are counted by the app** (`Assumptions`): each "assumes no" answer an agent got is read off its own
  transcript, which a resume takes up, and listed under the report — never left to the model to mention.
- **What it rests on**, unchanged: resume on opening (`Crews.restore`, `profile.resume`), the clock that skips the night
  (`CrewResumeTest.aResumedCrewKeepsItsBudgetAndItsClockSkipsTheNight`), the review's Keep and taint's hold
  (`CrewReviewTest`).
- Tests: `CrewBudgetTest.theFormStartsOnlyWhatTheEngineCanHold` (admits with minutes, refuses without), `AssumptionsTest`.

### 14.24 Slice b planned: O.3b, the API's advisor tool (facts from the Claude API reference, 2026-12-01)

- Server tool `{"type": "advisor_20260301", "name": "advisor", "model": <advisor>}` (optional `max_uses`, `max_tokens`,
  `caching {type: ephemeral, ttl: 5m|1h}`), on `client.beta.messages` with beta `advisor-tool-2026-03-01`; in the Java
  SDK, `BetaAdvisorTool20260301` wrapped through `BetaToolUnion`'s advisor factory (`javap … BetaToolUnion | grep -i advisor`).
- The response carries `advisor_tool_result` blocks whose `content` is `advisor_result` (text), `advisor_redacted_result`
  (`encrypted_content`, unreadable, replayed as is — every 5-family advisor) or `advisor_tool_result_error` (`error_code`).
  The whole content goes back on the next turn, with the beta header kept while the history holds one.
- **Pairing**: the advisor at least as capable as the executor, by the reference's table (e.g. an Opus 5.5 executor takes
  only Mythos/Fable 5.x or Opus 5.5/5; Sonnet 5.5 rejects Opus 4.x advisors). An invalid pair is a 400, so the app offers
  the tool only on a pair in its own copy of that table. Opus 5.5, Fable 5.x and Sonnet 5.5 executors reject a forced
  `tool_choice`: nudge from the prompt.
- Never change or drop the advisor, its model or caching mid-conversation (it invalidates thinking blocks; Fable/Mythos
  5.2 refuse it): set once per conversation.
- **The plan**: an opaque `Part` for the advisor's block, kept and replayed by the Anthropic wire only, shown as "Ai
  consulted its advisor", read by older builds as nothing (an `OldDataTest` case); offered only where both ends are
  Anthropic and the pair is in the table; the duel seats' and the Lounge's backend unchanged unless a seat opts in (none
  does by default).
- **The SDK holds it** (`anthropic-java` 2.66.0, checked with `javap`): `com.anthropic.models.beta.messages.BetaAdvisorTool20260301`,
  `BetaToolUnion.ofAdvisorTool20260301(…)`, and the blocks `BetaAdvisorToolResultBlock` (+`Param`), `BetaAdvisorResultBlock`,
  `BetaAdvisorRedactedResultBlock`, `BetaAdvisorToolResultError` (each with its `Param`), and `BetaAdvisorMessageIterationUsage`.
  So the advisor goes through `client.beta().messages()` as its own path of `AnthropicBackend`, chosen only when a request
  offers the advisor; every other request keeps today's `client.messages()` path byte for byte. The history's `Part.Opaque`
  (the whole content as it came) already replays a turn exactly; a beta turn's opaque is marked as the beta's, so a request
  on the plain path never replays a block it cannot read.
- **The review of the plan added three** (2026-12-01):
  1. *The advisor's usage counted*: its tokens arrive per iteration (`BetaAdvisorMessageIterationUsage`) and are billed at the
     advisor model's rates; they fold into the round's `Usage`, priced with the advisor's model in `Prices`, so Spend, a
     crew's dollar budget and the traces count them. Test: a scripted response with an advisor iteration costs both parts.
  2. *A pending advisor call*: after `pause_turn` (or a `tool_use` in the same turn) a request without the tool is a 400, so
     once offered the tool stays on every request of that conversation (set once); the pause_turn continuation is tested.
  3. *Fable/Mythos 5.2 executors* take only Fable/Mythos 5.2 advisors and refuse an edited tool on every account: a test that
     a conversation that used one advisor model is never offered another. The pairing table is copied exactly, its date in
     a comment.

### 14.25 Slice b: O.3b, Anthropic's advisor tool (2026-12-01)

- **`Advisor`** (core): the pairing table copied exactly from the reference (dated in a comment), `valid`, `offer` and
  `choices`. It is offered only on Anthropic, on a valid pair, with both models priced, so its cost is never uncounted.
  **Set once**: the conversation's `AiSession.advisor` wins over the setting, so a conversation never sends another
  advisor (Fable/Mythos 5.2 refuse an edited tool) and keeps the tool while a call may be pending.
- **Where**: `AiConnection.advisor` ("" by default: nothing changes until the person picks one in Settings ›
  "Advisor on …", which lists only valid, priced models). The panel's conversations only: never at the table
  (`MODE_DUEL`, `MODE_MATCH`), and the Lounge, Ai vs Ai seats, crews, studies and helpers build their requests without it.
- **The wire** (`AnthropicAdvisor.kt`): a request with `TurnRequest.advisor` goes through `client.beta().messages()` with
  `advisor-tool-2026-03-01`. It is today's request exactly (`params`), read as JSON, with the advisor tool added. Its turns
  are kept whole as `Part.Opaque("anthropic-beta", …)` and replayed as they came, encrypted advice included. The plain wire
  never sends that opaque back. Every other request takes the plain path, unchanged.
- **Its cost** (the review, 1): `advisor_message` iterations are folded into the round's `Usage` at the advisor's price
  (`Advisor.fold`), so Spend, a crew's dollar budget and the traces count it; an unpriced part leaves no cost, never a
  smaller one.
- **The chat** shows "Consulted its advisor" as an activity line; the advice itself is the model's.
- Tests: `AdvisorTest` (the table, the offer, set once, both prices), `AgentLoopTest.aPausedTurnCarriesOnWithTheSameAdvisor`,
  `AnthropicAdvisorTest` (the tool and beta, blocks replayed whole, the plain wire never replays them, an advisor iteration
  priced), `OldDataTest.aConversationFromBeforeTheAdvisorHasNoneAndOneThatUsedItStillReads`.

### 14.26 Slice d: O.5c, Ai vs Ai seats as crew roles (2026-12-01)

- **`Roles.SEAT`** (`match-seat`, not among `ALL`): each language-model seat's cue runs as the app's own task of its
  match's crew (`CrewSeat`, crew `match-<id>`, lane `matches:local`), seen in its block and stopped by its Stop. Only
  the running is the crew's: the seat is the `AgentPlayer` it was, handed by `MatchReferee` exactly its own cue's words
  and its own seat's tools. A seat the app's search plays (`DoorPlayer`) is not wrapped. Off the desk, the seat plays as
  before.
- **Nothing of a seat reaches the other or another device** (the review's two additions):
  - the task claims nothing and runs under no profile (a match table is not a deck's brain);
  - a match's crew is never history (`CrewHistory`: a `match-` crew or any `match-seat` task, never written);
  - a seat's conversation is `seat-<id>` (Ai vs Ai and the Lounge's), device-only (`InboundPath.aiPrivate`), and
    `recall` never reads a conversation of `MODE_MATCH` — a seat's from before, synced under its old id, included.
- **And by its mode** (the review of d): the sync sender reads a conversation's stored mode, so a seat's kept before
  `seat-` ids, under a plain id, stops travelling too (`AiSession.isSeatText`, remembered by the file's time and size).
- **`codeTask` stops its task when its waiter is stopped**: a seat's cue past the referee's time no longer leaves the
  task running unwatched (this held for checks and sleeps too).
- Tests: `MatchFairnessTest` and `MatchCommunicationTest` green as they were; `CrewSeatTest` (each seat hears its own cue
  and calls its own seat's tools alone, its cues are `match-seat` tasks of the match's crew under no profile, the crew is
  never history; a seat's conversation neither syncs nor is recalled); `CrewHistoryLawTest` holds `CrewSeat` to it.

### 14.27 Slice g planned: O.4e, the engine's effects under a profile (2026-12-01)

What exists (read for this slice): nothing reads `RunProfile.writeEffects`; there is no `effectsBudget`; a script is written
with `world_write` to `lib/effects/<code>.js`, refused by `FxAsks.gate` unless the card is on the asked list, which only the
person's click fills (`FxAsks.go(…, FxReviews.PERSON)`, `NeueHolders.go`); `FxAsk` keeps `from` (where the ask was made),
not who asked; nothing records who wrote a script; a line's `Check` keeps its note and library hash, not its cards.

The plan:
- **`RunProfile.effectsBudget`** (cards, 0 by default): with `writeEffects` Allow, a crew's `fx_request` adds its cards to
  the asked list itself — `FxAsks.goProfile`, the asker `profile:<crew>`, within the budget counted over the crew's run,
  its cost said first in the result (`FxCost`). Ask: the request waits in the Questions tray with its cost, and only the
  person's yes adds it. Off: refused. A panel's conversation is unchanged (the person's click alone).
- **`FxAsk.asker`** ("" or `person`, or `profile:<crew>`): who asked, beside `from`.
- **A check through Ai's unasked script is not CHECKED**: `Check.cards` keeps the cards a line's run used; `BrainItems`
  reads a checked line whose cards include one a profile asked for and the person has not played (`FxTrust.playedByYou`) as
  SHOWN, "checked on Ai's script for X".
- **The dialog**: Card effects Off / Ask / Allow and a number of cards, the person's in every preset; its words say what
  each means.

### 14.28 Slice g: O.4e, card effects under a profile (2026-12-01)

- **The person's choice in every preset**: the crew dialog's Card effects — *Ask me* (the default), *Write effects* with a
  number of cards (`RunProfile.effectsBudget`, at most 60; Allow with no number is refused) or *No effects*
  (`CrewForm.Fields.writeEffects`, `effectsCards`). A narrower profile has no more cards.
- **A crew's `fx_request`** (`AiEffects.underProfile`): Off refuses it; Ask puts it in the Questions tray with its cost and
  adds it only on the person's yes (as the person's ask); Allow adds its cards itself (`FxAsks.goProfile`, `Effects.goProfile`)
  within the budget over the crew's run, the cost said in the answer. Outside a profiled crew `fx_request` only offers, as
  before: the person's click alone asks.
- **Who asked is kept** (`FxAsk.asker`: "" the person's, `profile:<crew>` a crew's); a card the person asked for stays the
  person's and costs the crew nothing. The gate is unchanged: Ai writes only an asked card, whoever asked.
- **Never CHECKED on Ai's own script**: a line's run keeps the cards it used (`Check.cards`); `BrainItems` reads a checked line
  through a card a crew asked for and the person has not played (`FxTrust.playedByYou`) as SHOWN, "checked on Ai's script for
  X" (`BrainRead.aiScripts`). Playing the card's script once makes the check stand.
- **The review of g, answered**: the dialog says the estimate beside the card count (`FxCost` for the connection in use, as
  the Effects app says it); a worker holds `fx_request` (an ask, claiming nothing: `ClaimScope.needed` → none); and the
  writing itself starts when the person opens Effects, spent there, never from the crew's budget — said in the answer
  (`FxAsks.WRITING_STARTS`) and the dialog. CLAUDE.md's effects rule says the profile's way.
- Old data: an ask with no asker, a profile with no budget and a check with no cards read as the person's, none and none
  (`OldDataTest.anAskAProfileAndACheckFromBeforeO4eReadAsThePersonsAndNone`).
- Tests: `EffectsUnderProfileTest` (within the budget and kept as the asker, past it refused, the person's ask left theirs,
  the gate; a check through Ai's script shown; the form).

### 14.29 Where the post-regional order stands (2026-12-01, for the next session)

- **Done on `claude/deck-brain-design`** (each reviewed by the reviewing session, CI green unless said):
  a Overnight (§14.23) · b the advisor tool (§14.25) · c W.2b decisions, rulings, the table's retrieval behind
  `brainRetrieval` (W.md §12.22–12.24) · d Ai vs Ai seats as crew roles, seats' conversations device-only and never recalled
  (§14.26) · e W.5c canonical ties, **gate not passed** (p 0.875; W.md §12.25) · f W.5d and W.4 `prior` as players, their
  series on kai's deck, "Use it at the table" after a pass (W.md §12.26) · g O.4e card effects under a profile (§14.28;
  pushed with this note, CI to be read).
- **Left, in order**:
  - **h.** The study side of claims (a study and an exam never together, on the board); self-study as a crew — its
    flag-flip commit with the proof re-run on a principles script and a matchup script, the course-scope checklist, and
    the profile's WAIT / ASSUME / PARENT holding for a study's `ask_user` (§14.17); cue cooling (`sleepCueCooling`, off).
  - **i.** W.5a's promotion path (a supported hypothesis → a MEASURED principle), behind `brainInsights`.
- **The rule for all of it** (kai, 2026-12-01): built on the branch; every change to table play, the search seat or the
  matchup study is behind a switch whose default keeps today's behaviour; **no release, no change to `main`, no dispatch**
  until after the regional (Dec 7) and kai's word. `main` stays at 86a52aac (neue-v1.2.10 / v1.4.87).
- **How each slice ships to review**: push once per slice after the full core and neue suites pass, let CI finish before
  the next push (a push cancels the run before it), report the head to the reviewing session, fix what it asks.
- **kai's to do**: delete `claude/deck-brain-design-hold`; run the exam baseline after Dec 6; capture plan usage after Dec 7;
  `NEUE_LIVE_ADVISOR=1` for the live advisor trial; start the playbook's series on a deck (Test scores) when wanted.

### 14.30 Slice h1: the study side of claims (2026-12-01)

- **On the crews' board** (`StudyClaims`): a course study holds its deck's brain, playbook and guide as a writer
  (`study/<course>`); an exam holds the deck's brain (`exam/<course>`) — the board stands between writers only, and the
  brain is the hold Sleep takes (`oneJob`). So a study, an exam and a sleep of one deck are never together, and a crew's
  worker writing the deck's playbook or guide waits for the study, as the study waits for it. A course with no deck claims
  nothing. Released when the job ends, whatever way.
- **Both ways in words**: an exam still refuses while a study goes; a study now refuses while an exam is sat
  (`CourseStudies.refusal`), and either says on the board why it waits.
- **For the self-study flag** (h2): a study run as a crew's task must take these claims as that task's own (one holder), or
  its own crew's claim on the playbook would refuse it — the flag-flip commit settles it.
- Test: `StudyClaimsTest`.

### 14.31 Slice h2 planned: self-study as a crew, the flag flip — the reviewing session's checklist (2026-12-01)

Each item needs a test or a line in the proof's record:
1. **Scope**: a course study's crew profile is `deck:X` + `course:<id>`; course tools get that per-course target, never
   COURSE-wide; a course tool naming another course is refused.
2. **Claims as the task's own holder**: the study's `StudyClaims` are taken by that crew task (one holder), so its crew's own
   playbook claim never refuses it; released with the task.
3. **The clamp**: the study's own rule and the crew's profile, the stricter of the two (D, already in `AiHost`); a Look-only
   study crew writes nothing.
4. **BlindWork**: an exam inside a crew still refuses Codex, and `ReplayExam.heldFor` is still the one gate for any reader in
   the crew, the advisor and `consult` included.
5. **The browser claim**: one task drives the study's browser at a time.
6. **asks**: a study's `ask_user` under WAIT goes to the tray, under ASSUME is answered by the stated assumption (logged),
   under PARENT goes to the starter; the person's own Fine Tuning path unchanged.
7. **The proof re-run** on a principles script and a matchup script: the crew path ends with the same guide, notes and
   playbook files as the old path, byte for byte, on a scripted model with a fixed clock; MODE_PRINCIPLES' bars (no web, no
   consult, no crew tools) hold inside the crew.
8. **The old path stays**: TuneLauncher, MATCHUP_STEP and `againstId` runs start exactly as before; the crew entry point is
   a second way in, never a replacement.
Then cue cooling (`sleepCueCooling`, off), then i (W.5a's promotion path behind `brainInsights`).
- **What exists for h2** (read 2026-12-01):
  - No flag yet. Copy the pattern of `AiPrefs.brainInsights`: a pref, `AiSettings.INTERNAL`, `SyncedPrefs`, a Settings `MuSwitch`.
  - Nothing spawns a study onto a crew. `CourseStudies.run` → `loop` → `step` → `AiState.studyStep(...)` (StudyStep.kt:38)
    builds a `StudyRun` and its own `AgentLoop`, with no `CrewRun`. The only study-on-a-crew is a test
    (`CrewsTest.aStudyAsACrewTaskIsHeldToTheCrewsProfile`, a hand-built `StudyRun` + `CrewRun`).
  - The clamp already holds: `AiHost.dispatch` folds the study's rule with `profileOf(studyCrew.crew)` (the stricter), then
    `scopeRefusal`.
  - Gaps to close:
    - On the study path, AiHost checks only `barredWhy(MODE_COURSE)`, never the crew's mode: the principles bars would not
      hold inside a crew.
    - A study's tier ASK goes to the panel's `Confirm`, not WAIT/ASSUME/PARENT (agents only, AiHost:310). Course steps are
      not offered `ask_user` at all.
    - `RunProfile.asks` defaults to WAIT, but dispatch's fallback is ASSUME.
    - There is no per-course target (`course:<id>`): every course tool is area `COURSE`, so the STUDY preset refuses them.
    - The browser claim is taken only in `Crews.run.answer` (agents), not for a study.
    - `consult` and the advisor never call `heldFor`. `replay_library` filters with `held`. `readRefs` refuses `replay` refs.
  - Old path: `AiState.startTuning(mode, intensity, against)` (AiTuning.kt:232), `matchupBrief`, `DeckSkills.MATCHUP_STEP`,
    `TuneLauncher`. Keep it untouched.
- **h2a, done** (the rules a study inside a crew is held to, before any flag):
  - its crew's mode is barred too (checklist 7's bars: `aStudyInAFirstPrinciplesCrewKeepsItsBars`);
  - its scope targets are its own deck and its own course, `course:<id>` (`ScopeTargets.course`), never what is open.
    The course tools take no course of their own — they act on the study's course from its context — so a course tool
    "naming another course" cannot arise; a profile for another course refuses it (`aStudyCrewIsHeldToItsDeckAndItsCourse`);
  - a tier ASK follows its crew's `asks` (WAIT tray, ASSUME answered and said, PARENT the starter), never the panel's card
    (`aStudyCrewsAskFollowsItsProfile`). The panel's own study, outside a crew, is unchanged
    (`aStudyAsACrewTaskIsHeldToTheCrewsProfile`).
- **h2b, done** (`AiPrefs.studyAsCrew`, off, synced, internal, **no Settings row** until the proof re-run is green):
  - **The crew entry point**: with the switch on, on the desk, `CourseStudies.run` hands its loop to `Crews.studyTask` — a
    crew of its own (`study-<course>`) under `StudyClaims.profile` (Study's ceiling, scope `deck:X` + `course:<id>`, no budget
    of its own: a study has no spending cap, 1.1.46; asks wait), one `Roles.STUDENT` task in the `studies:local` lane. Every
    step's calls carry its `CrewRun` on both wires (`studyStep` adds it to the API loop's and the tool server's context), so
    h2a's rules apply. Off, the study starts exactly as before (8).
  - **Claims as the task's own holder** (2): the student task takes `StudyClaims.study` through the engine's spawn (refused,
    said, while another writes the deck), and the study's browser for its run (5); both let go as it ends.
    (`aStudyAsACrewHoldsItsClaimsAndTheBrowserAsOneTask`)
  - **A fix to h1**: the board read `study/<id>` and `exam/<id>` as a crew's task, found no crew and let a running study's
    claims go to the next writer. The app's own jobs now say they are alive in `jobsAlive` (`Crews.JOB_HOLDERS`).
    (`aRunningStudysClaimsAreNeverTakenAsLeaked`)
  - **The advisor is a law** (the review's note): `Advisor.offer` takes the mode and is never offered in a course study, first
    principles, Ai vs Ai, the table or a crew's agent (`Advisor.NEVER`), whatever the setting; `consult`'s brief never carries
    a held-out replay's text, whatever the ref calls it (`aConsultsBriefNeverCarriesAHeldOutReplay`).
  - **Not in h2b, so the switch stays off**: Fine Tuning's runs (self-study, principles, matchup) as a crew, and the proof
    re-run (7) on a principles script and a matchup script — **h2c**. The exam is not run inside the study's crew, so its
    BlindWork refusal (4) is unchanged.
- **h2c, done** (the proof held, so the switch has its Settings row — *Studies as crews*, on the desk, still off by default):
  - **A Fine Tuning self-study as a crew**: with `studyAsCrew` on, on the desk, a study or first-principles run (a matchup
    with it or not) begins its conversation's crew under `StudyClaims.tuneProfile` (Study's ceiling, scope `deck:X`, no
    budget), so the host holds every call to that profile as it does a crew the person started; each run holds the study's
    claims on the board (`study/tune-<session>`, one of the app's own jobs) and lets them go as it ends. Its questions come to
    the person as before (6). Teaching (the person's own interview) is never a crew; off, nothing changes (8).
    (`aSelfStudyAsACrewWritesOnlyItsOwnDeck`: another deck's playbook refused, its own kept.)
  - **The proof re-run (7)**, `StudyCrewProofTest`: one scripted model and one fixed clock (`AiState.now`, the system's
    otherwise, now stamping the playbook and the guide's proofs), a first-principles script and a matchup script, each run
    on the old path and as a crew — the guide, notes, playbook (`.json` and `.md`) and evidence files the same byte for
    byte, and the same refusals; first principles' web bar holds inside the crew. The crew's own log and the conversation's
    file are no part of what a study writes about the deck, so they are left out of the comparison.

### 14.32 The independent review of 86a52aac..46658159, fixed (2026-12-02)

The reviewing session's independent review found eight bugs and three suspicions; each is fixed with its test.
1. **The stall watch ended every crew study at ten minutes, read as success**: the whole study is now its task's one long call
   (`w.tool`), its rounds reported to the task (`CrewRun.spent`), and a task the crew failed or stopped throws with its words
   (`aStudyAsACrewRunsPastTheStallWatchAndAStopIsNeverSuccess`).
2. **The table's by-id match never matched**: a local `norm` was shadowed by `::norm` where the entries' cards were read; one
   `keyOf` now serves both sides (`aCardIsFoundByIdWhateverItsNameAtTheTable` asserts by rank, never text length).
3. **Advisor usage**: every round on the advisor's path priced, the advisor called in it or not; the advisor's reading kept
   in `Usage.advisorRead`, out of the executor's `window` (`everyRoundIsPricedAndTheAdvisorsReadingIsNotTheWindow`).
4. **`session_search` read seat conversations**: one filter, `AiSession.readableByAi` through `AiFiles.sessionsForAi`, for
   every reader on Ai's behalf (`SessionReadersLawTest`, with its law that nothing reads `files.sessions()` around it).
5. **A self-study's claims lost on Stop and a quick resend**: a holder per run (`study/tune-<session>#<run>`), released only
   by its own run (`aStoppedRunsCleanupNeverReleasesTheNextRunsClaims`).
6. **Effects' Ask ignored the profile's `asks`**: one `Crews.ask` for the host and `fx_request` alike — WAIT the tray, PARENT
   the starter, ASSUME answered no and said (`aCrewsQuestionIsAskedAsItsProfileSaysOnEveryPath`).
7. **The playbook series' attempts**: counted per print in its record, every candidate's (`PlaybookSeriesRecord.attempts`,
   `tried`, `next`), the bar split among them and "attempt N" said (`eachRunOnAPrintIsCountedAndTheNextBarSplitAmongThem`).
8. **A ruling checked through Ai's unasked script read CHECKED**: a ruling's record carries its run's cards
   (`BrainCheck.cards`), and the table reads states with the deck's prints and the Ai-script test as the brain dialog does
   (`aRulingCheckedThroughAisOwnScriptIsShown`).
- (a) **A pool cut short**: the splitter requires the document to close and caps one element at 4 MB; a cut body fails
  before anything is written (`aDocumentCutShortFailsAndOneElementIsBounded`, `aPoolCutShortIsAnErrorAndThePoolStoredIsUntouched`).
  The same commit is on `claude/pool-stream-fix` (a1cfbd9d).
- (b) **The advisor first offered mid-conversation**: offered only to a conversation the model has not yet answered in;
  one that began with it keeps it (`theAdvisorIsOfferedOnlyFromAConversationsStart`).
- (c) **`codeTask` ran its work on the main thread**: it runs on Default; a check asks for the main thread at its own call,
  and Shootout's answers are handed to it as its command-line path's were (`theAppsOwnTasksNeverRunOnTheMainThread`).
- **The review's nits** (2026-12-02): the doc comments the fixes displaced are back on their own functions (`askInTray`,
  `readActivity`; `crewParentOf`'s with it, gone). A ruling's record holds **the entry's cards** — every card its steps name,
  the other seat's included — not what the run played, which `LineReach.Reading` does not keep: a script the engine reached
  for a card the entry never names is not caught, and the comment says so. **The series' attempts count runs that reached a
  verdict only, and that is sound**: while a series plays, the dialog shows how many deals are played and nothing of their
  results, so a stop learns nothing and stopping and starting again is not optional stopping.
- **The heap after the walks** (the reviewing session: 166–168 MB live of 177 by the sixth walk, one process): each walk now
  ends by collecting the heap and keeping `dumpsys meminfo` (its total and its Objects — live Activities, ViewRootImpls)
  in the artifact's `meminfo.txt`. More than one MainActivity after a walk is a leak to chase; one is the app's own working
  set, written here as that once a run shows it.
- **Watch, then fix after kai's word: the activity leaks** (54590206's walks, run 46801911497, both devices; the reviewing
  session's reading): after each walk's `finish()` and two collections the live MainActivity count rises by one a walk
  (tablet 1→5, phone 1→5), Views by about six, TOTAL PSS from 228 MB to 459–493 MB. Every finished activity stays reachable,
  so the 166 MB heap is mostly retained activities and their trees. **Pre-existing**: the same growth showed on a1cfbd9d,
  which has none of W or O. The likely path, unproven: MainActivity has no `onDestroy`, its `NeueHolders` come from
  `rememberHolders(deps)` with `deps` holding the activity (`fileAccess = this`, `AndroidAppUpdater(this, …)`), and the
  holders' forty-odd `Background.scope(…)` scopes (sync's timer, Ai's, the crews', schedules', Effects', Duels' …) are never
  cancelled — a coroutine waiting in a `delay` keeps the holders, `deps` and the activity reachable. Exposure is limited
  (`configChanges` covers rotation and the rest; from Android 12 Back moves a root task back rather than finishing it), but
  "Don't keep activities", the system reclaiming the activity alone, and Back on Android 11 and below each leak a whole
  holders set, card pool included. **kai's decision (2026-12-02, relayed): not in neue-v1.2.11 / v1.4.88 — the next APK
  patch, its own release.** Its own change: first a heap dump after the walks
  (`Debug.dumpHprofData` in the last walk's `@After`, read with shark-cli) to confirm the path; then on Android the holders
  kept in the Application and handed to each activity, the activity reached through a current-activity reference cleared in
  `onDestroy` and never captured in `deps` (as the desktop's `NeueEffects` outlives its windows) — or every holder scope
  cancelled in `onDestroy` when `isFinishing`; the test is the walk's meminfo, Activities ≤ 1 after every walk. Each
  `onCreate` also chains another default uncaught-exception handler: harmless, but installed once in the Application then.

### 14.33 The second independent review (46658159..1cab99a6), fixed (2026-12-02)

No blocker; one fix before the release and four nits, each with its test.
- **The series' bar now holds 5 %**: attempt k on a print clears α/(k(k+1)) — ½, ⅙, ¹⁄₁₂ … of 5 %, summing below the whole
  however many attempts there are (`PlayerSeries.spend`, `everyAttemptsBarTogetherStaysWithinFivePercent`); α/k summed to
  α·H_N, 10 % at four tries. The plan's words say what it is. The first attempt's bar is 2.5 % now.
  - **`TrainGate`: kai's decision (2026-12-02, relayed by the reviewing session), tightened in this release.** The Mapper
    training's network gate spends the same α/(k(k+1)), k counting attempts since the last promotion, through the one
    function both gates read (`TrainGate.spend`, `TrainGate.percent`; `PlayerSeries` calls them). Future promotions get
    harder; nothing stored changes shape (a ladder with attempts counted gives the new bar for its next:
    `theGateSpendsOneFivePercentOverEveryAttempt`). The gate's words say its bar as a percentage.
- **A matchup named for a card the other seat showed** is read by name, whatever key the cards take
  (`aMatchupNamedForACardTheyShowedCountsByIdToo`).
- **`recall`'s open conversation** goes through `readableByAi` too (`aSeatsConversationOpenInThePanelIsNotRecalled`).
- **A prior's first run** writes a record with no lines' verdict; the dialog shows nothing of it (`PlaybookSeriesRecord.hasVerdict`).
- **The compaction summary** is priced when the conversation's rounds are (an advisor's), never alone in one counted in tokens.
- `brainRead`'s comment says it is called from a worker too, and why that is safe.

### 14.34 The activity leak, found and fixed — its own release, after neue-v1.2.11 / v1.4.88 (2026-12-02, `claude/activity-leak`)

- **The proof** (heap dumps after the six emulator walks, both devices, read with shark-cli 2.14): five application leaks on
  each, **one root for all**: `GC Root: System class` → `java.lang.Thread.defaultUncaughtExceptionHandler` (static) →
  `MainActivity$$ExternalSyntheticLambda13` (`f$0` the activity, `f$1` the handler it replaced) → `MainActivity`
  (`mDestroyed = true`) → the previous handler → the activity before it → … Each `onCreate` installed a crash handler that
  captured its activity and chained the last one: every activity ever made stayed alive, about 85 MB on the tablet. The
  holders' scopes appeared in no trace.
- **The fix**: the crash handler is installed once, in `MasterToolApplication`, capturing only the file (`CRASH_FILE`); the
  crash screen reads it as before. MainActivity's `onDestroy` lets go of what the app's static seams keep of it —
  `Platform.detach` (its picker, scanner, camera, permission, date picker, work and answer, each a closure over it) and
  `SyncPlatform.detach` (its folder picker), each only if still that activity's — and ends its own scope of asks.
- **The test**: the walk's `@After` asserts at most one live Activity after every walk, on both devices, and dumps the heap
  beside the report only when that fails. Nothing stored changes; Back, intents and deck files are untouched.
- **The test caught more** (the dump it left, `leak-neueOpensOntoTheTabletsDeck.hprof`): with the handler gone, two roots were
  still there. **A**: the snapshot system's `applyObservers` → a `snapshotFlow` collector in `AiState` (on its app-lifetime
  `Background.scope`) → `AiState.h` → that activity's `NeueHolders` → `deps.fileAccess` (the activity itself) and
  `NeueHolders.focus` (its window's `FocusOwner`, so its `AndroidComposeView`). Every activity made its own set of holders, and
  each set's app-lifetime work kept its activity. **B**: `LateTap`'s static double-tap → a `CardPointer` closure →
  `NeueState.feel` → the window.
- **The structural fix** (the reviewer's choice): **one set of holders a process**, owned by `MasterToolApplication` — made
  lazily on the main thread at the first activity's `onCreate` (`makeHolders`, which `rememberHolders` now calls on the desk,
  unchanged there) on an Application scope (`Background.scope` on Compose's `AndroidUiDispatcher.Main`, so a frame can still be
  waited for, as on the composition's scope before) — and handed to every activity after. What the holders do through an
  activity goes through the one on screen now, weakly (`MasterToolApplication.current`, set in `onCreate`, cleared in
  `onDestroy`): `CurrentFileAccess` (pickers, share sheet; a deck file from the intent is still the first answer) and
  `CurrentUpdater` (the installer). `onDestroy` calls `NeueHolders.windowGone()` (focus, haptics, the takeover's layer) unless
  a newer activity is already on screen, and `LateTap.clear()` — never a tap surface's own clear as it leaves: the viewer a
  phone's first tap opens hands the second back after the card's surface has gone (1.1.18), and `aPhoneHeldUpright` failed
  on it. `NeueEffects`' one-shot starts run once a set of holders (`started`), the art library's start and
  stop with each window. The desk is untouched: one window tree, `rememberHolders` as before.
- **The crash screen asks for nothing** (the reviewer): the holders are made inside the composition's branch past the crash
  screen, never in `onCreate`, so a crash in making them still shows its report; `theCrashScreenStandsWithoutTheApp` holds it
  (`MasterToolApplication.asked` unchanged while it stands).
- **What `NeueEffects` runs per composition now runs again on the same holders for each activity**: `backups.onOpen()`,
  `offerStart()`, `courses.reopen()` (which on Android never runs a study: no browser) and `crews.schedules.start()`
  (desk-only) were each already idempotent or desk-only. **A new per-composition effect there must be idempotent too**, or
  go inside the `started` guard.
- **A recreated activity carries on where you were** (the builder and its open deck are the process's); a walk about a
  launch (`neueOpensOntoTheTabletsDeck`) takes a cold start first (`dropHoldersForTest`, refused while an activity lives),
  since the walks share one process.
- **The independent review's fixes** (638f90d9..c44f71e4):
  - **Ai's work outlives its screen.** `Platform.detach` had let go of what starts and stops Ai's foreground service, though
    Ai's work runs on its own scope: an answer running as the activity ended left the service and its wake lock on and never
    said "Ai answered". Both are now the Application's (`aiWork`, `aiAnswer`), never detached; only asking for the
    notification permission goes through the activity on screen. `aisWorkOutlivesItsScreen` holds it.
  - **One art ticker.** `ArtLibrary.start()` scans and ticks once a library; a later start only makes sure the sweep runs,
    and `stop()` halts the sweep only when no window holds it (an ending activity's late `onDispose` no longer stops the
    newer one's). `ArtLibraryStartTest`.
  - **No ask outlives its activity**: `onDestroy` completes every pending picker, permission, photo, scan and date ask, whose
    waiters now sit on the app's scope.
  - `windowGone()` also clears the search's and text fields' focus, the open menu and the anchored layer; the updater holds
    the application's context (its intents are all new tasks), and `CurrentUpdater` is gone.
- **Its test** (`aSecondScreenIsTheSameAppAndTakesItsDeckFile`): a second MainActivity, started by a deck file's intent, gets
  the very same `NeueHolders` and `AiState` (so one collector) and opens that deck; the `@After` check holds after it too.
