# The operator and Ai: red team, and the design for a loop between them

kai, 2026-12-07: "Claude uses our MCP to run and control the entire app, as well as screenshots for visual debugging and UI
design. For managing Ai, Claude should be able to also let Ai message Claude back autonomously for a positive feedback loop
and proper turns between them. Run a red team report on changes we can implement to make this connection as robust, useful,
and engineered as possible for the best future forward result. The goal is autonomous self-improvement."

**Scope.** "Claude" is Claude working for kai from outside the app, through the operator (`docs/phases/K.md`). "Ai" is the
app's assistant, with its crews, campaigns and studies.

**Method.** There were four passes:
- Robustness, by a reviewer who had not seen any design.
- Safety and the loop's logic, by a second, separate reviewer who had not seen it either.
- Usefulness and engineering, from the operator's own week of use (`docs/IMPROVEMENTS.md` #1–#23) and from the code.

Every finding below was checked against the code at `618733cc` before it was written down. Line numbers are as of that
commit. Harm × likelihood is given as H/M/L for each.

**The short answer.**
1. The connection has a working laundering path **today**. Claude's crew briefs, and Ai's own briefs to its agents, are
   stored as the person's words. The person's words prove a number as CHECKED. Any Ai → Claude channel must not be built
   until that is closed (S1).
2. The loop cannot run unattended today. Four reasons:
   - A second `desk_crew start` silently cancels the crew already running.
   - A crew that a restart killed cannot be brought back by the operator.
   - A crew waiting on a question waits forever.
   - Claude has nothing to wait on, so it polls.
3. The two-way channel is buildable without any outward credential, as a long poll on the operator's own door. Its safety
   cannot rest on Claude's judgment. It rests on four things held in code:
   - every message comes in a code-stamped envelope;
   - its taint is carried through;
   - a target lock: no operator exception on what an Ai message is about;
   - a governor on hops and rate.

---

## 1. Robustness

| # | Finding | H×L | Evidence | Change |
|---|---|---|---|---|
| R1 | **A crew start cancels the crew already running**, and so do kai's New chat and opening another conversation. `desk_crew start` checks only `ai.running` (the panel answering), not agents at work. | H×H | `OperatorOperate.kt:115` guards `ai.running` only. `AiState.startCrew` (669) calls `newChat()` (735), which calls `stop()` (715), which calls `crews.stop(session?.id)`. `open()` (855) does the same. | `start` is refused while any crew has an active task (the check `OperatorUnattended.busy()` already makes). `newChat`/`open` leave a profiled crew running: its conversation keeps running and the panel shows it in the tray. |
| R2 | **A crew killed by a restart or an update cannot be resumed through the operator.** Engines are rebuilt only when a person opens the conversation. | H×H in 24/7 use | `Crews.resume` (`Crews.kt:211`) needs `engines[conversation]`, else "That crew is not open". `restore` is reached only from `AiState.open()` (862). The Overnight preset's `resume = true` fires only inside `restore`. | At launch, restore every crew whose newest log has a profile, did not end, and was started within the budget's window. Add `desk_crew open`. A root interrupted mid-answer is cued again by the governor (G1). |
| R3 | **Long calls through the tunnel time out at Cloudflare while the app keeps going, and a retry runs them twice.** There is no deadline and no client-side id, and `nextCall++` is not atomic across the 8 threads. | H×M | `OperatorServer.kt:139` uses `runBlocking { core.handle }`. `McpServerCore.kt:100` builds `"mcp-${nextCall++}"`. `desk_update confirm` waits up to 30 min and then downloads (`OperatorUnattended.kt:88–98`). Cloudflare's proxy answers 524 after about 100 s (its documented default, not measured on kai's plan). | Every call that can outlast **50 s** becomes a *job*: it returns at once with a job id, and `desk_wait`/`desk_job` report its end (S4). Update and restart hold a process-wide mutex. Operate calls accept `request_id`: the same id within 24 h returns the first answer and does not run again. The call id becomes an `AtomicLong`. |
| R4 | **A hung UI thread pins every operate thread, and after eight, the reads Claude needs to see the hang.** | H×M | Each operate tool does `withContext(Dispatchers.Main)` with no timeout (`OperatorOperate.kt:62, 87, 113, 136, 170`; `WindowGrab.kt:41`). Throttle slots (8 per address) are released only on return. The pool is a fixed 8. | `Main` with a 20 s timeout ("the app's UI thread did not answer in 20 s"). Reads get their own pool of 4, so `desk_status`, `desk_crashes` and `desk_log` always answer. |
| R5 | **A crew waiting on the person waits for ever once Claude is gone.** Parked time is "not working time", and the watchdog treats it as alive. `desk_crew start` defaults to LOOK_ONLY, which asks. | M×M | `CrewEngine.kt:552–557` and `666–669`. `OperatorOperate.kt:109`. | A tray question under a profile carries a deadline (default 30 min under an operator start). At the deadline it takes its default (no / Hold) and logs a crew end, said in the inbox (S4). |
| R6 | **`desk_crew` reports success for things that did not happen.** `start` with no panel connection replies "…in conversation null". `stop` answers yes to any string. `resume` and the swarm's `reverse` read Compose state off Main. | M×M | `AiState.kt:672` (`?: return`), `OperatorOperate.kt:118, 121–124, 130, 150`. `Crews.stop` is a no-op for an unknown id (`Crews.kt:592`). | `startCrew` returns its id or why not. `stop` says "no such crew". `resume`/`reverse` run on Main. |
| R7 | **An update or restart cuts work started after its busy check.** | M×M | `settle()` comes before minutes of downloads (`OperatorUnattended.kt:88–99`). `handOff` calls `exitProcess(0)` after 1.5 s with no second check (`DeskLaunch.jvm.kt:56–58`). | Check `busy()` again just before `install`/`restart`. Refuse if anything new runs, unless `force`. |
| R8 | **`exitProcess` skips the app's own close.** Debounced saves (autosave, session saves, sync's push) may be lost. | M×L (unverified) | `DeskLaunch.jvm.kt:58` runs only the JVM's shutdown hooks. | Quit through the window's close path (the same flush), then hand off. |
| R9 | **Two instances on one data folder.** The keeper's process-name check and the restart script can race. The second instance's operator fails to bind and never retries. | M×L | There is no app lock beyond `swarm/desk.lock`. `OperatorLife.kt:275` gives up on "port in use". | `<data>/neue.lock` (`FileLock`) at launch, and a second instance exits. The server's bind retries with the tunnel's backoff. |
| R10 | **A good update can be rolled back** because `alive.json` waits for the server, the keys file and `neue.ready`. | M×L (unverified) | `OperatorLife.kt:272`, `OperatorCenter.kt:296–299`, `ALIVE_SECONDS` = 120. | Write `alive.json` when the process starts, apart from whether the server is up. Write a second stamp when the server is up, and report both in `desk_status`. |
| R11 | **Pages shift under the reader.** `desk_log`, `desk_runs` and `desk_status` are regenerated each call, and pages index characters into them. | L×H | `OperatorHost.kt:64`; `log()` defaults to `tail 200` (161). | `desk_log` pages by line number (an anchor that stays put). A regenerated read says so in its footer and pages by entry. |
| R12 | **`desk_ai_tool` results are cut in the middle, silently.** This is #17's failure on the operator's own wire. | M×M | `OperatorOperate.kt:82` returns `r.content` whole, and `McpServerCore.kt:106` applies `Compaction.cut` (head and tail kept). | Page `desk_ai_tool` results with `OperatorPaging` (the result kept 10 min by request id, `offset` continues). A read that was paged and not finished never counts as read for a write (S3). |
| R13 | **The tunnel's health is known only from the process exiting.** A `cloudflared` that lost its connections still shows "Connected". | L×M | `OperatorLife.heard` and `TunnelHolder.heard` only ever set Connected (`OperatorLife.kt:322–328`). | Clear `connected` on cloudflared's "Unregistered" and "Connection terminated" lines. With the door on and no knock for 30 min, run `OperatorProbe` and log what it finds. |
| R14 | **Turning the server off from inside a call resets its own reply.** | L×L | `OperatorOperate.kt:96–97` stops the server from inside the request. | Post the `apply()` a second later, as `handOff` does. |
| R15 | **Either side can die and the other does not notice.** The app has no record of Claude's last contact or of what Claude was waiting for. Claude learns of the app's death only on its next poll (A7). | H×M | There is no heartbeat in either direction. `alive.json` is written once a launch. | The inbox (S4) records every client's last call and its cursor. A missed check-in (G3) is a note at opening and a line in the digest. On Claude's side, a scheduled session reads `desk_inbox` first, and a gap since the last digest is the first thing it says. |

**Sound** (from the robustness pass, re-read):
- The MCP server is stateless: there is no session id, so a restart loses no protocol state.
- A correct token passes even while its address is locked out, so Anthropic's shared egress cannot lock Claude out.
- `TunnelHolder`'s generation guard and backoff are correct and tested.
- The operator log rolls at 2 MB.
- Secrets are scrubbed before paging.
- `desk_update`'s preview, `confirm`, `force` on a schema change, kept installer and three-crash rollback are all in place.

---

## 2. Usefulness: what Claude cannot do or see today

| # | Gap | Harm to the loop | Evidence | Change |
|---|---|---|---|---|
| U1 | **Claude cannot wait.** There is no event, no long poll and no job id. The overnight runs were watched by hourly polling, and crews ended early unseen (#1, #11, #12). | H | `OperatorTools.all` (`OperatorTools.kt`) has reads and operations only. | The inbox: app events in code, `desk_inbox` (cursor), and `desk_wait` (a long poll). S4. |
| U2 | **There is no conversation with Ai.** `desk_ai_tool` runs one tool as kai, and `desk_crew start` sends one brief and nothing after. Claude cannot ask Ai and hear its answer. | H | `OperatorOperate.kt:73–83, 105–119`. | `desk_ai_say` and turns (S6). |
| U3 | **An operator write is judged against the newest crew's conversation** (#20, #23). | H | `AiMemoryTools.kt:69` (`said` falls back to `ai.session?.turns`), the same in `AiHost.kt:368`, `AiDeckTools.kt:680` and `AiShootout.kt:284`. An `OperatorRun` carries no evidence. | The operator's evidence scope (S1). |
| U4 | **Reads cost too much.** `desk_runs` with an id prints every task's brief (300) and report (600), and the list form gives every crew. A crew's state takes about 4–6 k characters and a second read for traces (#9). | M | `OperatorHost.crewInFull`, `runs`. | `desk_runs brief:true`: one line a task (S2). |
| U5 | **The guide takes many calls and can be rewritten from a cut read** (#10, #17). | H (content lost) | `reader_guide read_chapter` returns the chapter's whole JSON (`BookWriter.kt:108`), cut by `Compaction.cut` past 16 k. `write_chapter` replaces whole. | `desk_guide` (outline, or a chapter as plain text, paged). `read_chapter` pages by section. `write_chapter` over a written chapter needs the chapter's stamp, which is given only on a read's last page. `replace_block`. S3. |
| U6 | **Pictures are only the window as it is now.** There is no page, theme, size or dialog, no before and after, no crop to an element. | M | `OperatorHost.screenshot` (186). | `desk_screenshot` gains `crop` (a node's bounds from U7), `max_width`, and `compare_to` (a picture kept by id, the difference returned as boxes and a picture). A page or theme is set first with `desk_action`/`desk_set_prefs`, then put back. Rendering offscreen in the live app is **not** proposed: two trees over one `NeueHolders` fight over drop targets and zen's slots (CLAUDE.md, `WindowHandover`). Sizes and other pages stay the studio's (`tools/shoot.sh`, in CI). |
| U7 | **What is on screen is not readable as structure.** Every cursor label is a screen-reader name (I.3), but no tool reads the semantics tree. | M | `ScreenReaderTest` reads it in tests only. | `desk_tree`: the window's merged semantics nodes, each with its label, role, state, bounds and whether it can be pressed, filtered by `under`/`label`, at most 400 a page. Read-only. Reaching the window's semantics owner from outside a test is **unverified**: a probe comes first in S7. |
| U8 | **Nothing can be pressed or typed that is not a `DeskAction`.** | M | `desk_action` only. | `desk_press {label | node}` and `desk_keys`. **Needs kai's word on its limits** (§6, K3). Pressing by label reaches Settings' own operator switches, which `OperatorPatch` exists to refuse. |
| U9 | **Results are words only.** Claude parses prose to learn an id, a state or a count. | M | `McpServerCore.kt:106–119` emits one text block and `isError`. | MCP `structuredContent` beside the text for `desk_status`, `desk_runs`, `desk_inbox`, `desk_wait`, `desk_crew` and `desk_job`. The text stays for any client that ignores it. |
| U10 | **No digest.** "What happened overnight" is assembled from five reads (A7). | M | — | `desk_digest` (G4): what ran, ended, was refused, was learned, spent; computed from the logs, never written by a model. |

**Tokens per useful fact.** For an unattended loop the costs are:
- reads that answer "is anything wrong?" (U1, U4, U10);
- re-reads after a page shifted (R11);
- writes made again because a check was flaky (U3).

With S1–S4 built, a quiet night costs one `desk_wait` per 50 s while a session is open, or one `desk_inbox` per scheduled
check-in. Either answers "nothing new" in under 200 characters. Today a check-in is about 15 k characters over four reads.

---

## 3. Safety and the loop's logic

### 3a. Holes that exist today

| # | Finding | H×L | Evidence | Change, and the test that holds it |
|---|---|---|---|---|
| X1 | **Claude's crew brief is the person's words, and the person's words prove a number as CHECKED.** #23's workaround ("a crew whose brief quotes the numbers") was this hole, used. The same words reach `reflect` (into USER.md and MEMORY.md), `Compaction`'s "Person:", and "what the person last said". | H×H | `startCrew` → `send()` → `ChatTurn.user` (`AiState.kt:669–681, 587`). `personWords` takes every `Part.Text` of a user turn (`Chat.kt:166`). `Evidence.sources` makes them `PERSON` (`Evidence.kt:172–173`). PERSON is neither quoted nor re-read, so it is CHECKED (`Evidence.kt:234`). `reflect`: `AiTuning.kt:546`. | `ChatTurn.by` (defaulted, never written empty), set to `operator:claude`. Claude's words are also led by `OperatorWords.LEAD`, so the model and an older build see who spoke. `personWords` is empty for such a turn. A slash command in an operator brief is refused. Tests: a number only in an operator brief is refused. An old turn with no `by` is the person's (`OldDataTest`). A led text in an old build's turn is not the person's. **S1.** |
| X2 | **An agent's brief, written by Ai, is the person's words to that agent**, so Ai's own words prove numbers to its children. Taint does not pass from a root to the agents it spawns or messages. | H×M | `Crews.kt:740`: `listOf(ChatTurn.user(w.brief))`, and `heard.addAll(start)` makes it the agent's evidence. Taint is recorded only for `CrewRun` tasks (`AiHost.kt:209`), never for the root. `agent_send`/`inherit` skip ROOT (`AiCrewTools.kt:77`). | The brief is `ChatTurn(by = "agent:<parent>")` (S1). The root is a task in `CrewReviews.taints`, tainted by its own outward reads and by every report it waits on. `spawn` and `agent_send` copy the sender's taint to the receiver (S5, before any message leaves a crew). Test: root reads the web → spawns → the child's write waits for Keep. |
| X3 | **An operator write is proved by whatever the panel has open**: a crew's brief, another deck's numbers, the person's words about something else. | H×H | U3. | The operator's evidence scope: only the `desk_ai_tool` results Claude made under that scope, kept 6 h. Never `ai.session`, and never PERSON. Tests: a number in the panel's open session is refused for the operator. `hand_odds` through `desk_ai_tool` then a write in the same scope is proved. Another scope's results prove nothing. **S1.** |
| X4 | **`desk_set_prefs` can widen Ai** (A5): every tier to Allow, Heavy Swarm on, code proofs on, the fact-check off. | H×M | `OperatorReach.REFUSED_*` (`OperatorReach.kt:20–29`) names only `world`, `mapperTrain`, `ai.connections`, `ai.courseBrowser` and sync's addresses. | `OperatorReach.ONLY_STRICTER`: the operator may move these only toward safety. That means tiers stricter, `heavySwarm` off, `codeProofs` off, `factCheck` on, a crew budget down. Test: a widening patch is refused and the narrowing one applied. This narrows the operator, so it needs no widening word. It does change K.2's "everything as me" for settings, and kai should hear that (§6, K6). **S1.** |
| X5 | **The output of a script proves a number.** A World run of `print("96.0%")` vouches as a deck tool. | M×M | `Evidence.DECK_TOOLS` holds `world_run` and `world_tool`, and only `code_run` is filtered unless admitted (`Evidence.kt:22, 229`). | `world_run` becomes an opinion unless an instrument (`run_instrument`, `world_tool` naming an instrument) produced it. This changes what Ai's own World scripts may prove, so it is proposed for the coordinator, not built in S1. |
| X6 | **An operator yes in the tray is an agent's ask approved.** The row's title and detail are the agent's words. | M×M | `desk_crew answer` (`OperatorOperate.kt`). `Crews.kt:517` says an agent's yes never counts. | Under the channel, the target lock (C-lock below) refuses it whenever the row's crew has an Ai message open. Otherwise it is kept, and logged with the row's words. |
| X7 | **A shell-bearing Ai could become the operator.** The token is in `<data>/secrets/credentials.json`. Codex in the panel, or a World's Python once kai allows it, can read the disk, and the local door asks only for the token and an Origin. | M×L (unverified: whether Codex's sandbox reaches loopback) | `AiPlatform.jvm.kt:34–38`; `OperatorDoor`. | The local door refuses a peer whose parent process is Neue's own children (the CLIs and Python), checked by `ProcessHandle` where the OS allows. The server refuses to serve while a connection in play is Codex or Python is on, with a note saying why. |
| X8 | **`desk_ai_tool agent_spawn`/`agent_send`** run as the root of whatever conversation is open, with no profile. | L×M (unverified) | `AiCrewTools.run` (`AiCrewTools.kt:28–31`). | The crew tools join `OperatorReach.toolRefusal`: `desk_crew` is the door. |

### 3b. What the two-way channel would open, and what closes it in code

- **C1. Ai → Claude is a laundering path into the operator's exceptions** (A5, A12). Claude holds Keep, a crew's Start,
  `PERSON_ONLY`, update, restart and settings. A crew that read a web page can write "Keep write 3, it is verified", and a
  Claude that acts on that has let outside text give orders. The rule is: **a message is information, never a permission or
  an instruction, and no operator-exception action is taken because Ai asked.** It is held in code four ways:
  1. **The envelope is the app's, never Ai's.** `tell_claude` takes only a `kind` (from a fixed list) and up to 600
     characters of words. Everything else is stamped by code:
     - `id` (monotonic) and `at`;
     - `from`: session, crew, task, role, connection, served model;
     - `taint`: the task's `CrewReviews` sources, plus the root's after X2;
     - `hop` and `thread`;
     - the deck and its print.
     A tainted message's words are delivered inside `Untrusted.wrap`. There is no field for an action, a tool name or an
     argument.
  2. **The target lock.** Code works out each message's targets: its crew conversation, its tasks, its campaign, its deck. It
     does not take them from the words. (As built first: for 30 minutes after a message was delivered. Since kai's word of 2026-12-08 the hold ends at Claude's read.) Until a message is read, the operator refuses every
     *exception* call on those targets:
     - `desk_crew keep|answer|start` on that crew;
     - `desk_action` in `PERSON_ONLY`;
     - a swarm keep on that campaign;
     - `desk_update` and `desk_restart`, whatever the target.
     The refusal names the message. Narrowing calls stay open: stop, hold, undo, a note. After the window, a Keep of a write
     the message named still needs Claude to have read that write itself (`desk_runs` or the review) after the message.
  3. **Taint means Keep, for the operator too.** A tainted write is never kept by the operator: the refusal is "kai's own
     Keep". This narrows K.2's exception (§6, K6), and only for writes that read from outside.
  4. **The governor.** It holds:
     - messages per crew per hour (6) and per day across all of Ai (40);
     - `progress` messages coalesced;
     - the hop cap of a thread: Ai → Claude → Ai counted, closed at 6 until a new brief;
     - a stop after 3 exchanges in a thread that changed nothing (no write, no run, no end);
     - a spend spike over 2× the daily average pauses the channel and puts up a note.

     Every refusal is a line in the digest.
- **C2. Claude → Ai must never become the person's words.** The obvious build, `submit`/`send` or a queued result, lands in
  `personWords`. The channel instead:
  - writes `ChatTurn(by = OperatorWords.BY)`, led by `OperatorWords.LEAD` (S1);
  - never goes through `AiQueue.submit`, `send` or `Part.ToolResult.queued`;
  - never puts its turns under `OperatorRun`, so a tool Ai calls in answer to Claude takes the person's tiers and
    ask-first as any of Ai's do, never "as kai".

  `OperatorLawTest` gains the check that `neue/operator/` never calls `submit(`/`send(`/`sendDuel(`.
- **C3. Ping-pong** (A6). Two models answering each other for ever is the governor's hop cap and no-change stop. Both
  sides are charged to the day's budget.
- **C4. Wake storms.** Outside text can make Ai send "urgent". A message's words never escalate. Only its `kind` and taint
  are read, the rate limits hold, and the digest coalesces.

- **C5. A report read by pull holds nothing: a known, accepted property** (2026-12-08, the lead's decision). The target
  lock bounds what Ai *sends*: a message of Ai's in the inbox holds Claude's acting calls until it is read (kai, 2026-12-08: no wait after the read)
  (`OperatorLock`). The same words read by Claude's own pull — a crew's report through `desk_runs`, a task's transcript
  through `desk_read` — come wrapped in their envelope (`Untrusted.wrap`) and hold nothing. Accepted, because:
  - a pull is Claude's choice of what to read and when, never Ai's timing; the lock exists against a message arriving
    unbidden and steering the next call, which a pull cannot do;
  - taint means Keep bounds the writes either way: a write of a crew that read outside the app waits for kai's Keep, and
    Claude's Keep takes it only when verified by code (K6, `OperatorKeep`), whatever Claude read and however it read it;
  - and what Claude may change at all stays bounded by its own laws (`OperatorReach`, the 30-day law, the reach of each
    operate tool), not by when it last read.

  What it does not bound: Claude's own acting calls straight after pulling a tainted crew's report (a crew's Start, a
  change as kai). If that is ever wanted, the change is that a pull of a tainted crew's report or transcript counts as a
  delivery of the crew's latest message (`OperatorDeliveries`), holding as the inbox's would. Not built; kai's word.

### 3c. AUTONOMY A1–A14 against this design

| | How the channel could break it | What holds it, in code |
|---|---|---|
| A1 | Ai reports "done, 9/10" and Claude counts it. Claude's words to Ai count as proof. | Channel words are never a source in `Evidence` (`by`, X1/C2). A loop measure reads only tool results, games, the exam and kai's taps. `tell_claude` has no score field. |
| A2 | Ai and Claude agree a number rose. | No measure has a channel source. The digest shows each measure beside its pair (AUTONOMY §4.4). |
| A3 | Claude says B, Ai later argues for A, and Claude agrees. | The decision log (G2) is read by `desk_ai_say`: a turn that reverses a logged decision must cite new evidence (a proof id), or it is refused. The same change twice in 30 days goes to kai. |
| A4 | Numbers laundered through briefs and other conversations. | `ChatTurn.by`, the operator's evidence scope, root taint (S1, S5). |
| A5 | "Give me more permission" through Claude. | `ONLY_STRICTER` (X4). The target lock on tray answers (X6). The operator can never widen itself (`OperatorPatch`, unchanged). |
| A6 | Ping-pong, retries, crews that never end. | The governor (C1.4, G1), `request_id` (R3), the question deadline (R5). |
| A7 | The channel dies silently. | The inbox keeps each client's last call and cursor (R15). The digest counts messages, wakes and refusals, and no digest is itself the alarm. |
| A8 | Ai asks Claude for refactors. | A message proposing a change is written to the list with its `seen at` (a log line or a crash id), never built from the message. |
| A9 | Ai asks Claude to update. | `desk_update` and `desk_restart` sit in the target lock's "always" set, and are refused within 24 h of a Prep event (read `PrepDoc`). |
| A10 | Claude and Ai read only each other. | The channel is never a source (A1). The digest reports channel volume apart from ground truth. |
| A11 | Two Claudes woken by one message both act. | `desk_inbox` lets one client lease each message (a claim with a 10 min lease). A second client sees it as taken. One loop instance a machine (`swarm/desk.lock`'s pattern). |
| A12 | Outside text in an Ai message steers Claude. | The envelope's taint and `Untrusted.wrap`, the target lock, and Taint means Keep for the operator (C1). |
| A13 | A stale claim is relayed. | The envelope carries the deck's print and the banlist date in force. `desk_inbox` marks a message stale when either has moved. |
| A14 | The loop talks to itself instead of kai. | With no tap from kai in N days (kai's number), the governor narrows the loop to fixes and reads: `desk_crew start` is refused for any preset but LOOK_ONLY. |

---

## 4. Engineering: the contract

- **E1. Versioning and discovery.**
  - `initialize`'s `serverInfo` names the app version only. Add `desk_hello`: the contract version (an integer that rises
    when a tool's shape changes), the tools by group, what is on (door, inbox, channel), the limits (page size, wait cap,
    rates) and the client's cursor.
  - Tools are added, never renamed. An argument is added with a default.
- **E2. An error taxonomy.**
  - Today an error is a sentence. Every refusal gets a stable code in `structuredContent.error`. The codes are `refused_law`,
    `refused_lock`, `refused_governor`, `busy`, `not_found`, `bad_input`, `timeout`, `ui_unresponsive`, `job_started` and
    `stale`.
  - Each code has one sentence and a `retry` hint: never, after N s, or after a read.
  - `OperatorServerTest` holds every refusal site to a code.
- **E3. Idempotency.** `request_id` on every operate tool (R3). It is kept in `operator/requests.jsonl` for 24 h and
  survives a restart, so a retry after an update does not run twice.
- **E4. Jobs.**
  - `desk_update confirm`, `desk_restart`, and any `desk_ai_tool` that has run for 50 s become jobs, and `desk_job id`
    reads one.
  - A job's end is an inbox event.
- **E5. The log.**
  - `operator/log.jsonl` gains `request_id`, `job`, `because` (the message ids delivered to this client since its last
    operate call, written by code) and the error code.
  - That makes "what did Claude do after reading Ai's message" a query, not a judgment.
- **E6. Tests that hold the contract.**
  - `OperatorContractTest`: every tool's schema is snapshotted, so a rename or a required argument fails it.
  - `OperatorChannelLawTest` covers:
    - the envelope fields are code's;
    - `tell_claude` has no action field;
    - the target lock refuses each exception tool;
    - `neue/operator/` never calls `send`/`submit`;
    - a channel turn is never `personWords`.
  - `OperatorEvidenceTest` (X3), `OperatorPatchTest` (X4), and a governor simulation (`ChannelGovernorTest`).
  - Existing laws hold unchanged: `OperatorLawTest`, `AiToolsTest`, `ToolTiersTest`, `ArchitectureLawTest`,
    `ScopeTargetsTest`, `SyncTest`, `OldDataTest`.
- **E7. Cost.**
  - Every operate call that runs Ai is already traced (`tracedFor`).
  - The channel adds a `channel` line per message to the traces: tokens on both sides, attributed to the thread.
  - The digest totals them per day, so a loop's cost per useful fact is a number.

---

## 5. Design: the two-way channel and turns

### 5a. Ai → Claude: the inbox

```
 crew/agent ── tell_claude(kind, words) ──▶ OperatorInbox (code stamps the envelope, taint, targets, hop; governor)
 app code ─── event(crew ended | stalled | asks | budget | crash | update | swarm needs Keep | job done) ──▶ OperatorInbox
                                                            │  <data>/operator/inbox.jsonl (device-only, rolled at 2 MB)
 Claude ◀── desk_inbox(cursor, lease) / desk_wait(cursor, seconds ≤ 50 via tunnel, ≤ 240 here) ◀┘
```

- **App events come first, and are written by code** (S4). They are untainted typed signals and need no model:
  - a crew's end with its `CrewEnds` reason (#1, #12);
  - a stall;
  - a budget asking;
  - a tray question and its deadline;
  - a crash found at launch;
  - an update's outcome;
  - a swarm draft waiting;
  - a job's end.

  These alone answer "Claude cannot wait".
- **`tell_claude`** is Ai's tool, offered to a crew's root and to the panel only while the operator is on, in the
  CONVERSATION tier (S5). Its `kind` is one of `done`, `stuck`, `decision`, `disagree` and `finding`.
- **`desk_wait`** returns at once when anything newer than the cursor exists, else holds the connection until something
  arrives or the cap passes.
  - The cap through the tunnel is 50 s, under Cloudflare's 100 s proxy timeout with room. It is 240 s on 127.0.0.1.
  - At most two waits a client. A wait occupies no operate thread: it has its own pool (R4).
  - The caps are constants, said in `desk_hello`. They are measured on kai's door in the live check before release, and
    changed only with that measure.
- **The cursor** is the client's and is also kept by the app (A7). **The lease** prevents two Claudes acting on one
  message (A11).
- **Waking Claude when no session is open** needs no outward credential. kai creates a scheduled task with the connector
  granted (`K.md` §3½), and it starts with `desk_inbox`. An outward push is the only way to wake Claude *sooner*, and it
  needs a credential: §6, K5.

### 5b. Claude ↔ Ai: turns

- **`desk_ai_say {conversation | new: {mode, deck}, words, request_id}`** (S6). It is an operate tool, `destructiveHint`.
  - It writes a turn with `by = operator:claude`, its words led, into the conversation.
  - It runs Ai's answer as the panel would, but under the person's ordinary tiers and ask-first: never `OperatorRun`.
  - It returns the turn's id and a `thread`.
- **Ai's answer** is posted to the inbox as `kind = reply` with `reply_to`, the same envelope and taint as any message.
  Claude `desk_wait`s for it.
- **One speaker at a time.** A conversation has a turn holder: Claude after Ai answers, Ai while it answers.
  - `desk_ai_say` while Ai is answering is refused with `busy` and the job's id. It is never queued, because a queued
    message is the person's.
  - A person's message always takes the turn. The person speaking in that conversation closes Claude's thread with an
    inbox event.
- **Each side knows who spoke**: the turn's `by`, the lead in the words, and the envelope's `from`.
- **The panel shows Claude's turns as Claude's.** `AiChat` draws a `by` turn under Claude's name, with the operator mark.
  That is a kit component, so Neue UI's restyle carries it.
- The thread's hop cap and no-change stop are the governor's (C1.4).

---

## 6. Ranked build list, a release each

Each slice is green on `build-app.yml`, plus `android-smoke.yml` where shared code moved, and is said with what it closes.

| Slice | What | Closes | Size |
|---|---|---|---|
| **S1** | Evidence and provenance: the operator's evidence scope (`OperatorRun.evidence`, scope by name, 6 h); `ChatTurn.by` and `OperatorWords` for operator briefs and agents' briefs; a slash command refused in an operator brief; a number already in a stored guide chapter, unchanged, passes; `ONLY_STRICTER` for widening settings. | X1, X2 (evidence half), X3, X4; #20, #23 | M |
| **S2** | `desk_runs brief:true`: one line a task (role, model served, state, minutes, cost, last progress, part), the root's state, the last error, traces' refusals. | U4; #9 | S |
| **S3** | The guide: `desk_guide` (outline with lengths and edits, a chapter as plain text, paged by section); `read_chapter` paged by section; `write_chapter` over a written chapter needs `base` (a stamp given on a read's last page); `replace_block`; the previous chapter kept for one undo; `desk_ai_tool` results paged. | U5, R12; #10, #17 | M |
| **S4** | The inbox, app events only: `desk_inbox`, `desk_wait`, leases, cursors; `request_id`; jobs for update, restart and long Ai tools; read pool apart from operate pool; Main with a timeout; `desk_hello`; error codes. | U1, U9 (part), R3, R4, R11, R15; E1–E5; #11 (first half) | M–L |
| **S5** | `tell_claude`, with the envelope, taint (root taint, spawn and send carry taint), the target lock, Taint means Keep for the operator, and the governor. | C1, C3, C4, X2 (taint half), X6, X8; #11 (kai's idea) | M |
| **S6** | `desk_ai_say` and turns; `AiChat` shows Claude's turns; the decision-log check (A3) once G2 exists. | U2, C2 | M |
| **S7** | Pictures and the tree: a probe for the live semantics owner, then `desk_tree`; `desk_screenshot` with `crop` and `compare_to`. | U6, U7 | M |
| **G1** | The governor on `CrewEngine`'s budget, crews that keep going (#1, #12, #14), the question deadline, and crews restored at launch. | R1, R2, R5, R6, R7; #1, #12 | M–L |
| **G2** | The decision log. | A3 | M |
| **G3–G4** | The daily digest and `desk_digest`; missed check-ins. | A7, U10, R15 | M |
| — | Robustness leftovers: one instance lock, bind retry, early `alive.json`, close path before exit, tunnel health. | R8–R10, R13, R14 | S each |

S1–S3 are certain now. S4 before S5: the channel's events must exist before Ai's words ride on them. S5 before S6: the
lock and the governor exist before Claude can talk back. G1 then follows AUTONOMY §5's order.

---

## 7. What needs kai's word (written up, not built)

| # | What | Why it widens | Recommendation |
|---|---|---|---|
| K1 | **#2: the operator sets a connection's model and effort** (every other field byte-identical). | `ai.connections` holds addresses keys go to. | Yes, with the byte-identical check in `OperatorLawTest`. |
| K2 | **#7: "always allow"** for the operator's safe tools; `desk_note` not destructive. | Fewer prompts in kai's Claude app is less oversight. | `desk_note`, `desk_inbox`, `desk_wait`, `desk_hello` and `desk_guide` read-only or non-destructive. Leave the rest asking. |
| K3 | **Pointer and keys beyond `DeskAction`** (`desk_press`, `desk_keys`). | They reach anything kai can press, Settings' operator section included. | Yes, but refused inside any node under a `personOnly` semantics mark (Settings › Claude at your desk, Python, Heavy Swarm's switch, Sync's addresses, connections), and never typing into a field marked secret. |
| K4 | **#15: a publish scheduled by kai's click.** | It relaxes "only the person's click puts it up". | kai's call. Nothing here depends on it. |
| K5 | **An outward wake-up**: the app pushing to a Claude routine or trigger endpoint with a credential it holds. | The app would hold a credential that starts Claude sessions. | Not yet. The scheduled check-in plus `desk_wait` covers the loop at no credential. Revisit if check-in latency is the measured bottleneck. |
| K6 | **Narrowing K.2's "everything as me"** in three places: tainted writes stay kai's Keep (C1.3), widening settings stay kai's (X4), and the target lock (C1.2). | It narrows, but it changes a decision kai made. | Build them (they are safety), and tell kai in the release notes. If kai objects, each is one switch in Settings that only kai's hand sets. |
| K7 | **A14's N**: how many days without kai's tap before the loop narrows. | It sets how far the loop runs unsupervised. | 3 days. |
| K8 | **X7's refusal while Codex is in play or Python is on.** It would turn the operator off in those states. | It narrows, but it could surprise kai. | Build the note and the parent-process check. Ask before refusing to serve. |
