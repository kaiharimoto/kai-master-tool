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
- a study that does not hold Android's foreground service.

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
| `AiWorkService` holds the foreground only for the panel and the fact-check. | A study on Android dies with the screen off. | O.2: held while any task runs. |
| Spending is counted (`Course.spent`, `AiState.spent`, `Prices`) but bounds nothing except the match's 500k tokens. | Runaway cost. | O.1: a hard pool per crew, carved for each child. |
| Tiers per person, and a ceiling per connection. | No per-run limits ("this study may write this deck only"). | O.2: `RunProfile`, narrowing only. |
| `ask` / `ask(Question)` suspend the one run and open the panel. | Several agents with questions. | O.2: the Questions tray. |
| One MCP server per app instance with one token; `ownMcp` per piece of work. | — | Kept: per task, its own port and token. |
| Android has no command-line apps and no MCP server (`startMcp` returns null). | — | Said: on a phone, tasks run on API connections only. |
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
| At once, per connection | API 4, a plan's command-line app 1, a phone 2 | The person, per connection (`AiConnection.parallel`, device-only): a plan's limits are unknown and low. |
| Budget | A pool per crew in dollars (`Prices`) and tokens, debited from each `AgentEvent.Round`. A child's budget is carved from its parent's remainder, so spawning never makes money. At 80 % of the pool the crew raises one Ask. | The profile; the Ask. |
| Wall clock | Per profile (self-study default 3 h) | The profile. |
| Steps | The role's `maxSteps` | Lowered by the spawn only. |
| Stalls | No log entry in 10 minutes, or the same tool call with the same input three times running → `FAILED("stalled")` | — |
| Consults | 5 per task | The profile. |

A refusal is a tool result the asking agent reads ("budget: $0.40 left of the crew's $5; this role needs about $0.60"),
never a silent drop.

**Plan subscriptions** report cost as dollars-equivalent where the command-line app gives `total_cost_usd`, otherwise as
rounds. The pool for a plan connection is in rounds and wall clock. A plan's rate limit puts the whole connection's queue
in WAITING_RETRY (`StudyRetry`), so every task waits together instead of each failing in turn.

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
  and for the crew; the Questions tray; the crew's writes. It docks beside every page like Ai's panel, and on a phone it
  is a sheet.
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

**On Android** there are no command-line apps or MCP server: tasks run on API connections, at most 2 at once, holding
`AiWorkService`.

### 7.2 Parallel tool calls in one round

Today `AgentLoop` runs a round's tool calls one by one. From O.1:
- READ-tier calls in one round run at once (up to 4);
- WRITE and above still run in order, in the order the model asked;
- all results go back in one user turn, as the API expects.

### 7.3 Routes

`AiPrefs.routes` (synced, described in `AiSettings`) maps a role to a connection, model and effort. Settings shows it as a
table, with presets:

| Preset | Root | Workers | Scouts | Advisor |
|---|---|---|---|---|
| Balanced (default) | the panel's connection | Sonnet 5.5, medium | Haiku 5.5, low | Opus 5.5 |
| Best | Opus 5.5, high | Opus 5.5, medium | Sonnet 5.5, low | Fable 5.2 |
| Plan only | the plan's Claude Code | the same, 1 at once | the same | the same, app's consult |
| Cheapest | Sonnet 5.5 | Haiku 5.5 | Haiku 5.5 | Sonnet 5.5 |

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

---

## 8. Autonomy, permission and safety

### 8.1 The run's profile

```
RunProfile(
  name,
  tiers: { read, write, outward, destructive } → Allow | Ask | Off,   // never above the person's tiers or the ceiling
  scope: decks, webs, worlds, pages,      // what it may touch ("deck:labrynth", "web:regional", "world:*")
  engine: { writeEffects: Off | Ask | Allow, effectsBudget },          // §9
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
  - *Free hand*: kai's "anything not destructive" — every page, write and outward Allow, effects Allow within budget,
    destructive Ask;
  - *Overnight*: as Free hand, asks `assume`, resume on, destructive Off.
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
| Money | kai's own | The hard pool, and the Ask at 80 %. |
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
- Schedules live in `<data>/ai/schedules.json` (synced, so they show on every device). They run on one device only:
  the desk by default, chosen in Settings, so two devices never both run one.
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
- **Android.** `AiWorkService` holds the foreground while any task runs, with the crew's line as its notification.
  Android may still kill it, and that is a STOPPED, resumed by the same rule.
- **Sync.** Finished crews' logs, schedules and roles sync; running tasks and their scratch folders never do.
  - `ai/crews/` is merged as a union of entries.
  - `ai/crews/*/<task>/` scratch is device-only (`InboundPath.aiPrivate` grows it).
- **Backups.** Crews and schedules ride in `ai/`, scratch is left out.
- **Stored data outlives versions.**
  - The log, profiles, schedules and roles are versioned objects, read forgivingly, with `OldDataTest` cases in the
    release that writes each.
  - `MODE_AGENT` sessions open read-only in older builds as unknown modes, which `AiModes` already allows.

---

## 11. Watching and measuring it

- **The traces** gain a crew id and task id. Each task is a `RunTrace`, so the context panel's costs and the diagnostics
  bundle include crews without words.
- **The Crew panel's summary**: tasks, states, spend by role and route, cache hit rate, consults, and claims waited on.
- **Is it better?**
  - Parallel fan-out is measured on Test scores' sets: the optimization set with a crew against one loop, at the same
    budget, pass@1 and cost.
  - Advisors are measured the same way: Sonnet 5.5 with an Opus 5.5 advisor against Opus 5.5 alone.
  - Self-study is measured by W's measures (the exam, checked share, series).
  - A route or preset becomes the default only on those numbers.

---

## 12. Ported onto it

Each existing piece of unattended work becomes a role, so there is one mechanism:

| Today | Becomes | Gains |
|---|---|---|
| `delegate` | spawns one `scout` and waits | runs on a plan's command-line app; parallel |
| The fact-check | a `fact-check` task after an answer | the same, and its budget counts |
| `studyStep` (course study, exam) | `study-step` / `exam-position` tasks in a crew per course | stored sessions, resume after a kill, Android's foreground, claims instead of "never together" |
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
| O2 | A second store of task statuses drifts from the log, and a crew held only in memory dies with Android. | States are a fold; parts are durable; resume is replay (§4.1, §10). |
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
| O15 | An unattended crew stuck forever on an Ask. | `asks: assume` for Overnight; the tray; the wall clock (§5.4, §8.3). |

---

## 14. The releases

O and W interleave: O.1 comes first because W's checks, Sleep and critic run on it.

| Release | Builds | Measured by |
|---|---|---|
| **O.1 Crews** | `core/ai/crew`: `AgentRole`, `Task`, `Crew`, `CrewEntry`, `CrewFold`. `CrewSupervisor` with the queue, at-once limits, depth, count, the hard pool, the watchdog. `agent_spawn`/`wait`/`send`/`inbox`/`status`/`cancel`/`roles` for **look-only scouts** on every backend (`ownMcp` per task on a plan). READ calls in parallel in one round. The Crew panel. `delegate` and the fact-check ported (now on plans too). | The optimization set: a crew against one loop, at the same budget. |
| **O.2 Profiles and the person** | `RunProfile` and its start dialog with presets, the Questions tray, `asks`, resume after a kill, `AiWorkService` for tasks, `studyStep` and exams ported, `schedule_run`. Self-study as a crew. | A study killed mid-part resumes and ends the same as one not killed (a test on a scripted model). |
| **O.3 Advisors and routes** | `consult` on both wires, `AiPrefs.routes` and presets, per-connection concurrency and retry, batches, task budgets. | Sonnet + Opus advisor against Opus alone on Test scores; cost per completed task. |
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

## 15. Open questions for kai

1. **Free hand's money.** What should a self-study's default budget be per run, and is the 80 % Ask the right check, or
   would you rather it stop at the budget without asking?
2. **Effects without your click** (§9): on in *Free hand* and *Overnight*, off in *Study this deck*, always within
   `effectsBudget`. Right?
3. **Fable 5.2 as an advisor** costs twice Opus 5.5. Should it be in the default *Best* preset, or offered only?
4. **Which device runs schedules** (§8.4): the desk by default. Or the device you start it from?
