# Release notes fragment — Claude at your desk, K.1 (`claude/operator-k1`)

*Desktop only (`neue-v*`); nothing changes on the APK. `docs/phases/K.md`, `NEUE.md` §4Ω.*

## New: Claude at your desk (it only reads, for now)

Claude — in claude.ai or Claude Code — can read this app on this computer, to find out, for example, why an overnight crew
stopped part way. It is **off until you turn it on** in Settings › Claude at your desk.

**What it opens.** A small server inside Neue on this computer, at `http://127.0.0.1:47617/mcp`, that answers only with your
token. Claude can:
- see the app's state: version, memory, your Ai connections (never their keys), what runs now and the last runs that ended,
  with why;
- list and read files in the app's data folder (never your keys, the study browser's logins or the command-line apps'
  folder);
- read the app's log, and each crew, Heavy Swarm campaign and course study, task by task;
- take a picture of the window;
- read your settings.

It changes nothing. Every call is written down in Settings › Claude at your desk › What Claude did, and while Claude is
connected the bar says **Claude**; its menu has **Disconnect**.

**On this computer (Claude Code).**
1. Settings › Claude at your desk › turn on **Let Claude work in this app**.
2. **Copy the line** and paste it in a terminal:
   `claude mcp add --transport http neue-desk http://127.0.0.1:47617/mcp --header "Authorization: Bearer <token>"`.
3. Start a new Claude Code session.

**Through your door (claude.ai).** It uses the Cloudflare tunnel the Lounge uses (its token in Settings › Lounge); one
tunnel serves both, and closing the Lounge never cuts Claude off.
1. In Cloudflare Zero Trust › Networks › Tunnels › your tunnel › Public Hostname, add `desk.labrynth.info` (or another name),
   service HTTP, URL `localhost:47617`.
2. In Settings › Claude at your desk, turn on **Through your door** and type the hostname. Leave **Only Claude's servers** on:
   only Anthropic's connector range (160.79.104.0/21) is let in.
3. Press **Test**: it knocks from outside and says what is wrong if it does not come back.
4. In claude.ai › Customize › Connectors › Add custom connector: address `https://desk.labrynth.info/mcp`, request header
   `Authorization` with `Bearer <token>`.
5. Start a new chat: connectors are read when a chat begins.

**Regenerate** the token in Settings to shut every client out at once. Five wrong tokens from one address make it wait ten
minutes.

## Stored data
- A new preference, `operator` (`on`, `door`, `onlyClaude`, `port`, `hostname`): this device's own, never synced; absent, it
  reads as off.
- A new folder, `<data>/operator/`, with `log.jsonl` (every call): this device's own, never synced, never restored.
- A new secret, `operator:token`, kept with the app's other secrets.
- The schema and the deck file are unchanged.
