# Phase K: Claude at kai's desk

*kai, 2026-12-04:* "I want to build a claude skill/connector/mcp to connect you directly to my master tool on my PC so that
you can diagnose, run, debug, and make improvements on my behalf. I tried doing an overnight run but it failed part way and
I don't know why. I want you to have access to everything and be able to operate it remotely on my behalf, also as an
advisor yourself." Then: "let's first build the mcp/connector so you can access those yourself."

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
- **Through the door.** kai's tunnel (the one the Lounge uses, `LoungeCenter.TUNNEL`) gets a second public hostname in
  Cloudflare's dashboard, for example `desk.labrynth.info` → `http://localhost:47617`. In claude.ai › Customize ›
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
   - No operator tool name is in `AiTools.all`, and `neue/ai` never references `neue/operator`.
   - No crew, study, swarm or panel run is offered an operator tool.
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

## 3. Tools (K.1)

Read:

- **`desk_status`:**
  - the app's version and OS, uptime, memory and the data folder;
  - every connection (provider, label, model, effort), the panel's connection, and agents' routes resolved;
  - what runs now: crews and their tasks (state, role, connection, model), campaigns, studies, schedules, the swarm's state,
    open dialogs, the page in view;
  - the last ten ends with their reasons.
- **`desk_files`:** a listing under `<data>`. It takes `path`, `depth` (≤ 4) and `glob`, and gives each file's size and
  modified time. Refused folders are named but never opened.
- **`desk_read`:** a file under `<data>`. It takes `path` and `tail` (lines), or `offset` and `limit`, plus `grep`. At most
  256 KB a call. A picture comes back as an image; any other binary is refused with its size.
- **`desk_log`:** the app's log (`logs/neue.log`, then `neue.1.log`), tail and grep. A convenience over `desk_read`.
- **`desk_runs`:** a crew, campaign or study by id: its log folded to tasks, ends, reasons, models, spend and transcripts'
  paths. With no id, the last twenty of each.
- **`desk_screenshot`:** the window as it is now, as a PNG in MCP `image` content, scaled to at most 1600 px wide.
  `McpServerCore` gains a constructor flag to emit `ToolResult.pictures` as image blocks. The CLIs' own servers leave it
  off, so nothing changes for them.
- **`desk_prefs`:** `NeuePreferences` and `AiPrefs` as JSON.

Operate, as kai:

- **`desk_action`:** any `DeskAction` by name, `PERSON_ONLY` included, run on the main thread as a key press would.
- **`desk_ai_tool`:** any of Ai's tools by name and input, through `AiHost` with an `OperatorRun` in the coroutine context.
  `AiHost` answers it as the person: no ask-first dialog, the person's tiers read as Allow for that call. It is logged.
- **`desk_set_prefs`:** a JSON merge-patch into `NeuePreferences` or `AiPrefs`. It is decoded whole before it is applied, so
  a wrong field is refused, not half written. Synced fields sync as usual.
- **`desk_crew`:**
  - `start` (a brief, a `RunProfile` preset or profile, a budget);
  - `stop`, `resume`, `answer` (the Questions tray), `keep`, `hold` (drafts).
  - It goes through the same functions the person's buttons call.
- **`desk_update`:** checks for the newest `neue-v*` and installs it through the app's own updater (`NeueUpdates`). It says
  what it will install first: `confirm: true` installs.
- **`desk_restart`:** closes and reopens the app. Desk only, through the same launcher the updater uses.
- **`desk_note`:** a note in the app from Claude ("Claude: …"), shown like any note and kept in the operator's log. It is how
  Claude advises kai in the app itself.

The server's `instructions` describe the desk, the data folder's layout (`<data>/logs`, `ai/crews/<conversation>/
log.jsonl`, `ai/traces/<day>.jsonl`, `ai/swarm/…`), and the laws above.

## 4. Settings › Claude at your desk (desk only)

- **Let Claude work in this app:** the switch, with one line on what it allows ("everything you can do, except reading
  keys").
- **On this computer:** the address, the token (Copy, Regenerate), and the `claude mcp add` command (Copy).
- **Through your door:**
  - the switch;
  - the hostname typed once (`desk.labrynth.info`);
  - the steps in Cloudflare (a public hostname in the same tunnel → `http://localhost:<port>`);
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

## 6. Release

Desktop only (`neue-v*`): nothing changes on the APK. The release notes say what it opens, that it is off until turned on,
and the steps for both doors. `OldDataTest` gains `OperatorPrefs` absent → off.
