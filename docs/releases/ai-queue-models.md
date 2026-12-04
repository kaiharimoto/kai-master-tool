# Release notes — queued messages, which model, why a run ended

*kai, 2026-12: "i should also be able to queue messages while the ai works without interrupting like how claude currently
works"; "It's not clear which models I'm using, and I can't choose fable 5.2 as my orchestrator"; an overnight crew "failed
part way and I don't know why".*

Both tracks: the desktop and the APK see the queue and the model names (`neue/sharedMain`, `:core`).

## Queue messages while Ai works

- Enter or Send while Ai is answering **queues** the message (words and pictures) instead of doing nothing. The queue stands
  above the message box: each message on a line with **Edit** (back into the box) and **Remove**.
- **Read at the next step, like Claude Code.** On an API connection (Anthropic, OpenAI-compatible) the words go with the next
  tool results, marked as written by you while it worked. A message with pictures waits for the answer, on every connection. On **Claude Code** they are written to its input as it works and
  taken at its next step — tried for real on Claude Code 2.1.336. On **Codex** they are sent when it finishes (it reads its
  prompt once), and the queue says so.
- What is still queued when the answer lands is sent as the next message.
- **Stop** (the button, or **Esc** in the message box while it works) puts every queued message back into the box, in order,
  pictures and all — during a summary too. A command such as `/catmode` sent while it works runs at once.
- The chat shows queued words as yours, "Read while it worked", where Ai read them.
- The duel log's box is not queued: a cue carries the table as it stands when sent.

## Which model

- Models are said by name: "Fable 5.2", "Opus 5.5". Claude Code's choices are its aliases — `default`, `best`, `fable` (the
  newest Fable: 5.2 on Claude Code 2.1.321+), `opus`, `sonnet`, `haiku`, `opus[1m]`, `sonnet[1m]`, `opusplan` — and the full
  ids `claude-fable-5-2`, `claude-opus-5-5`, `claude-sonnet-5-5`, `claude-haiku-5-5`, each with what it means. A line says that
  Fable on a Pro or Max plan may draw on usage credits.
- What **Default** means is said for each provider.
- **The crew start's Orchestrator** has the model picker under it: choose Fable 5.2 there. It changes the connection's model,
  as quick settings does.
- Anthropic connections prefer Fable 5.2 among the Fable models.
- **The model that answered**, as the provider says it, is shown in the panel's head when it differs from the setting (an
  alias resolved, a fallback), beside each crew agent ("on Claude Code · Fable 5.2"), kept in each run's trace, and listed in
  the Diagnostics file with every connection's provider and model.

## Why a run ended

- Every crew agent's end goes to the app's log (Settings › Diagnostics): the crew, the agent and its role, the connection and
  model, how it ended and why ("Stalled: nothing for 10 minutes", "Stopped: its budget is spent", the connection's refusal).
- The crew's own end is logged too, and a crew that stops short of finishing puts up a note: "The crew stopped: …".
- A Heavy Swarm campaign's pause or stop says why in the same log.
- Reasons and names only: never a word of the conversation.

## Stored data

No preference, schema or deck-file change. New **defaulted** fields only, each read as empty from what older builds wrote and
passed over by older builds (held in `OldDataTest`):

- `RunTrace.served` (`<data>/ai/traces/<day>.jsonl`): the model the provider said answered.
- `CrewEntry.served` (a crew's `log.jsonl`, on `spent` and `ended` lines).
- `queued` on a tool result in a conversation (`<data>/ai/sessions/*.json`): the words you queued, read with that result. Never
  written when empty. An older build ignores it: it sees the results turn exactly as before (and does not show those words).

## Not verified

- The served model on OpenAI-compatible providers beyond the wire's tests (no live key here).
