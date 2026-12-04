# Release notes — the provider mix (for neue-v1.2.15 / v1.4.92)

*kai, 2026-12-04: "make sure our provider choices are vast. the candidates are deepseek, spacex, and google gemini api. I also
want to be able to mix these together, so I can have claude CLI as advisor/orchestrator/decision maker and agents be
deepseek, for example. These should all be able to be configured before a run."* ("spacex" is xAI's Grok API.)

**Not verified against the real APIs.** No DeepSeek, Gemini or Grok key was available while this was built. Each of the three
wires is tested by a scripted two-round tool call, not by a live one. `ProviderLiveTest` makes a real two-round tool call on
each when its switch and key are set (`NEUE_LIVE_DEEPSEEK` / `NEUE_LIVE_GEMINI` / `NEUE_LIVE_XAI`, with `NEUE_DEEPSEEK_KEY` /
`NEUE_GEMINI_KEY` / `NEUE_XAI_KEY`). Run it before relying on a provider for a long run.

## New: DeepSeek, Gemini and Grok as agents

- **DeepSeek.** An agent's second tool round used to fail: DeepSeek refuses (400) a request with tools that does not send each
  earlier answer's reasoning back. The app now keeps DeepSeek's `reasoning_content` with each of its answers and sends it back,
  to DeepSeek alone, on every assistant turn of a request that carries tools. A turn DeepSeek did not write (another
  provider's, or one kept before this build) is sent an empty one: its documentation does not say what such a turn should
  carry, so this is a choice, to be confirmed by a live run.
- **Gemini.** Gemini 3 and 4 refuse a function call sent back without its thought signature. Its documentation says that
  must happen, but does not show where the signature sits in the OpenAI-compatible shape. So the app does not assume a
  place: any key Gemini puts on a tool call beyond the standard ones, and any it puts on the message, is kept as it came and
  sent back verbatim on that same call, to Gemini alone. Read from the live docs (aistudio.google.com/docs/openai and
  /docs/thought-signatures, 2026-12-04). Gemini's own documented dummy signatures (for calls it did not make) are not sent,
  because their place in the OpenAI shape is not documented either. Gemini checks signatures only in the current turn,
  since the person's last message, so a conversation that moves to Gemini starts a turn of its own.
- **Grok (xAI)**, the preset renamed from "xAI" (key page console.x.ai). Its reasoning models refuse `presence_penalty`,
  `frequency_penalty` and `stop`; the app never sends them, nor `reasoning_effort`, and a test holds that.
- **A conversation that changes provider** sends each provider only what it wrote itself.
- **Prices**: DeepSeek's and Grok's own APIs are priced at their list rates, read 2026-12-04, peak rates for DeepSeek, and
  Grok's whole request at the higher rate from a 200k-token prompt. Only on their own hosts: the same model elsewhere bills
  its own rates.

## New: mix them in a crew

- **Workers** (agents that write) have a route of their own, beside scouts and advisors. Each kind of agent may run on any
  connection, with a model chosen from that connection's own list. The presets send workers where they send scouts.
- **A preset on another maker's connection** (Balanced, Best, Cheapest name Claude's families) now runs on that connection's
  own model and says so, instead of refusing the agent. On a Claude connection a family it does not offer is still refused.
- **The crew's start dialog** shows the orchestrator, the panel's connection that decides and hands out the work, and
  changes it. It edits each kind of agent's route right there. These are your clicks: Ai's proposal never fills them.

## New: Heavy Swarm's start card says who decides and who writes

- **Decides** (the planner and the advisor) and **Writes** (the units): each lists your connections in order, each on or
  off, with an optional model from its list. Your example takes a click each: *Only* on Claude Code under Decides, *Only* on
  DeepSeek under Writes. The default is as before: the panel's first, then the rest.
- With an order you set, the advisor is chosen from it alone, so DeepSeek never ends up deciding. The planner runs on its
  step's model. Inside a campaign an agent's route never moves a unit off the order's connection.
- Grok, Kimi (Moonshot) and MiMo (Xiaomi) count as their own makers, so two advisors of different makers are found right.
  The card says when every advisor is of one maker: then a draft written from outside sources waits for you.

## Changed for everyone

- Settings › Ai › Remote says a paired phone reaches the computer away from home when *Also through your door* is on.

## Stored data

- **Saved conversations** gain defaulted fields: a turn's provider, DeepSeek's reasoning and the provider's own keys, and a
  tool call's own keys. Older conversations read with none; an older build reads a new one and ignores them
  (`OldDataTest.aSessionFromBeforeTheProviderMixReads`).
- **A campaign** gains `ordersSet` (default off): a campaign made before keeps choosing its advisor as it did.
- No preference, schema or deck-file change.
