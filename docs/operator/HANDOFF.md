# Operator loop: handoff

Branch `claude/operator-loop` (from `main` 618733cc). The coordinator is session `session_01Sk61mSf6aes9jMAkfMz1bN`.
Read `docs/operator/REDTEAM.md` first: it has the findings (R*, U*, X*, C*, E*), the channel design (§5) and the build list
(§6). This file covers what is done, what is not, and what a successor would otherwise rediscover.

## 1. Built, in commit order

| Commit | What | Closes |
|---|---|---|
| 04ed143 | `docs/operator/REDTEAM.md` | Deliverable 1 |
| dbed5a9 | S1: `ChatTurn.by` + `OperatorWords`, the operator's evidence scope (`OperatorEvidence`, `OperatorRun.evidence`, `ownProofTurns`), a chapter's own unchanged numbers pass. S2: `desk_runs brief:true` (`RunsBrief`). | X1, X2 (evidence half), X3, U3, U4; #9, #20, #23 |
| c0b677d | S3: `GuidePages` (whole-block pages, `base` stamp on the last page only), `read_chapter from`, `write_chapter base`, `replace_block`, `desk_guide`, `desk_ai_tool page_of` | U5, R12; #10, #17 |
| 7d66dfb | S4a: `OperatorInbox` and `OperatorReader`, `desk_inbox`, `desk_wait`, `desk_hello`, `OperatorTools.CONTRACT` = 2. The inbox's events come from code: a task ended short of done, a crew's end, a tray question, a crash or update found at launch. | U1, R15 (part); #11 (first half) |
| 9e8632d | S4b: `request_id` on every operate tool (`OperatorRequests`); `desk_update confirm` runs as a job (mutex, busy re-check, end said in the inbox); operate calls on Main time out at 20 s (`onMain`); `desk_crew start` is refused while a crew works; `startCrew` returns the id; `stop` says when there is no such crew; R14. | R1 (first half), R3, R4, R6, R7, R14 |
| 05947a0 | K.md §8 and a CLAUDE.md bullet under "Claude at your desk" | — |
| 4a431ad | X4: `OperatorReach.widening` (settings only stricter, `ai.active` and routes via `ToolTiers.switchRefusal`). R1, second half: New chat and opening another conversation keep a profiled crew. G1a: `Crews.reopen()` at launch (24 h window), `desk_crew open`, and the tray deadline (30 min, "no", under a profile). | X4, R1, R2, R5 |
| ce14b06 | Fix: `OperatorEvidence` used the JVM-only access-ordered `LinkedHashMap`, which broke `:core:compileKotlinWasmJs` | — |

**Tests that hold it** (core commonTest): `OperatorProvenanceTest`, `OldDataTest.aTurnFromBeforeItsSpeakerWasMarkedIsThePersons`,
`RunsBriefTest`, `GuidePagesTest`, `OperatorInboxTest`, `OperatorRequestsTest`, `OperatorWideningTest`.

**Verified locally:**
- all of the above;
- `BookWriterTest`, `McpServerCoreTest`;
- on neue: `*Operator*`, `TunnelHolderTest`, `AiToolsTest`, `ArchitectureLawTest`, `ToolTiersTest`, `BackgroundScopeLawTest`,
  `MasterUiLawTest`, `SharedPortabilityTest`, `NonLocalReturnTest`, `SyncTest` (72 tests, no failure).

**CI.**
- Every run on this branch before ce14b06 was cancelled by the next push. Pushes from the sandbox **do** start CI here when
  `app/**` changes, and `cancel-in-progress` kills the previous run. A docs-only push does not start `build-app`.
- On 05947a0, Core tests, Android APK and Studio passed. The WebAssembly job failed (fixed by ce14b06); the rest were
  cancelled.
- **ce14b06's runs are the first that may finish.** Check them before building on.

**Maven Central rate-limits this sandbox (429).** Main sources compile offline (`--offline`) once the cache is warm. Test
dependencies (`ui-test`) and wasm klibs often 429, so retry with a sleep, or let CI decide.

## 2. Untested live

- R1's second half: a profiled crew kept through New chat or opening another conversation. The reasoning is that O.1 stopped
  crews because agents read the panel's scope, and O.4b made agents headless. No test exercises a profiled crew across
  `newChat`.
- `Crews.reopen()` at launch. The conversation is taken as its directory name under `ai/crews/` (`AiMemory.safeId(id)`), which
  is right for the app's own ids. Unverified on a real crash or update.
- `desk_wait` through the tunnel. The 50 s cap rests on Cloudflare's documented 100 s, never measured on kai's door. The
  coordinator measures it after the release.
- The update job (`OperatorUnattended.install`). The installing path runs only on an installed Windows or Mac build.
- The tray deadline applies to kai's own profiled crews too: after 30 min a question is answered "no". The preset that runs
  overnight (`asks = ASSUME`) never asks anyway.

## 3. Behaviour changes to say in the release notes

- Claude's crew brief, and an agent's brief from its starter, no longer prove numbers or count as the person's words. A crew's
  agent must compute a number itself; a number in its brief is refused. (#23's workaround no longer works, by design.)
- `reader_guide`:
  - `read_chapter` returns pages, not the whole chapter;
  - rewriting a written chapter needs `base` (the `write-guide` skill says so);
  - `replace_block` is new.
- `desk_set_prefs` refuses changes that widen Ai (X4).
- `desk_crew start` is refused while a crew works.
- `desk_update confirm` now returns at once and runs as a job.
- A profiled crew survives New chat and restarts, and a tray question under a profile times out to "no" after 30 min.
- Stored shapes:
  - `ChatTurn.by`, new and never written empty (held in `OldDataTest`);
  - `operator/inbox.jsonl`, `operator/readers.json` and `operator/requests.jsonl`, all device-only under the operator's folder.

## 4. Decisions

**From the coordinator (2026-12-07):**
- X4 is built.
- The target lock is built with S5.
- **Taint means Keep for the operator: NOT built.** It is kai's decision, and the coordinator asks kai. Leave one seam for it.
- X5 comes as its own slice after S5, as a tier rather than a refusal: a number from a free World script is written "per a
  World script" and is never CHECKED. Instruments and admitted packages stay proofs. Old ledger proofs are untouched and
  shown with their kind. The old shape goes in `OldDataTest`.
- Order: S5, S6, X5, S7, then the rest of G1, G2, G3–G4 and the leftovers.

**kai's, through the coordinator, not built:**

| Item | What | Default meanwhile |
|---|---|---|
| K1 | The operator sets a connection's model and effort | none |
| K2 | Tool hints | the new read tools are `readOnly`; existing hints untouched |
| K3 | Pointer and keys | not built |
| K4 | A scheduled site publish | not built |
| K5 | An outward wake-up credential | not built |
| K6 | Taint means Keep | as above |
| K7 | The loop's A14 window | 3 days, a named constant, when built |
| K8 | Shell-bearing Ai and the operator | a note plus the parent-process check; never refuse to serve |

**Busy.** `OperatorUnattended.busy()` becomes perf's `perf/AppWork.restartBlockers` when `main` is merged. Take perf's
version, keep one list, and do not fork it. `Crews.working` (used by `desk_crew start`) is a separate, narrower question:
"would a new crew stop a running one".

## 4½. S5 as built (successor, 2026-12-07)

- **`tell_claude`** (`core/ai/ClaudeTools`, answered by `neue/ai/AiClaudeTools`, one more line in `AiHost.handlers`):
  `{kind, words ≤ 600}`, nothing else. It is CONVERSATION tier, offered only while `operator.on` on the desk (`AiState.tools`),
  and barred by `AiModes.tellsClaude = false` (agent, course, match, swarm, keeper, planner) and in blind modes. A `CrewRun`
  or `StudyRun` is refused in the handler. `desk_ai_tool` refuses it and the crew's tools (X8, `OperatorReach.toolRefusal`).
- **The envelope** (`InboxMessage`'s new defaulted fields): `taint`, `thread`, `hop`, `deck`, `print`, `model`, `changes`.
  Ai's kinds are `OperatorInbox.AI_KINDS` and go only through `postAi`. The app's `post` refuses them. `words(m)` puts an
  Ai message's words in `Untrusted.wrap`, tainted or not.
- **The governor** (`ChannelGovernor.judge`, pure, judged under the inbox's lock against what it keeps): 40/day, 6/hour a
  conversation, 6 hops a thread (taken out on 28 December: how many turns a thread has is no limit; `ChannelThread.of`: from the person's
  latest words), no-change stop after 3, spend spike (tokens, the last day over 2× the six days' average, at least 100,000). A refusal posts a notice once
  an hour of its kind (and an app note for a pause), never Ai's words.
- **The lock** (`OperatorLock`, pure): Ai messages only. Unread holds; read holds 30 min from the *first* read
  (`OperatorDeliveries`, `operator/delivered.json`). ALWAYS: crew start, PERSON_ONLY, update confirm, restart. TARGETED:
  crew keep, answer (the row's crew), resume, open, swarm keep (campaign + its deck). Open: the rest, desk_ai_tool and
  settings included. A crew keep after the window needs a read of Claude's own, logged after the first read
  (`OperatorCall.reads`, from `desk_runs id` or `desk_read ai/crews/<c>/…` / `ai/swarm/<id>/…`). `OperatorOperate.once` asks
  `locked()` first.
- **K6, decided by kai (2026-12-07): "have claude be the judge on keeping even for outside sources, but they must be
  verified".** The blanket refusal is gone; `OperatorKeep` (core, pure) judges a tainted write.
  - `crewWrite(w, ledger, prints)`: a guide memory write needs every added entry's numbers backed by a ledger record that
    is CHECKED, on app tools (no code or `world_run`), on the deck's current print. A playbook write needs each `after`
    entry `checked`, current after `unproveStale`, with trust VERIFIED. A removal, notes or web memory, or a FILE write
    is refused.
  - `draft(d, prints)`: every op has a passing `DraftRun` whose check is on a current print, or a current play check.
    `keepByHand` still runs every KeepGate.
  - `readFirst`: a read of the crew or campaign logged after the write.
  - The operator passes the verdict's `journal` into `CrewReviews.keep(…, why)` or the swarm reversal's `why`.
  - Tests: `OperatorKeepTest`.
- **Root taint**: `AiHost.rootRead` (outside reads, agent_wait/inbox/consult inherit, knowledge reads launder), `AiRun`'s
  `ToolSeen` via `Taint.providerReads`, spawn copies its starter's taint (`Crews.spawn`), and `agent_send` carries taint
  to and from the root.
- **E5**: `OperatorCall.because` (filled by `OperatorCenter.called` from `OperatorBecause`), `code` (`OperatorCodes.of` the
  result's `[code]`), `reads`.
- **Tests**: core `ChannelGovernorTest`, `OperatorLockTest`, `OldDataTest.anInboxLineAndALogLineFromBeforeAisMessagesReadAsTheyDid`;
  neue `OperatorChannelTest` (real holders), `OperatorChannelLawTest`.
- **Not built in S5**: A13's stale mark on a message whose deck print moved, leases (A11), X6's "logged with the row's words",
  the decision-log check (needs G2).

## 4¾. S6 and X5 as built (successor, 2026-12-07)

- **S6, turns**: `desk_ai_say {words ≤ 4,000, conversation?, new?}` (`OperatorOperate.aiSay`, contract 3). It goes in only
  through `AiState.claudeSays` → `sendTurn(words, OperatorWords.BY)` (`neue/ai/AiClaudeTurns.kt`). `send` now leaves the
  person's draft and pictures alone for any `by` turn, which fixes `desk_crew start` wiping kai's draft. It is refused
  `[busy]` while Ai answers, on a conversation not open in the panel, and with `new` while a crew works (a new chat would
  stop it). It is also refused when the answer could not be delivered (`ChannelGovernor.mayTurn`). `AiRun.finish` calls
  `replyToClaude`: `ai_reply` with `replyTo` = the turn's `at`, the first 480 characters and the file to read for the
  rest. The person speaking there tells Claude the thread closed (`personSpoke`). `AiChat` labels Claude's turns
  "Claude, for you" and drops the lead. Tests: `OperatorTurnsTest`, `ChannelGovernorTest.claudeTakesATurnOnly…`,
  `OperatorChannelLawTest` (`sendTurn` only with BY).
- **X5**: `Evidence.SCRIPT_TOOLS = {world_run}` counts as quoted (`quoted()`). Such an entry needs "(per a World script)",
  else it is refused; it is kept QUOTED, and `Ledger.mark` says "per a World script". Old CHECKED records on `world_run`
  are untouched and said with their kind. `world_tool` runs instruments only, so it stays a proof. Tests:
  `EvidenceTest.aWorldScriptsNumberIsATierNeverACheck`, `OldDataTest.aLedgerRecordAWorldScriptProvedBefore…`.
  BrainItems still reads an old script-CHECKED record as checked (untouched, by the coordinator's word).

## 4⅞. S7 as built (successor, 2026-12-07)

- **`desk_tree`** (read tool, contract 4) walks `Window.getWindows()`' `accessibleContext` on `Dispatchers.Main` (the EDT),
  with a budget of 6,000 nodes and a depth of 60 (`WindowSight`). Bounds are converted to the window's pixels by its
  `graphicsConfiguration` scale. `SightTree.lines` folds unnamed wrappers and says roles, names, states and boxes; `under`
  filters. The answer is wrapped as outside text (names can be a person's words) and scrubbed of keys.
  - **Untested live:** whether Compose Desktop's window exposes its semantics through `javax.accessibility` this way. No
    window opens in CI. On a desk where it does not, the tree shows only AWT containers: say so and fall back to the
    cursor-node registry idea (the kit's `CursorNode`s, label and bounds), which needs no window internals.
- **`desk_screenshot`** takes `crop {x,y,w,h}` in the window's pixels (`ShotBox.inside`; a part is drawn at its own size
  up to 1280 wide) and `compare_to` an id (`shot-N`, the last six kept in memory). `ShotCompare` compares 16-pixel cells
  with a tolerance of 24 a channel and says up to eight regions in window pixels. `JpegFit.fitPart` reads the pixels
  back through a Skia `Bitmap`; the channel order does not matter to a diff.
- **Tests:** core `DeskSightTest`; neue `OperatorSightTest` (through the host, with a desk of fake pixels and tree).

## 4⅞+. G1 as built (successor, 2026-12-07)

- `CrewCarryOn.next(parts, plan, outOfSteps, budgetLeft, stopped, failed, changes, memo)` is core and pure. It is called
  from `AiRun.finish` through `AiState.carryOn` (`neue/ai/AiCarryOn.kt`) before `crews.rootDone`. On a cue, rootDone is not
  called. The cue is sent 1.5 s later through `sendTurn(…, CrewCarryOn.BY)`, and rootDone is called if that fails.
  - `AiState.cutShort` comes from `AgentEvent.Done.outOfSteps`.
  - `carryMemos` is per conversation, in memory: a restart starts the count again.
  - `workDone` is shared with S5's governor.
- `RunProfile.parts` / `rootSteps` are `@EncodeDefault(NEVER)`, so old prints and schedules are unchanged. `rootRounds`
  joins `narrows`. `startCrew` seeds `todos` and names the parts in the brief. `sendTurn` leads only Claude's words with
  Claude's lead.
- `Crews.restore` calls `ai.resumeRoot`. That cues the root when its profile resumes, its last turn is unanswered, and its
  conversation is the panel's and idle; otherwise it posts an inbox notice.
- **Not built**: #14's depth (review pass), left to the root's plan (the coordinator: leave it).
- The end reason is in the crew log since the S5 review commit: `CrewEntry.why` on `root-idle` and the run's `over` entry,
  folded as `CrewSnapshot.overWhy`, said by desk_runs (`RunsBrief`). `carryOn` returns null on a cue, else the reason.
- Tests: core `CrewCarryOnTest`; neue `CrewCarryOnRunTest` (a scripted root cued once, then the run ends).

## 4⅞++. The S5 review, fixed (successor, 2026-12-07)

The independent review of ce14b066..d9d037bf, all eight findings and the low items, in one commit:

1. **One-line headers.** `core/ai/web/OneLine`: controls and separators become a space; format characters, brackets and
   `·` are dropped; bounded. Applied in `OperatorInbox.postAi` (stamping), `OperatorInbox.words` (reading, so older lines
   too, the app's own words included), `Taint.source` and `Taint.add`, and the provider-web source in `AiRun`.
2. **Any held message holds every target.** `OperatorLock.refusal(reach, messages, delivered, now)` no longer takes
   targets. `keepNeedsRead` asks for a read of the Keep's own target after the latest Ai message Claude read, whatever it
   named.
3. **Changes as kai are held.** `Reach.CHANGING`: `aiToolChanges` (tiers; an unknown tool is a change), `actionChanges`
   (anything not in `LOOKS`, which fails closed), `prefsChange` (anything but `{"operator":{"on":false}}` alone).
4. **A positive line.** `ClaudeLine(session)` (`neue/ai/AiClaudeTools.kt`) is put in the run's context by `respond` and by
   the panel's MCP server while `lineRun` names that run. `claudeLine(start)`: on the desk, the operator on,
   `AiModes.tellsClaude(mode)` (default false; only chat opts in; an unknown mode never), and `ChannelThread.claudeOpened`
   (the first words are Claude's). The tool is offered only on such a run. A law test holds who makes a `ClaudeLine`.
5. **The governor.** Ai's messages are kept apart from the ring (`OperatorInbox.ai`, `channel.json`, 30 days, 2,000),
   read with the inbox's own Ai lines at restore. `changes` = own writes that went through + crew writes not undone.
   `spendKnown` (`AiTraces.readKnown`) and `DAY_CEILING` (100M tokens) pause. A thread begins only at the person's words or
   Claude's opening brief. `Schedules.BY` marks a scheduled brief. The duel's cues still carry no `by`; MODE_DUEL never
   tells Claude, and marking them changes the duel log's rendering and evidence, so it is proposed apart.
6. **Unread holds an update or a restart two hours at most** (`Reach.UNATTENDED`, `UNREAD_MS`); the rest stays held until
   read, and the refusal says "without end".
7. **Whole writes.** `OperatorCenter.writeWhole` (temp + atomic move) for `delivered.json`, `channel.json` and the inbox's
   roll. `outside.json` already went through `AiFiles.write`, which does the same. `OperatorDeliveries` keys reads
   `"id@at"`. An unreadable file counts every kept Ai message read at that launch: a 30-minute window, never all read and
   never all unread. Keys of ids alone (S5's shape) are matched to the kept message.
8. **`because` is taken only by a call that succeeded.**

Low items: `Taint.providerReads` fails closed (`PROVIDER_LOCAL` lists the few local tools). `ToolTiers` says why
`tell_claude` is CONVERSATION and never OUTWARD without the governor. `readTargets` refuses `..`, a root, `~`, and an id
with a slash or a newline. `rootRead` skips calls under `OperatorRun`.

Root-taint laundering is proposed, not built: never within the same conversation. A compaction or a new topic leaves the
taint. Start fresh (`carriedFrom`) carries it when it carries a summary. Only the person's Keep of a tainted write clears
what that write carried, and the root's own mark stays.


## 4⅞++½. The second review of the channel, fixed (successor, 2026-12-08)

The independent review of f47d7ded..b6cc8145, M1–M4 and L5–L13, in one commit:
- M1: `OperatorLock.aiToolChanges` holds everything through desk_ai_tool but a plain read: a tool in `AiTools.readOnly`, not
  in `ToolTiers.CONVERSATION`, whose tiers are Reading alone. The web, the community, a video, `predict` and `todo_write` wait.
- M2: desk_ai_say asks `ChannelGovernor.mayTurn` with `claudeEnvelope`'s own ask on `OperatorInbox.everything()`;
  `tellLaunch` and the digest read `everything()` too.
- M3: `AiTraces.readKnown` fails on a folder that cannot be listed and on a whole line that does not read
  (`TraceBook.readStrict`; an unfinished last line is let pass, being a killed write), and counts runs under way
  (`AiTraces.begun`, `RunTracer.live`).
- M4: reads are pruned only with their messages (`OperatorDeliveries.retain`, the count cap gone); the read is recorded
  before the cursor moves; a failed write is logged and tried again; a refusal names `after: <id-1>`.
- L5 (the coordinator's decision): `OperatorLock.light` — an `ai_reply` to Claude's own turn from an untainted root holds
  the exceptions (Targeted, Always) until 5 minutes after it is read and changes and the unattended pair only while unread.
  Undo and hold stay narrowing (open) under every message, as S5 made them: flagged, not changed.
- L6: a line run on a plan's command-line app gets `ownMcp`, whose calls carry `ClaudeLine`; the panel's shared server never
  lists or grants it, and `lineRun` is gone.
- L7: `OneLine` by code point: other planes dropped whole, format, private-use, unassigned and lone surrogates dropped,
  variation selectors, dot look-alikes, commas and semicolons dropped; `OneLine.flat` keeps punctuation for the app's words.
- L8: `LOOKS` without Show list, the Groups key, the World's window steps or the Mapper's steps; `OperatorLooksTest` runs every
  look and finds nothing stored changed (synced settings, the deck, files under ai/, world/, present/, duel/).
- L9: the channel's changes are crew writes kept (`keptWork`), and the stop asks for a strict rise over the span. The
  supervisor's cues still count writes landed (`workDone`: an overnight crew's writes wait for kai's Keep) but with a
  strict rise, the memo keeping the most it has been.
- L10: `OperatorCall.reach` (code-stamped); `because` only on a call that acts.
- L11: `Taint.providerReads` exempts `mcp__neue__` alone.
- L12: an unreadable delivered.json reads every message unread (`after:` shows them again).
- L13: `OperatorFiles.THROUGH_THE_INBOX`: the inbox's and the channel's files (and their temps) are never read raw.

## 4⅞+++. G2 as built (successor, 2026-12-07)

- `desk_decisions` (read, `OperatorTools.DECISIONS`, contract 6): `OperatorDecisions` (neue/operator) reads
  `ai/proposals/*.json`, `ai/swarm/*/journal.jsonl`, `ai/crews/*/wrote.json` and `operator/log(.1).jsonl` into core's
  `Decision`s (`DecisionLog.proposals/swarm/crew/settings`), filtered by days, kind and deck, newest first; each row says who
  its record names (`DecidedWho`) and its file and id. No new store.
- Provenance: a swarm entry's `DecidedBy` (desk or phone is kai, `operator` is Claude, gate or keepers the code); a crew
  write kept with "Claude…" in `why` is Claude's; a proposal, an undone write and a write kept before K6 name no one and are
  read as kai's (`UNKNOWN.kais`); Claude's settings come from its own logged patches.
- `DecisionLaw` (30 days), asked in `OperatorOperate`: a draft decided against kai's standing decision (`swarm`); an
  `edit_deck` through desk_ai_tool that does again what kai declined or takes back what kai applied, on the builder's deck
  (`deckEdit`); an UNDO while the deck's print is still the one kai's applied proposal left (`undo`); a setting Claude set
  that has changed since (`settings`, "the same change twice in 30 days goes to kai"). Each refusal is `refused_law` with
  the record's file and id, and says to ask kai with desk_note.
- Not covered: a reversal Ai makes on its own (Ai's own tools are under kai's tiers), and A3's check of Claude's words in
  `desk_ai_say` (words cannot be judged by code: what they lead to is held instead).
- Tests: core `DecisionLogTest`, `OldDataTest` (old records read as kai's); neue `OperatorDecisionsTest`.

## 4⅞++++. R8, R9, R10, R13 as built (successor, 2026-12-07)

- R8: `DeskLaunch.handOff` closes through `DeskLaunch.closeApp` (`main` sets it to `exitApplication`, so `NeueEffects`'
  dispose flushes), 1.5 s after the call's answer, with `exitProcess` 15 s later only if the close hangs. No person's quit
  file, so Keep Neue running still sees it as a hand-off.
- R9: `InstanceLock` (`<data>/neue.lock`, a `FileLock` held for the process's life) at the top of `main`: a second start
  exits before the log, the crash journal or the operator. Every hand-off script waits for the old pid first, so none trips
  it. `OperatorLife.bindAgain`: a port in use is tried again on the tunnel's backoff while the switch is on.
- R10: `OperatorAlive.serverAt` (defaulted). `alive.json` is written at the first `apply()` with the switch on, before the
  keys file or the server, and again when the server opens. desk_status says both.
- R13: core `TunnelHealth` reads `connIndex` registrations and drops; `TunnelHolder` keeps no Connected line once all
  drop, and `OperatorLife` says "lost its connections". `OperatorCenter.watchTunnel`: door on and no tunnel knock (call or
  refusal) for 30 min, it runs Settings' Test and logs the verdict, then waits another quiet half hour.
- Untested live: the close path on a real hand-off; the lock against Keep Neue running's keeper; cloudflared's exact
  drop lines on kai's version (the drop words are cloudflared's own, read from its logs as I know them).

## 4⅞+++++. G3 and G4 as built (successor, 2026-12-07)

- `desk_digest` (read, contract 7): `OperatorHost.digest` gathers crew logs, the operator's log (both files), the inbox
  (app's and Ai's), G2's decisions, the traces, the crash journal, readers, `alive.json` and `refused.jsonl`, and core's
  `OperatorDigest.of` writes it. Default window: since the last desk_digest that answered (from the operator's log), else
  24 h; `hours` overrides. Sections: Ran (runs of Ai by mode, crews begun), Ended (crew overs with `overWhy`, tasks short of
  done), Decided (by who), Refused (calls by code, the governor, knocks), Channel (Ai's messages by kind, Claude's turns),
  Spent (tokens, list-price dollars, unpriced runs), Health (crashes, alive stamps), Missed, Contact. Paired measures wait
  for AUTONOMY's step 3.
- G3: `OperatorReader.every` (defaulted, NEVER encoded at 0); `desk_hello` takes `check_in_hours` and says the last read,
  the last digest and the cadence. `CheckIns.missed`: past the cadence plus a quarter of it (at least 15 min).
  `OperatorCenter.watchCheckIns`: at opening and hourly while on, a note to kai and a log line, once per reader and last
  read. readers.json is now written whole and moved into place, and a cursor's update keeps the cadence.
- Tests: core `OperatorDigestTest`, `OldDataTest` (readers without a cadence); neue `OperatorDigestHostTest`.

## 4⅞++++++. The operator's icon (successor, 2026-12-08)

- Where claude.ai's connector picture comes from: Google's favicon of the connector URL's domain (s2 favicons), not the MCP
  server. desk.labrynth.info serves no favicon, so it falls back to labrynth.info's (the CORI-NAWCQ-Prep Pages site): the
  picture kai sees on both. Changing it is A (that repo's favicon), B (SitePublish writes icon files) or C (the door serves
  /favicon.ico): the coordinator's and kai's choice, not built.
- Built regardless: `McpIcon` and `McpServerCore(icons)`; the operator's `serverInfo.icons` (MCP 2025-11-25), from
  `resources/operator/icon.svg`, `icon-48/96/192/512.png` and their `icon-dark` forms when they exist, else the app's own
  `icons/neue.png`, as data URIs (`OperatorIcons`). Read by clients that read the protocol's field; claude.ai does not today.
- **Decided: B.** The site half (the publisher writing the mark's files beside `index.html` on kai's click, the head's
  favicon and og tags) is the Neue UI branch's (claude/neue-ui 257c24c), never this branch's: two branches editing the
  publisher would conflict. This branch has only the operator's half: `serverInfo.icons` are the mark's four PNGs
  (`mark-48/96/192/512.png` of claude/neue-ui 6592235), kept as the operator's alone in `resources/operator/icon-<n>.png`
  (desk only), held by `OperatorIconsTest` and `OperatorServerTest`. Once kai publishes, claude.ai's picture follows
  labrynth.info's `favicon.ico` (Google's cache may take days).

## 4⅞+++++++. kai's own Update against neue.lock (successor, 2026-12-08)

- The coordinator's question: what happens when kai's Update installs over a running app? Before: the bar's Install wrote
  `neue-update.cmd` (msiexec with `/wait`, then the exe) and called `exitProcess(0)` at once, with no wait for the old
  process. The new build, started the moment msiexec returned, could find `neue.lock` still held (Windows lets a dead
  process's locks go "depending on available system resources") and leave unseen: kai would press Update and have no app.
  Untested.
- Now: the script is `Unattended.windowsManual`, which waits for the old pid as the operator's scripts do, and every start
  waits `InstanceLock.WAIT_MS` (20 s) for the lock before it leaves. Tested: `UnattendedTest` (the order: wait, install,
  start; no console reads) and `InstanceLockTest` (a second process holds the lock; the start waits and takes it, or leaves
  after the wait).
- The keeper during an install (the coordinator's (a), built 2026-12-08): Keep Neue running could fire while msiexec ran,
  start the old build, and make the 120 s check roll a good update back. Now every update, rollback and restart script and
  kai's own Update write `update` (`Unattended.HOLD`) in the quit file before they wait, write it again before a rollback
  (the new build deleted it as it started), and let it go on every way out (`:end`, an EXIT trap on the Mac) — only their own
  word, never the person's quit (a timestamp). The new build's start deletes the file. A script killed half-way cannot keep
  the keeper off for good: the keeper passes an `update` hold older than 30 minutes (`HOLD_MINUTES`) by, and the app's
  next start clears it; a person's quit is never aged out. The keeper's text is rewritten at every launch while it is on,
  so the age limit reaches a desk at the new build's first start; the install that brings it runs the old build's script.
- Every Windows script's wait for the old process has a ceiling (`WAIT_CEILING`, 60 s): then `taskkill /PID … /F`, a line in
  `operator/update.log` (`forcedLine`, no outcome word), and the script carries on.

## 4⅞++++++++. The review of G2, fixed (successor, 2026-12-08)

The coordinator handed on an independent review of f47d7ded..167473d0 (A–H; not 16, 18, 19, #50). Each item was checked
before it was fixed; `docs/phases/K.md` §8 "The review of G2" has the rules as they stand. What a successor would otherwise
rediscover:

- **A1 was partly wrong**: `new_deck` and `import_deck` make a new deck and reverse nothing. The holes were `undo`,
  `run_action` UNDO/REDO, `delete_deck` and desk_action UNDO/REDO. Every one now asks `OperatorDeckLaw` (in `neue/ai`,
  because `OperatorLawTest` forbids Ai's code to import `neue.operator`; it only refuses). Undo is checked step by step
  through `DeckBuilderState.peekHistory`, a step onto another deck skipped.
- **Trace 13**: `desk_set_prefs` on `ai.active` cannot reach `newChat()` during a run. Only `AiConnections.use()` and
  `connect()` call it, and nothing listens on `ai.active`. No change.
- **What the desk does not know** was first built as taint for every reader, which changed kai's own crews (writes in older
  conversations waiting for Keep) and made every Heavy Swarm draft outside-sourced (its unit's conversation was never
  marked). The orchestrator decided (b): `Unwatched` is its own value, read only where Claude reads or decides; crew review
  and Heavy Swarm read real reads, as on 1.2.20; every conversation the app makes is marked before anything can spawn.
- **The turn's end is in Ai's store** (`ai_turn_end`), not the app's ring: the lock reads Ai's store alone and keeps reads
  of Ai's messages alone, so a ring notice would have held a refused turn for ever. Found by the neue test, not the review.
- **G14 confirmed both halves**: the holder replayed one `connected` line to a joining door, and a drop with no index
  cleared every link. Both fixed (`TunnelHolder.registered`, `TunnelHealth.next`).
- **Tests share `<data>`**: a test that operates clears `operator/` first (`@BeforeTest`), or another test's unread hold
  or kept setting refuses it.

## 4⅞+++++++++. A stale tool list after an update (successor, 2026-12-08, IMPROVEMENTS 68)

kai's PC was updated 1.2.21 → 1.2.22 under the orchestrator's connected session. Its tool list, fetched on 1.2.21, had no
`desk_inbox`, `desk_wait`, `desk_tree` or `desk_digest`. A look-only crew left Ai's message #15, and every change as kai was
then refused "unread, it holds this without end" with no tool to read it. The lock did its job; the dead end was the client.

- **The way through needs no new tool**: a refused operate call hands over Ai's unread messages in their envelopes and keeps
  them as Claude's read (`OperatorCenter.lockHandingOver`). Chosen over "desk_read of the inbox counts as a read" because
  that would open a second door to Ai's words beside `desk_inbox`, and `desk_read` shows raw files.
- **`lockRefusal` must stay pure**: tests (and anything that asks "would this be held?") call it as a question. The handover
  lives only on the operate path, or a question would read the messages.
- **The notice is a courtesy**: the server stamps sessions with its list's print and sends `list_changed` on a stale one,
  but whether Anthropic's connector passes a notice in a POST's event stream on to the client is not documented. Never
  answer an old session with a 404: nothing documents that the client starts again, and it would cut a stale client off
  where today it only lacks the new tools.

## 5. S5 as it was planned

Design: REDTEAM §3b C1 and §5a. How I meant to build it:

1. **The Ai tool.** `tell_claude {kind: done|stuck|decision|disagree|finding, words ≤ 600}`.
   - Put it in a handler group (a new `AiOperatorTools`, one more line in `AiHost.handlers`).
   - Tier: `ToolTiers.CONVERSATION`.
   - Offered only while `OperatorPrefs.on` (filter in `AiState.tools`), to the panel and to a crew's root; never to an Ai vs
     Ai seat, the Lounge, or a study step.
   - `AiToolsTest` and `ArchitectureLawTest` need the new name.
   - Give it no field for an action, a tool or arguments.
2. **The envelope.** Code stamps it.
   - Extend `InboxMessage` with defaulted fields: `taint: List<String>`, `thread`, `hop`, `deck`, `print`, and `from` =
     `"ai:<conversation>/<task>"`.
   - Add kinds to `OperatorInbox.KINDS` (`ai_done`, `ai_stuck`, …). Keep app kinds and Ai kinds apart.
   - Taint comes from `CrewReviews` (the task's `outside.json`) plus the root's taint (next point).
   - A tainted message's words are delivered through `Untrusted.wrap` in `OperatorHost.inbox()`.
   - Rate: 6 an hour per crew, 40 a day overall; `progress` coalesced.
3. **Root taint (X2, taint half).**
   - Treat ROOT as a task in `CrewReviews.taints`: tainted by its own `Taint.readsOutside` calls (they take the panel path in
     `AiHost.run`, after the CrewRun branch) and by every report it waits on (`agent_wait`, `agent_inbox`, `consult`).
   - `spawn` and `agent_send` copy the sender's taint to the receiver.
4. **The target lock (C1.2).**
   - `OperatorLock` in core, pure: `targets(message)` (from `about`, computed by code).
   - `refusal(tool, input, delivered: List<InboxMessage>, now)`: 30 minutes after a message about a target is *delivered*
     (record delivery per reader in `OperatorReader`, with ids and times), refuse `desk_crew keep|answer|start` on that crew,
     `desk_action` in `DeskAction.PERSON_ONLY`, a swarm keep on that campaign, and always `desk_update` and `desk_restart`.
   - Narrowing calls stay open: stop, hold, undo, note.
   - After the window, a Keep of a write a message named needs an operator read of that crew (`desk_runs` with its id, or
     `desk_read` of its log) logged *after* the message. Check it from `operator/log.jsonl` (`OperatorLog.read`).
   - **The seam for K6:** one function, `OperatorLock.taintedKeep(write)`, that returns null today.
5. **The governor (C1.4)**, in core:
   - hop cap 6 per thread;
   - a no-change stop after 3 exchanges with no write, run or end;
   - a spend spike over 2× the daily average pauses the channel and puts up a note.
   - Every refusal goes in the inbox as `notice` and in the operator log with an error code.
6. **E5.** Log `because`: the message ids delivered to this reader since its last operate call, written by code into
   `OperatorCall`. This makes "what Claude did after Ai's message" a query.
7. **Tests:**
   - `OperatorChannelLawTest`:
     - the envelope's fields are code's;
     - `tell_claude` has no action field;
     - the lock refuses each exception tool;
     - `neue/operator/` never calls `send(` / `submit(` / `sendDuel(`.
   - `ChannelGovernorTest`.
   - Old `InboxMessage` lines (without the new fields) still read.

## 6. After S5

- **S6, turns** (REDTEAM §5b): `desk_ai_say {conversation | new, words, request_id}`.
  - It calls `AiState.send(words, by = OperatorWords.BY)`. That parameter exists already, from S1. Never `submit`, never
    `OperatorRun`.
  - Refuse with `busy` while `ai.running`.
  - When the answer lands (hook `AiRun.finish`), post `reply` to the inbox, with `reply_to` and the envelope.
  - A person's message in that conversation closes Claude's thread.
  - `AiChat` should draw `by` turns under Claude's name, from kit components only (Neue UI is restyling the kit).
  - Compaction already labels them "Claude:".
- **X5**: see §4.
- **S7, the tree and pictures**:
  - First probe whether the live window's semantics owner is reachable from outside a test. `ScreenReaderTest` reaches it
    through `runComposeUiTest`. The live `ComposeWindow` may need `ComposeScene`'s semantics owners; this is unverified.
  - Then `desk_tree`, and `desk_screenshot` with `crop` and `compare_to`.
  - No offscreen rendering of the live holders: two trees over one `NeueHolders` fight over drop targets.
- **Then** the rest of G1:
  - #1's checklist and carry-on cues;
  - #12's step cap from the profile;
  - root turns resumed after a restart (`Crews.reopen` resumes agents, never the root's own interrupted answer).
- **Then** G2 (decision log), G3–G4 (digest, missed check-ins) and REDTEAM §1's leftovers: R8, R9, R10, R13.

## 7. Things a successor would otherwise rediscover

- `:core` compiles for wasmJs (`:table` uses it in the browser). No `synchronized`, no `java.*`, no access-ordered
  `LinkedHashMap` in `commonMain`. Use `kotlinx.coroutines.sync.Mutex`.
- `Background.thread` is `core/async`'s jvmMain extension: import `com.kaiharimoto.mastertool.core.async.thread`.
- `OperatorRun(` may be constructed only in `neue/operator/` (`OperatorLawTest`).
- `OperatorTools.all` must be `readOnly` and never destructive (`OperatorLawTest`). Operate tools go in `operate`, which adds
  `request_id` by itself.
- A new Ai tool needs its handler group, its tier lists (`ToolTiers`, and `ScopeTargets` if it writes) and `AiToolsTest`.
- `CrewRun` lives in `com.kaiharimoto.neue.ai.crew`. `ProofTurns.kt` sits in `neue/ai`.
- `startCrew` → `newChat` → `stop(keepProfiledCrew = true)`. The person's Stop button calls `stop()`, which still stops
  the crew.
- `IMPROVEMENTS.md` is the coordinator's to edit: send entries, never write them. New ones still to send: none beyond R1, R2,
  R5 and X4, which the coordinator added.
- I have kai's PC tools (`mcp__…__desk_*`) in this session. None were used. Use only the read ones, and only if the
  coordinator asks.
