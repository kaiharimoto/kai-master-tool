# Release notes — neue-v1.2.15 (desktop) and v1.4.92 (APK)

*After neue-v1.2.14 / v1.4.91.* Since `main` at c7eb88c2. Three things, on both tracks: the reader's guide in its new look
(kai's pick, frame A), DeepSeek, Gemini and Grok as agents mixed with Claude in one run, and the guide you choose on your own
site.

## Changed: the reader's guide has a new look

- **One family, three sizes.** The guide is set in **Instrument Sans** (SIL OFL), Regular and Medium only, at 12, 16 and 24:
  12 Medium names things (labels, "Computed", "New"), 16/24 is what you read, 24/32 is a page's subject, its one figure, a
  step's number. No monospace and nothing heavier than Medium. Characters the family lacks (☆ ★ ● ≥ ½) are set in Inter,
  character by character, and Inter goes into a file only when it needs one.
- **A grid of columns and lines.** The phone page is still 400 × 866, 1 pt to 1 px, now six columns of 52 and 29 lines of 24
  from y 72. A capital's top hangs from a line, so a picture and the words beside it start level. Words start at column 2
  (at column 3 beside a picture); column 1 holds numbers, row names, In and Out; compared numbers stand right in column 6.
  Space is whole lines: one between items, two before the other player's turn, and a section starts on the next field.
- **Nothing drawn to organise a page.** The rules, bars, frames, boxes, hatching and greys are gone. What they did is now
  words: **New** under the card a step put on the board, **Computed** or **Estimate** under a number, a range written out,
  "Highlighted" and "Your note" for your own marks. The only things drawn are the cards, the term symbols and the engine
  graph's arrows.
- **Three kinds of card picture.**
  - In a sentence, a card's thumbnail is now its art between bands in its frame's colour (a Pendulum has both colours). A
    deck named in a sentence is still a small stack.
  - On the field, a board and a hand show **the printed card itself**, a column wide.
  - Everywhere else (the cover, a lesson, a matchup, a side plan) shows the card's square art, two, four or six columns wide.
- **A Set card fades into kai's card back** from 40 % to 75 % of its height, the card above and the back below. This replaces
  the back laid over it at half opacity.
- **The pages kai drew.**
  - **The front page:** the deck's art with its name and big idea, the chance to open a starter going first on line 11
    (when the deck has a starters role), and the contents ending on line 28.
  - **A chapter's opener**: its number, title and summary, and the field of its matchups.
  - **A lesson:** its maxim, then its card beside the number that proves it.
  - **Odds:** each row its cards' thumbnails and its percentage.
  - **A line:** each step its number, phase and words, an "If …:" for each card that stops it, then **After step N** and the
    board, Monsters and Spells & Traps.
  - **A matchup:** their deck's art, their name and their choke point; your plan; then the cards going In and coming
    Out as decklists, a card a line with its signed count ("+3", "−2"); and why.
  - Everything else keeps what it said and moves onto the same grid:
    - **Cells:** a list of cards with counts takes the contents' form, one card a line with its copies in column 1.
    - **Hands:** a hand's verdict, or "What do you do with it?", stands above its printed cards.
    - **Checklists:** an item's number is set like a contents line.
    - **Odds with one row:** set like the cover's figure.
    - The engine, tables, role cards and callouts follow the same rules.
  - The engine's verbs are now a sentence under the graph ("Arianna adds Big Welcome Labrynth."), so the graph needs no
    labels and fits a page.
  - A section that runs onto the next page says so on its first line ("Arianna, one card, continued").
- **The slides** (16 : 9, 1280 × 720) use the same three sizes on ten columns and 23 lines. A line is a strip of up to five
  steps, each two columns wide: its number, phase, board and words. Everything else is set in columns 1–6, with a lesson's
  or matchup's art in columns 7–10. The head on each slide names the chapter and the deck, and the folio (`14 / 31`) stands at
  the foot.
- **The HTML** is the phone's column without a page end: the same pieces as the PDF, drawn as SVG in the same family. At a
  desk the contents stand in a rail to the left.
- **The reader in the app** paints the same pieces at a point a dp, and its controls are words in 12 Medium with no boxes:
  - tap a step to see the board after it, the cards sliding to their places;
  - Back a step and Next step;
  - Show the answer on a puzzle hand;
  - Five cards and Six cards on the odds;
  - Highlight and Note.

## Size
- The APK and the desktop installers grow by about **140 KB**: Instrument Sans Regular and Medium
  (`guide_instrumentsans_{regular,medium}.ttf`), which only the guide uses. The rest of the app stays Inter.

## New: put the guide you choose on your own site

- **Publish** in the reader's guide puts that guide on your site, such as labrynth.info, in place of the one there. The site
  shows one guide at a time.
- **Before anything goes up, a dialog says:**
  - where it goes and what it replaces;
  - what goes up: every chapter as the reader shows it, and every card in the artwork you chose, as one page;
  - what stays here: your notes and highlights, and Heavy Swarm's chapters;
  - that anyone with the address can read it.
- **Settings › Your site** sets it up:
  - the GitHub repository your host builds from, and its branch;
  - a token for that one repository, with Contents: read and write;
  - **Update**, which says when the guide has changed since it went up;
  - **Take down**, which puts a short "The guide is on its way" page back.
- **Only your click** puts a guide up, updates it or takes it down. Ai can't, and no key or command does.
- Deleting a deck takes its guide off your site.

## New: DeepSeek, Gemini and Grok as agents

*kai: "make sure our provider choices are vast … I can have claude CLI as advisor/orchestrator/decision maker and agents be
deepseek … configured before a run."* ("spacex" is xAI's Grok API.)

**Not verified against the real APIs.** No DeepSeek, Gemini or Grok key was available while this was built. Each of the three
wires is tested by a scripted two-round tool call, not by a live one. `ProviderLiveTest` makes a real two-round tool call on
each when its switch and key are set (`NEUE_LIVE_DEEPSEEK` / `NEUE_LIVE_GEMINI` / `NEUE_LIVE_XAI`, with `NEUE_DEEPSEEK_KEY` /
`NEUE_GEMINI_KEY` / `NEUE_XAI_KEY`). Run it before relying on a provider for a long run.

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

- **The guide:** no change. `guides/<deck>.book.json`, your marks and the preferences are as they were.
- **Saved conversations** gain defaulted fields: a turn's provider, DeepSeek's reasoning and the provider's own keys, and a
  tool call's own keys. Older conversations read with none; an older build reads a new one and ignores them
  (`OldDataTest.aSessionFromBeforeTheProviderMixReads`).
- **A Heavy Swarm campaign** gains `ordersSet` (default off): a campaign made before keeps choosing its advisor as it did.
- **Your site:** a new file, `<data>/site/site.json`, on this device alone (never synced, never in a backup); its token is
  kept with the app's other secrets.
- No preference, schema or deck-file change.
