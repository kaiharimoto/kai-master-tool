# Release notes — neue-v1.2.17 (desktop) and v1.4.93 (APK)

*After neue-v1.2.16 / v1.4.92.* Five things: the guide on your site fixed for phones and laid out for desks; messages you can
queue while Ai works; which model answered and why a run ended; Claude at your desk, which can read the app on this
computer (desktop only); and every crash kept.

## Fixed: the guide on the web (labrynth.info)

kai, 4 Dec: "no way to jump between sections on mobile … a formatting error … the decklist … as it should be in screenshots in
app … the layout should accommodate both".

- **Jump anywhere from a phone.** The head at the top of a chapter says **Contents**; tap it for every chapter and section,
  tap one to go there. **Close**, a tap off a line or Esc puts them away. The head comes back after every jump.
- **A desk layout.** From 800 px wide the page is laid out again on wider columns (six of 104), not the phone's column in the
  middle of the window. From 1232 px the contents stand in a column on the left, the chapter you are reading and its section
  set in Medium.
- **Under 400 px** the phone's page scales as one, so nothing scrolls sideways and every link stays on its words.
- **The deck list is the deck**, as the app's screenshot shows it: each role, then every copy as a printed card, then the Extra
  and Side Decks — on the guide's columns, so it matches the rest of the page.
- **No more overlaps.** A wrapped line name no longer runs into its note, nor a matchup's name into its plan, nor a title into
  what follows it. Long card names in the engine wrap with a hyphen instead of being cut with "…". A new test fails the
  build if any words overlap or anything runs past its edge.
- The PDF, the slides and the reader in the app share the deck list and the overlap fixes.
- Press **Settings › Your site › Update** to put the new page up.

## New: queue messages while Ai works

- Enter or Send while Ai is answering **queues** the message instead of doing nothing. The queue stands above the box, each
  message with **Edit** and **Remove**.
- **Read at its next step, like Claude Code.** On an API connection (Anthropic, OpenAI-compatible) your words go with the next
  tool results, marked as written while it worked; on **Claude Code** they are written to it as it works; on **Codex** they go
  when it finishes, and the queue says so. A message with pictures waits for the answer.
- What is still queued when the answer lands goes as the next message.
- **Stop** (or Esc in the box) puts every queued message back into the box, in order, pictures included — during a summary
  too. A command such as `/catmode` runs at once.

## New: which model, and why a run ended

- Models are said by name ("Fable 5.2", "Opus 5.5"), and Claude Code's aliases (`default`, `best`, `fable`, `opus`…) are
  explained where you choose them. An Ollama or OpenRouter model keeps its tag (`qwen2.5:14b`).
- **The crew start's Orchestrator** has a model picker under it: choose Fable 5.2 there.
- **The model that answered**, as the provider says it, is shown in the panel's head when it differs from the setting, beside
  each crew agent, in each run's trace and in the Diagnostics file.
- **Why a run ended**: every crew agent's end and the crew's own go to the app's log (Settings › Diagnostics) with the reason
  ("Stalled: nothing for 10 minutes", "Stopped: its budget is spent", the connection's refusal); a crew that stops short puts
  up a note. Reasons and names only, never a word of the conversation.

## New on the desktop: Claude at your desk (it only reads, for now)

Claude in claude.ai or Claude Code can read this app on this computer: its state, its files (never your keys), its log, each
crew, campaign and study task by task, a picture of the window, your settings, and its crashes. It changes nothing. **Off
until you turn it on** in Settings › Claude at your desk, where the steps are. Every call is written down there, and the bar
says **Claude** while it is connected.

- **On this computer:** turn it on, **Copy the line**, paste it in a terminal, start a new Claude Code session.
- **Through your door:** the Lounge's Cloudflare tunnel serves it too. Add a route `desk` → `http://localhost:47617`, turn on
  **Through your door**, press **Test**, then add `https://desk.labrynth.info/mcp` as a custom connector in claude.ai with the
  token as its header. Leave **Only Claude's servers** on.
- It starts again with the app after every restart and update, and restarts the tunnel if it stops.
- **Regenerate** the token to shut every client out at once.

## New: every crash is kept

- A crash now leaves a record in `crashes/` in the app's data folder: the trace, the version, the page you were on, what was
  running and the log's last lines. An end the app could not catch is noted at the next launch on the desktop, and a Java
  runtime report is kept with its environment variables taken out.
- The newest 200 stay on this device: never synced, never in a backup; they go in Settings › Diagnostics' file.
- Claude at your desk reads them, groups the same bug across versions, and says whether a release fixed it. From now on a
  release that fixes a crash says `Fixes crash <id>` in its notes.

## Fixed

- **A backup's restore no longer turns things on.** Ai World's Python, the Lounge's door, Mapper training, recording and Claude
  at your desk keep this device's settings when a backup is restored.
- **Your keys file is never written over when it cannot be read** (another program holding it, a file cut short). Before, a
  failed read was taken as "no keys" and the next key saved wiped the rest. A key that cannot be saved now says so in a note.
- **Pasting the tunnel's install line on Windows** (`cloudflared.exe service install eyJ…`) keeps only the token. Copy the
  command; don't run it. The steps follow Cloudflare's new dashboard (Networking › Tunnels, Routes › Published application).

## Stored data

The schema and the deck file are unchanged. New, all read as empty or off from what older builds wrote (held in `OldDataTest`):

- A preference, `operator` (`on`, `door`, `onlyClaude`, `port`, `hostname`): this device's own, never synced, never restored.
- Folders `<data>/operator/` (every call, the last start), `<data>/crashes/` and the file `<data>/updates/notes.json` (the
  release notes the updater read): this device's own, never synced or backed up.
- A secret, `operator:token`, with the app's other secrets.
- Defaulted fields: `RunTrace.served`, `CrewEntry.served`, and `queued` on a tool result in a conversation (an older build
  passes over it and does not show those words).

## Not verified

- A real crash in the running app writing its record, a native crash, a Windows junction under the data folder.
- The served model on OpenAI-compatible providers beyond the wire's tests; Codex mid-run (it waits for the end by design).
- The guide's reader in the app was not photographed (it shares the web page's layout code).
