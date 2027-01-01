# Phase K: Claude at kai's desk

*kai, 2026-12-04:* "I want to build a claude skill/connector/mcp to connect you directly to my master tool on my PC so that
you can diagnose, run, debug, and make improvements on my behalf. I tried doing an overnight run but it failed part way and
I don't know why. I want you to have access to everything and be able to operate it remotely on my behalf, also as an
advisor yourself." Then: "let's first build the mcp/connector so you can access those yourself."

Then: "you should be able to autonomously improve the app and install the updates without me being there." **Standing
permission (kai, 2026-12-04): Claude may ship releases (as CLAUDE.md's Ship Every Change already allows) and install them on
kai's PC through the operator, unattended.**

kai's two decisions (asked 2026-12-04):

- **Where.** "Through my door too": on the PC, and through kai's Cloudflare tunnel as a claude.ai connector.
- **How far.** "Everything, as me": Claude may do anything kai can do in the app, including what is the person's alone for
  the in-app Ai (Keep, a crew's Start, publishing the site, Python and Heavy Swarm's switches, answering at the table).
  Every action is written down as Claude's, for kai. **Key values are never readable**, either way.

What this is: **the operator**, a second MCP server in Neue on the desk, with its own tools, for Claude working for kai
from outside the app. It is not Ai and shares nothing with Ai's tool list. The in-app Ai's laws (`PERSON_ONLY`,
`SiteLawTest`, tiers, Taint means Keep, the swarm's Keep, a crew's Start) stay exactly as they are for Ai.

## 1. The two doors

- **Here, on the PC.** A Ktor (or `HttpServer`) server on `127.0.0.1:47617/mcp`. The port is a setting, `OperatorPrefs.port`.
  It serves Streamable HTTP in the plain form `McpServerCore` already speaks: every POST answered with one JSON body, GET
  answered 405, DELETE 200. Claude Code on the PC adds it with
  `claude mcp add --transport http neue-desk http://127.0.0.1:47617/mcp --header "Authorization: Bearer <token>"`.
  Settings shows that command whole, with Copy.
- **Through the door.** kai's tunnel (the one the Lounge uses, `LoungeCenter.TUNNEL`) gets a second published application route
  (Networking › Tunnels › the tunnel › Routes › Add route › Published application), for example `desk.labrynth.info` → `http://localhost:47617`. In claude.ai › Customize ›
  Connectors › Add custom connector, the address is `https://desk.labrynth.info/mcp` and the request header is
  `Authorization` with `Bearer <token>`. That header name is pre-approved on every plan (claude.com/docs/connectors/
  custom/add-unlisted). Claude calls from Anthropic's infrastructure, from `160.79.104.0/21`.
- **The tunnel is shared.** One `cloudflared` process runs while the Lounge's door **or** the operator's door wants it. The
  token is the same (`lounge:tunnel`). Move `startTunnel`/`stopTunnel` out of `LoungeCenter` into a small holder that counts
  who wants it. Closing the Lounge must not cut Claude off, and turning the operator off must not cut friends off.

## 2. Laws (each held by a test)

1. **Off by default, the person's switch.**
   - `OperatorPrefs` (`on`, `door`, `onlyClaude`, `port`) is **device-only**: in `SyncedPrefs.DEVICE`, never synced.
   - It is `AiSettings.INTERNAL`: Ai's settings tool can neither read nor set it.
   - No `DeskAction`, Ai tool, palette command or slash command turns it on. Only the Settings section's own controls do.
   - The door is a second switch under the first.
2. **Its tools are not Ai's.**
   - `OperatorTools` (core, specs) and `neue/operator/` (the host).
   - No operator tool name is in `AiTools.all`, and no crew, study, swarm or panel run is offered an operator tool.
   - K.2's `desk_ai_tool` runs Ai's tools under `OperatorRun`, a coroutine context element in `core/ai/operator/`, which
     `AiHost` recognises. **Only `neue/operator/` constructs one**: `OperatorLawTest` fails on `OperatorRun(` anywhere
     else, so the in-app Ai can never inherit the operator's reach.
3. **The token.**
   - 32 random bytes, hex, in `SecretStore` as `operator:token`, compared in constant time.
   - Regenerate replaces it, which revokes every client at once.
   - It is shown in Settings for Copy, and is never written to a log or a file.
4. **Who may knock.**
   - On loopback without a `CF-Connecting-IP`: the token, plus `McpServerCore.originAllowed`.
   - Through the tunnel, a request has a loopback peer **and** a `CF-Connecting-IP`. That address is believed only from a
     loopback peer, as `LoungeGate` does. With `onlyClaude` on (the default), it must be in `160.79.104.0/21`.
   - Every request through the tunnel is refused while `door` is off, even with the right token.
   - `DoorThrottle` per address. After five wrong tokens from one address in ten minutes, that address waits ten minutes.
5. **Secrets never leave.**
   - No tool returns a `SecretStore` value, an `ai/credentials.*` file or the browser profile (`browser/`: cookies and
     logins).
   - File tools refuse `secrets/` and anything else `OperatorFiles.REFUSED` names. They resolve real paths (no `..`, no
     symlink out of `<data>`) and refuse a path that resolves outside `<data>`.
   - `desk_status` lists connections by provider, label, model and effort only.
   - **No path around it (K.2).** Anything that would run code with the disk in reach is refused under the operator:
     - turning Python on (`WorldPrefs`) or running a World's Python;
     - starting or resuming any run on a connection whose app has its own shell (Codex, as `BlindWork` knows it).
     Claude Code runs with its built-in tools off (`--tools=`), so it stays allowed. Without these refusals,
     "keys are never readable" would be false.
   - **The operator cannot widen itself.** `desk_set_prefs` refuses `OperatorPrefs` (`door`, `onlyClaude`, `port`) and
     `WorldPrefs`. The changes it may make to its own switches are to turn itself off and, on kai's word of 2026-12-08, to set
     Keep Neue running either way (`OperatorPatch.OWN`): kai had to switch it off by hand for an update. It names no program
     (the keeper starts the app's own executable); what it adds is that Claude can make the app, and this server, come back
     after a crash or a sign-in. It is said in a note in the app, held by the target lock, and kai changing it back makes it
     kai's for 30 days.
6. **Everything is written down.**
   - Every call goes to `<data>/operator/log.jsonl`: time, door (here/tunnel), address, tool, a short input (a file write's
     content is counted, not kept), ok or failed, and milliseconds.
   - Add `operator` to `InboundPath.DEVICE_FOLDERS`, so it never syncs and a restore never brings it.
   - A new client's first call is also a `DiagnosticLog.event`.
   - While a call came in the last two minutes, the bar shows **Claude** with the Ai mark beside it. Its menu has the last
     calls and **Disconnect**, which turns the switch off.
7. **As kai, and said so.** Where the app records who did something, an operator action is recorded as `operator`:
   - a duel entry's `by` is the person's seat, with provenance `operator`;
   - a crew's asker is `operator:claude`;
   - a swarm Keep is `operator`;
   - a site publish note says "Claude, for kai".

   It passes every gate the person passes and no other. The engine's own refusals hold: the budget, `SleepGate`, `KeepGates`
   and `BlindWork`.
8. **Outside text stays in its envelope.** What the operator reads that came from outside the app (web, course pages,
   another device's files) goes through `Untrusted.wrap` as Ai's results do.

## 3. Tools

**K.1 is the read side alone**: the first release that faces the internet changes nothing. Read tools carry
`readOnlyHint`. K.2's operate tools carry `destructiveHint`, so kai's Claude app asks before each one. That matters because
any chat with the connector on can be steered by text it reads.

**Paging.** `McpServerCore` cuts every text result at `Compaction.RESULT_CAP` (16,000 characters), and clients cap MCP
output too. So each read tool pages:
- it returns at most 15,000 characters;
- it says what is left, and the `offset` or `cursor` that continues it.

A picture is a JPEG, at most 1280 px wide.

Read (K.1):

- **`desk_status`:**
  - the app's version and OS, uptime, memory and the data folder;
  - every connection (provider, label, model, effort), the panel's connection, and agents' routes resolved;
  - what runs now: crews and their tasks (state, role, connection, model), campaigns, studies, schedules, the swarm's state,
    open dialogs, the page in view;
  - the last ten ends with their reasons.
- **`desk_files`:** a listing under `<data>`. It takes `path`, `depth` (≤ 4) and `glob`, and gives each file's size and
  modified time. Refused folders are named but never opened.
- **`desk_read`:** a file under `<data>`. It takes `path` and `tail` (lines), or `offset` and `limit`, plus `grep`. It
  pages as above. A picture comes back as an image; any other binary is refused with its size.
- **`desk_log`:** the app's log (`logs/neue.log`, then `neue.1.log`), tail and grep. A convenience over `desk_read`.
- **`desk_runs`:** a crew, campaign or study by id: its log folded to tasks, ends, reasons, models, spend and transcripts'
  paths. With no id, the last twenty of each.
- **`desk_screenshot`:** the window as it is now, as a JPEG in MCP `image` content, at most 1280 px wide.
  `McpServerCore` gains a constructor flag to emit `ToolResult.pictures` as image blocks. The CLIs' own servers leave it
  off, so nothing changes for them.
- **`desk_prefs`:** `NeuePreferences` and `AiPrefs` as JSON.

Operate, as kai (K.2):

- **`desk_action`:** any `DeskAction` by name, `PERSON_ONLY` included, run on the main thread as a key press would.
- **`desk_ai_tool`:** any of Ai's tools by name and input, through `AiHost` with an `OperatorRun` in the coroutine context.
  `AiHost` answers it as the person: no ask-first dialog, the person's tiers read as Allow for that call. It is logged.
- **`desk_set_prefs`:** a JSON merge-patch into `NeuePreferences` or `AiPrefs`. It is decoded whole before it is applied, so
  a wrong field is refused, not half written. Synced fields sync as usual.
- **`desk_crew`:**
  - `start` (a brief, a `RunProfile` preset or profile, a budget);
  - `stop`, `resume`, `answer` (the Questions tray), `keep`, `hold` (drafts).
  - It goes through the same functions the person's buttons call.
- **`desk_update`:** checks for the newest `neue-v*` and installs it through the app's own updater (`NeueUpdates`),
  unattended and with a way back (§3½). It says what it will install first: `confirm: true` installs.
- **`desk_restart`:** closes and reopens the app. Desk only, through the same launcher the updater uses.
- **`desk_note`:** a note in the app from Claude ("Claude: …"), shown like any note and kept in the operator's log. It is how
  Claude advises kai in the app itself.

The server's `instructions` describe the desk, the data folder's layout (`<data>/logs`, `ai/crews/<conversation>/
log.jsonl`, `ai/traces/<day>.jsonl`, `ai/swarm/…`), and the laws above.

## 3½. Unattended (K.1 and K.2)

kai wants the loop to run without them:
1. Claude diagnoses through the connector.
2. Claude fixes and ships through CI and a release.
3. Claude installs the release on the desk.
4. Claude checks the new version through the connector.

Each step must come back by itself.

- **K.1: the operator returns after every restart.** With the switch on, the server starts at launch from the app's
  lifetime (`NeueEffects`). With the door on and a tunnel token kept, the shared tunnel starts at launch too. A tunnel that
  ends is restarted with backoff, and each restart is written to `DiagnosticLog`. At each start the server writes
  `<data>/operator/alive.json` (version, time).
- **K.2: `desk_update` installs unattended, with a way back.**
  - Windows already installs in place: the MSI is per-user, `msiexec /passive` needs no click, and the script
    `handOffInstaller` writes starts the new build.
  - `desk_update` waits for running crews, campaigns and studies to reach a step, or refuses with what is running unless
    `force`. They resume after the restart, as O.2b already allows.
  - It keeps the version it replaces: the installer it came from is kept in `<data>/updates/`.
  - The script gives the new build 120 seconds to write `alive.json` with the new version. If it does not, the script
    uninstalls it, reinstalls the kept one and starts it. That outcome is written to `<data>/operator/update.log`, which
    the old version reads and says on the connector.
  - The Mac's in-place swap (`MacInstall`) gets the same check.
- **K.2: Keep Neue running.**
  - A switch in the section, off by default. It registers a per-user Windows scheduled task, with no administrator: start
    Neue at sign-in, and start it again within ten minutes if it is not running. On the Mac it is a LaunchAgent.
  - Turning the switch off removes it.
  - This is the only way the operator survives a crash with nobody there.
- **The loop's driver is a scheduled session.** Once kai adds the connector at claude.ai, a scheduled task with that
  connector granted (`create_trigger`'s `connectors`) can run a fresh session on a schedule. That session reads the desk,
  diagnoses what failed, fixes, ships, installs and checks. kai sets it up, or asks for it.

### Crashes, kept and answered (kai, 2026-12-04: "in the event of a crash, how can you restart it and recover then debug autonomously?")

The app already keeps the last trace (`crash.txt`, shown on the next launch) and the diagnostic log, whose missing "closed"
marks an end it could not catch. That is one crash, read by a person. kai wants every crash restarted from, kept, and
fixed without them. Four parts, none a new program:

- **K.1: the crash journal.**
  - Every crash the app catches is also written to `<data>/crashes/<time>.json`. It holds:
    - the trace, the version and the system line;
    - the page in view and what ran (crews, studies, the duel);
    - the diagnostic log's last 200 lines.
  - Its **fingerprint** is the exception's class and its first frames in our own packages, line numbers left out. So the
    same bug on two versions is one entry.
  - A launch that finds the last log without "closed" and no journal entry for it writes one of kind `unclean`.
  - The JVM's own fatal errors are kept too: the installers pass `-XX:ErrorFile=<data>/crashes/hs_err_%p.log`.
  - The journal is device-only, joins `DiagnosticBundle.files`, and keeps the newest 200.
- **K.1: `desk_crashes`.**
  - With no input, it lists the fingerprints: first and last seen, count per version, and status (new, fixed in vX,
    back in vY).
  - Given a fingerprint, it returns the newest entry whole, paged.
  - The status is computed, never written. A fingerprint is "fixed in vX" when release X's notes name it
    (`Fixes crash <fingerprint>`), and "back" when it recurs on X or later.
- **K.2: restarted without anyone.**
  - Keep Neue running (above) starts the app again within ten minutes.
  - A relaunch after a crash shows the trace as a note, not a screen that waits for a click, so the operator and running
    work come back.
  - Three crashes within an hour of an update roll the update back, as the 120-second check does.
- **The loop answers it.** The scheduled session (above) starts each run with `desk_crashes`. For a new or returned
  fingerprint it:
  1. reads the entry and the log;
  2. writes a failing test where the bug can be reached from a test;
  3. fixes it and ships a release whose notes name the fingerprint;
  4. installs it with `desk_update`;
  5. watches the next runs for the fingerprint.

  Anything it cannot reproduce it says in `desk_note` and to kai, never claiming a fix.

## 4. Settings › Claude at your desk (desk only)

- **Let Claude work in this app:** the switch, with one line on what it allows ("everything you can do, except reading
  keys").
- **On this computer:** the address, the token (Copy, Regenerate), and the `claude mcp add` command (Copy).
- **Through your door:**
  - the switch;
  - the hostname typed once (`desk.labrynth.info`);
  - the steps in Cloudflare (a published application route in the same tunnel, Service URL `http://localhost:<port>`);
  - **Only Claude's servers** (on);
  - **Test**, which knocks from this computer out and back in, as `LoungeProbe` does, and says what is wrong;
  - the claude.ai steps (address, header).
- **What Claude did:** the last fifty calls from the log, newest first.

Android: the section is not shown, and there is no server.

## 5. Not in K.1

- An OAuth sign-in for the connector (the static header is supported on every plan).
- Driving the window by pointer and keys (the screenshot plus actions cover it).
- Starting the app when it is closed (Claude Code on the PC can).
- The phone as an operator.

## 6. Proving it, and the release

- **A real client before a release.** Claude Code is installed in the build sandbox. Start the real server in a test or a
  `main`, then point `claude mcp add --transport http …` at it. `claude mcp list` must say Connected, and its tools must
  be listed. Also send the scripted JSON-RPC flows through the real HTTP stack, with the tunnel's headers and without.
  Otherwise the first real test is on kai's PC, and it costs a version number.
- **K.1 ships desktop only** (`neue-v*`); nothing changes on the APK. The release notes say:
  - what it opens;
  - that it is off until turned on;
  - the steps for both doors.

  `OldDataTest` gains `OperatorPrefs` absent → off.
- **K.2 changes laws.** In the same commit, CLAUDE.md says where the operator is the exception (site, `PERSON_ONLY`, a
  crew's Start, Keep), on kai's word of 2026-12-04. Otherwise a later session would "fix" the exception.

## 7. The way to Claude reading the desk itself

1. Release K.1, and kai installs it.
2. kai sets up the tunnel, which is not set up yet: install `cloudflared` and create a tunnel in Cloudflare (Networking › Tunnels).
   Paste its token in Settings › Lounge, then add the `desk.labrynth.info` hostname.
3. kai turns the operator and its door on, and runs Test.
4. kai adds the connector at claude.ai › Customize › Connectors.
5. kai starts a **new** session. Connectors are read when a session starts, so a session that is already running never
   sees one. Whether a session made by `create_session` inherits a claude.ai connector is to be tried, not assumed.

## 8. The loop's connection (`docs/operator/REDTEAM.md`, 2026-12-07)

kai: "Claude should be able to also let Ai message Claude back autonomously … proper turns between them." The red team is
`docs/operator/REDTEAM.md`. What it has built so far:

- **Claude's words are Claude's (S1).** A turn Claude sends into one of Ai's conversations is marked:
  - `ChatTurn.by = OperatorWords.BY`, and its words are led by `OperatorWords.LEAD`.
  - It is never `personWords`, so it is never evidence, never reflected into memory, and never "Person:" in a summary.
  - An agent's brief is marked `agent:<parent>` the same way.
  - A slash command in Claude's words is never run.
- **An operator write is judged on its own evidence (S1).** `desk_ai_tool`'s `scope` names a scope. Ai's tools answered
  under that scope in the last six hours prove its numbers (`OperatorEvidence`, `OperatorRun.evidence`), and nothing else
  does. One reader, `ownProofTurns`, serves every caller.
- **Cheap reads (S2, S3).**
  - `desk_runs brief:true` gives one line per task.
  - `desk_guide` reads the guide as words, a page of whole blocks at a time.
  - `reader_guide read_chapter` pages too. A written chapter is rewritten whole only with the `base` its read's last page
    gave. `replace_block` changes one block. `add_section` (IMPROVEMENTS #73) puts a new section after a named one with
    that `base` alone, sending none of the chapter back; it is checked on the chapter it makes, and what the chapter
    already held — a number, a problem, a sentence said twice before the check existed — passes again, while what the new
    section gets wrong or says again is refused. A whole rewrite and the prose pass carry the chapter's repetitions the same
    way, never one more copy.
  - A long `desk_ai_tool` answer is paged (`page_of`), never cut in the middle.
- **The inbox (S4a).**
  - The app's own code says what Claude must hear: a crew's end, a task ended short of done, a tray question, a crash or
    an update found at launch.
  - It is kept in `operator/inbox.jsonl` (`OperatorInbox`).
  - `desk_inbox` reads it after a cursor. `desk_wait` is the long poll: 240 s here, 50 s through the tunnel, under
    Cloudflare's 100 s.
  - `desk_hello` names the contract's version (`OperatorTools.CONTRACT`) and the limits.
- **Retries and hangs (S4b).**
  - Every operate tool takes `request_id`, and the same id within a day runs nothing again (`OperatorRequests`).
  - `desk_update confirm` is a job, one at a time, that checks again before installing.
  - Operate calls wait at most 20 s for the window.
  - `desk_crew start` is refused while a crew works.

- **Ai's word to Claude (S5).**
  - `tell_claude {kind: done | stuck | decision | disagree | finding, words ≤ 600}` is Ai's tool, offered only while the
    operator is on, on the desk, to the panel's conversation and a crew's root. It has no field for an action, a tool or an
    argument.
  - The envelope is code's: `from` ("ai:<conversation>/root"), `about` ("crew:<conversation>"), `taint` (the root's outside
    reads, the reports it read, the provider's own web it ran), `thread` (from the person's latest words), `hop`, `deck`,
    `print`, the model, and what had changed. Claude reads the words inside `Untrusted.wrap`.
  - `ChannelGovernor` judges each one against what the inbox keeps: 40 a day from all of Ai, 6 an hour from one
    conversation, a stop after 3 exchanges of a thread that moved nothing (no more kept than before them; how many turns a
    thread has had is no limit, kai, 2026-12-28),
    and a pause while the last day's use is over twice the six days' average. A refusal is a notice once an hour of its kind,
    never Ai's words.
- **The target lock (S5).** From its posting until Claude reads it (kai, 2026-12-08; it was 30 minutes after the read before), an Ai message holds what it is
  about: a Keep, a tray answer, a resume or open on its crew, a swarm keep on its campaign or deck are refused, and a crew's
  Start, kai's own moves (`PERSON_ONLY`), an update that installs and a restart are refused while any holds. Stop, hold, undo
  and notes stay open. After the read, a Keep on what a message was about needs Claude's own read of it (`desk_runs` with
  its id, or `desk_read` of its log) logged after the message. A refusal says `[refused_lock]`, and the log keeps the code.
  `desk_restart`'s reach is `UNATTENDED`, as an update's install is, not `ALWAYS` (the review of G2, H): a restart is the
  loop's way back with nobody there, so a message nobody reads holds it two hours at most rather than for ever, and a read
  one for its window as any change.
  **A refused call hands over what holds it** (IMPROVEMENTS 68, 2026-12-08: kai's PC was updated 1.2.21 → 1.2.22 under a
  connected Claude whose tool list, fetched on 1.2.21, had no `desk_inbox`; an unread message then held every change without
  end). An operate call the lock refuses carries the messages of Ai's no reader has read, oldest first and up to 10,000
  characters (`OperatorLock.handOver`), each in its envelope as `desk_inbox` says it (Ai's words in `Untrusted.wrap`), and
  they are kept as Claude's read by id and time through the same path `desk_inbox` records one
  (`OperatorCenter.lockHandingOver` → `delivered`). The window runs from that read; the call itself is not made, since it was
  asked before they were read (`OperatorLock.handedOver` says what holds now, or that nothing does and to make it again). The
  code's words come first and run past the 200 characters the log keeps of a refusal, so none of Ai's words is copied there.
  `lockRefusal` stays a judgment that reads nothing. `desk_read` of the inbox's file stays refused: one door to Ai's words.
- **A session is stamped with its tool list (IMPROVEMENTS 68).** The operator's server gives an `Mcp-Session-Id` at
  `initialize`, stamped with the print of the tool list (`McpServerCore(sessions = true)`, `listPrint`: FNV-1a of
  `tools/list`'s answer; the CLIs' servers keep none). A request of a session begun, or last listed, on another print — a
  session kept across an update — is answered as events: `notifications/tools/list_changed`, then its answer, until the
  session lists again; its first tool result says so in words. `listChanged` is declared true. A session id is never
  refused (no 404): it lets nobody in, and Anthropic's documentation does not say a client starts again after one. What the
  server cannot know: a client that sends no session id, or one that serves a list from its own cache on a new session.
  What Anthropic documents (read 2026-12-08): Claude Code fetches the list again on the notice (code.claude.com/docs/en/mcp,
  "Dynamic tool updates"); on its v2 runtime, which cloud and Remote Control sessions' connectors use, the notice comes from
  servers on protocol revision 2026-07-28 over a stream it holds open — this server answers 2025-06-18 and older, which v2
  connects to as v1 did; claude.ai's own connector pages say nothing of the notice, of sessions or of a 404. So the notice is
  a courtesy, and the refusal's handover is what never leaves a stale client stuck.
- **Widened by kai on 2026-12-08:** a crew's write from outside the app is Claude's to keep once Claude has read it; unverified, it is journalled "read, not verified" and rests on no proof. A Heavy Swarm draft and a conversation the desk does not know stay as below.
- **A write from outside the app is Claude's to keep only when verified (K6, kai, 2026-12-07; the rule as first built).** `OperatorKeep` judges a
  tainted crew write or Heavy Swarm draft by code:
  - a guide entry needs every number backed by a CHECKED ledger proof from the app's own tools, on the deck as it is;
  - a playbook entry needs a current check (`Play.trust`), or for a draft, an engine run that passed on this version of
    the deck;
  - prose, a removal, notes, a web's memory or a code file is never verified;
  - Claude must have read the crew or campaign after the write.

  Otherwise the write is kai's own Keep, and the refusal (`[refused_law]`) says what would verify it. The Keep keeps its
  proofs in the write's `why` or the journal's.
- **`because` (E5).** Each operate call's log line names the inbox messages read since the operate call before it.
- **Root taint (X2).** The crew's root is a task in the taint, and a spawn or a note carries its sender's taint.

- **Turns (S6).** `desk_ai_say {words, conversation?, new?}`:
  - It writes Claude's turn, marked and led, into the conversation open in the panel (never switching it under kai) or
    a new one. It never takes the person's draft or attached pictures (`sendTurn`).
  - Ai answers under the person's own tiers and asks. Its answer reaches the inbox as `ai_reply` with `replyTo` (the turn's
    time) and its first 480 characters; the rest is read from the conversation's file.
  - Refused while Ai answers (`[busy]`), and when the answer could not be delivered (`ChannelGovernor.mayTurn`:
    rates, no change).
  - The person speaking there closes Claude's thread, said in the inbox.
  - The panel shows Claude's turns under "Claude, for you".
- **Crews that keep going (G1; IMPROVEMENTS #1, #12, #14).** When a profiled crew's root ends an answer with budget left,
  `CrewCarryOn` cues it again. That happens while its own plan (`todo_write`) or the profile's `parts` have an open item,
  or when it ran out of rounds.
  - The profile's `rootSteps` sets the root's rounds; overnight is 200.
  - The cue is the app's turn (`by = "app:crew"`). The chat shows it as the app's line, never the person's words.
  - Cueing stops after a Stop or an error, past the budget, after 3 cues that changed nothing, and at 40 cues. The reason
    goes to the log and the inbox.
  - `desk_crew start` takes `parts` (contract 5).
  - `desk_crew start` reads its profile as kai's Start reads the dialog (`CrewForm.read`, 2026-12-08): Study is the deck open
    in the builder and its web's notes, and with no saved deck open it is refused in the dialog's words. A study crew on
    kai's PC had been given Study with no deck, a scope naming nothing, so every write and even `reader_guide`'s outline were
    refused. The answer and the root's brief say what it may change (`RunProfile.mayChange`), and that its writes and its
    agents' are kept for kai's review.
  - A profiled crew's root writes into the crew's review as the task `root` (kai, 2026-12-08: "I want it all to be
    autonomous"; `CrewReviews.wroteRoot`, AiHost's root path, the snapshot before and the undo after as an agent's): a Keep or
    Undo row, and a write after the root read outside waits for a Keep, which Claude's Keep takes once Claude has read it (K6, as widened).
    Never Claude's own call through desk_ai_tool, and a conversation with no crew is as it was.
  - A crew taken up after a restart has its root cued again when its conversation is the panel's and idle. Otherwise
    Claude is told.
- **Seeing the window (S7).**
  - `desk_tree` reads the window's accessibility tree through Java's own accessibility API, on the window's thread
    (`WindowSight`). That is what a screen reader reads, which Compose builds from the kit's semantics (a control's
    `Modifier.cursor` label is its name). It lists roles, names, states and boxes in the window's pixels, with the quiet
    wrappers folded (`SightTree`). `under` keeps one part. There is no offscreen render and no second tree over the live
    holders.
  - `desk_screenshot` takes `crop` (the window's pixels; a small part comes back at its own size), gives every picture an
    id, and `compare_to` an earlier id says what moved, as regions in the window's pixels (`ShotCompare`, 16-pixel cells,
    a tolerance for JPEG's noise). The last six are kept in memory only.
- **The review of G2 (2026-12-08).**
  - **The 30-day law reads a deck by card.** Every change Claude's hand makes to the open deck — Ai's `edit_deck`, `undo`
    and `run_action` UNDO/REDO under an `OperatorRun`, `desk_action` UNDO/REDO, `delete_deck` — is read as the deck before
    and after against kai's decided proposals (`OperatorDeckLaw`, `DecisionLaw.deckChange`): add, remove, set and move by
    card identity, never by spelling. `new_deck` and `import_deck` reverse nothing. A decision stamped in the future is none.
  - **Claude's settings changes are kept as applied** (`operator/settings.json`, `ClaudeSettings`, 30 days by date, device
    only), and Ai's `set_setting` under an `OperatorRun` goes through the same check as `desk_set_prefs`.
  - **A model's words in a computed answer are one quoted line** (`OneLine.quoted`): a decision's `what`, the digest's
    reasons, a crew notice's title.
  - **What the desk does not know is Claude's to weigh** (decided as (b), 2026-12-08). A conversation not begun on this desk
    (no `@desk` in `outside.json`, or begun before this build) or one that arrived by sync is `Unwatched`, a value of its own,
    never one of the taint's sources. Only Claude reads it, beside the real reads (`CrewReviews.forClaude`): the envelope of
    Ai's messages, a turn's hold, the operator's Keep (`OperatorKeep.crewWrite`'s `unknown`). Crew review and Heavy Swarm
    read real reads alone, as on 1.2.20. A record that cannot be read is tainted for every reader, left as it is. Start fresh
    carries both, each as itself. Every conversation the app makes here is marked at once, before anything can spawn:
    `AiState.begin` (in memory, then the record), a Heavy Swarm unit, a schedule. Only an answer in a thread Claude opened
    (`opened`, stamped by code) holds the lighter way.
  - **A turn holds from its acceptance.** `desk_ai_say` writes a wordless `ai_turn` by code before Ai answers; it holds
    until the answer is read, or the code's `ai_turn_end` (refused, failed, the person spoke, the app closed), kept in Ai's
    store where the lock looks, is read.
  - **Check-ins.** Any call stamps the reader it names; a missed check-in stays as a note until dismissed, said once a miss
    across restarts (`operator/checkins.json`).
  - **The update's check asks for the server.** With the operator on before an update, the script waits up to 180 s for
    `alive.json` with the new version and `serverAt`; with it off, the version alone. A script waits on the old process by
    its image and pid, never a pid reused.
  - **The tunnel.** A door that joins hears every connection up; a drop that names no connection changes nothing.
- **Paired measures (checkpoint 3, AUTONOMY §4.4).** `desk_measures` (contract 9) reads each change the loop makes against records it
  never writes (`PairedMeasures`):
  - each release against the one before: crashes per launch from the crash journal, and Ai's failed runs, refusals and
    spend per run from the traces, over the hours it ran here (`RunHours`, `operator/hours.json`, kept by the diagnostic
    minute line alone);
  - each deck's exam, sitting after sitting, beside its playbook's size;
  - the people's games by the deck's version (games Ai logged never count).

  Every number carries its count and a 95% range, and below its count (10 launches, 20 runs, 10 positions, 8 games) it is
  "unmeasured". No model's words are read. The digest carries the newest release's line.
- **One-tap feedback (checkpoint 3, AUTONOMY §3, A1 and A14).** kai's good, not good or not now on what the loop made — a
  crew's write (`crew:<conversation>/<n>`) or a Heavy Swarm decision (`swarm:<campaign>/<n>`) — kept in
  `ai/feedback.jsonl`, a line a tap, synced and merged by id (`ConflictRule.FEEDBACK`); the newest tap on a target is kai's
  word. It is kai's alone: the desk's controls and the phone's signed tap (`RemoteMessage.Feedback`, signed over the
  change as the phone showed it) write it through `FeedbackStore`, and no Ai tool, action or operator path does
  (`FeedbackLawTest`). Claude reads it (`desk_feedback`, contract 10); a tap is a word, never a Keep. After seven
  days without a tap the digest says how long it has been (A14), and holds the loop to nothing (kai, 2026-12-28).
  The controls, plain kit ones in places that already were (for neue-ui's restyle): the chat's crew review rows
  (`AiChat.kt` `CrewReviewRows`: Good, Not good beside Keep and Undo), the advisor's journal rows (`SwarmJournalDialog.kt`
  `EntryRow`: Good, Not good beside Undo, Keep and Agree), and the phone's waiting changes (`RemotePanel.kt` `Reviews`:
  Good, Not good beside Keep and Undo).

## 9. In the Rust app

What this file says of the connection is as true there: the same tools, contract, laws and files. Where it names Kotlin's own parts:

| Here | There (`rust/crates/`) |
| --- | --- |
| `core/operator/`, `core/ai/operator/` | `neue-core/src/operator/`, `neue-core/src/ai/operator/` |
| `neue/operator/`: `OperatorCenter`, `OperatorServer`, `OperatorHost`, `OperatorOperate` | `neue-operator/src/`: `center.rs`, `server.rs`, `tools/`, `operate/` |
| `AiClaudeTools.kt`, `AiClaudeTurns.kt` | `neue-pages/src/tools/claude.rs`, `neue-pages/src/ai/claude.rs`, `neue-operator/src/channel.rs` |
| `OperatorRun`, `ClaudeLine` | `tools::Operator`, `Caller::claude_line` |
| `OperatorSettings.kt`, `OperatorBadge.kt` | `neue-pages/src/pages/settings/operator.rs`, `neue-pages/src/operator.rs` |
| `OperatorLawTest`, `OperatorChannelLawTest` | `neue-operator/tests/law.rs` |

- **Until the switch** (`docs/rust/R8.md`) the preview has a port (47619), a name (`neue-desk-preview`) and a folder of its own, so both apps
  can be on at once.
- **`desk_tree`** is the page's own list of presses and words, not Java's accessibility: `text` where Kotlin says `label`, and beside each
  press its caption, its tip and why it is off.
- **`desk_status`** has no heap or JVM in its line of memory.
- **`tools/rewrite/operator-walk.sh`** walks both apps as they really run and lays their answers side by side.
