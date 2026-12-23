# Using Ai, as someone who has never seen it

Tested on 23 December 2026 with the desktop release 1.3.0 and its phone preview. Ai was a pretend model on the test machine.
[What I thought the first time](first-look-guide-ai.md) is kept apart. **[The design, for its builder](design-using-ai.md).** The redesign is a clickable try,
[`tools/usability/proto.html`](../../tools/usability/proto.html), because Ai's panel is not in Rust yet (R7.8b).

## In short

- **Someone with no paid plan and no key does not get in.** The free way exists (a Google account), and no choice on the page
  that matters says so. A fresh stranger chose "Run it on my own machine", the only one marked free, and would have closed the
  app at "Find the server".
- **Once in, it is good.** Asking for a deck, swapping a card and taking it back went first time, in one or two presses each.
- **What it costs is never said in money**, though the app holds a table of prices.

## The steps today

From the welcome's Ai step, by the shortest free way. A press or a paste is one step; what is done on Google's page is not
counted.

| | Step | What a stranger meets |
| --- | --- | --- |
| 1 | Set it up | "Your Claude or ChatGPT plan, an API key, or one on your own computer". None is them. Nothing says free. |
| 2 | Next | A name for the assistant, before knowing whether it can be had at all. |
| 3 | I have an API key | They have none. The choices are grey, as things that are switched off are; the notes above them are black. |
| 4 | Google Gemini | Free is said here, in the left column, in brackets. |
| 5 | Open the key page | Good: numbered, and it opens the right page. |
| 6 | Paste the key | Good. |
| 7 | Try the key | A wrong key answers "HTTP 400". |
| 8 | Next | Ten model names. The one chosen is not among those in view. |
| 9 | Next | What it may do on its own. |
| 10 | Start chatting | No chat: the welcome's step 6 of 11 comes back. |
| 11 | Later | The chat, at last. |

Then: **a first question 2** (press a suggestion, Enter), **a change 2** (type, Enter), **taking it back 1** (Undo). **The cost:
no number of steps finds it.**

On the phone the steps are the same. The panel fills the screen, and the only way out of it in words is More…, then Close.

## Where someone gets stuck

**Stops them** means they do not reach the goal. **Costs them** means they get there late or by luck. **Small** is the rest.

| # | Where | How bad | The least change |
| --- | --- | --- | --- |
| 1 | "How do you want to connect?" hides the free way under "I have an API key … billed by use" | Stops them | A choice of its own, first: "I have a Google account". Say what each way costs. |
| 2 | "Run it on my own machine" reads as "use this computer" | Stops them | Name who it is for: "I already run a model of my own". Put it last. |
| 3 | With the model names Google publishes today, the wizard picks a live voice model, which cannot hold this conversation ([a fault](#faults)) | Stops them | Leave live models out, and do not ask for a model at all: pick, and say which on the last page. |
| 4 | "What can you do?" and "Start chatting" go back to the welcome's other steps | Costs them | The chat opens. The welcome's rest waits in Settings. |
| 5 | The cost: "47k", "47k of 32k tokens · 145%", "Spent: 233k read · 407 written" | Stops them | "Cost…" in the panel's head, in money, with the price's date. |
| 6 | At the free limit: ["HTTP 429: You exceeded your current quota, please check your plan and billing details"](pictures/now-limit.png) | Costs them | "Google's free limit is reached. Nothing was charged." and when to try again. |
| 7 | "What can you do?" shows an invented conversation, "Done, and it's open in the builder", beside an empty builder | Costs them | The word Example over each, or suggestions in place of the tour. |
| 8 | [The note about a change lies over the message box and Send](pictures/now-note.png) | Costs them | Put it over the deck, and put an Undo on the change's own line in the chat, where it stays. |
| 9 | Cards the app refuses (over the limit) are told to Ai and not to the person | Costs them | Say them on the change's line: "left out 3, over the limit". |
| 10 | Seven steps, two of them choices nobody new can make (model, name) | Small | Three: How, Connect, Ready. |
| 11 | "The stronger the model … the more each answer costs", said to someone who chose the free one | Small | Goes with the model step. |
| 12 | The line under a new deck reads "0/0/0" and stops in the middle of a card's name | Small | "Built “Lantern” · 40 cards". |
| 13 | The welcome's list of steps looks like a menu and is not | Small | Let a step be pressed. This page belongs to the first-use session. |

Words nobody new understood: API key, model, provider, OpenAI-compatible, server, pull, localhost, call tools, tokens, context,
Compact, Swarm.

## What is not said, and should be

- **Google may use what is sent on its free plan** to improve its products. [Its pricing page](https://ai.google.dev/gemini-api/docs/pricing)
  says so (read 23 December 2026). The app does not.
- **"A few cents a conversation with the strongest models" is too low.** The first question sends about 47,000 tokens, nine
  tenths of them the tools. That figure is an estimate, four characters to a token. At the app's own table's price for the
  model it recommends, the first question alone is about 19 cents; later ones are far less, read from the cache.
- **A free key may run out in one long job.** The same 47,000 go with every step of a job, and writing a short guide took six.
  Google does not publish the free plan's allowance for the models it gives free on the page that lists limits, so this is not
  measured. Someone with a free key should try it.

## The redesign

| Now | Proposed |
| --- | --- |
| ![Now: three grey ways](pictures/now-connect.png) | ![Proposed: four ways by who you are](pictures/new-connect.png) |

1. **Which of these is you?** Four ways, each an action in ink with an arrow, and what it costs under it in quiet. Google first.
2. **[Connect](pictures/new-key.png).** What a key is, in one sentence. The page that makes it, three numbered lines, one field, one button. A key
   that is wrong is answered in words: "Those begin with AIza. Copy the whole of it again."
3. **[Ready](pictures/new-ready.png).** The app has already asked the model something and heard back. What it costs, and what it may do, said here with
   the defaults chosen. The model, the name and the permissions are in Settings › Assistant, where they are today.
4. **The chat opens.** Its suggestions stay as they are: pressing one fills the box and sends nothing.
5. **[Cost…](pictures/new-cost.png)** in the panel's head opens "What Ai has cost": this conversation in money, at whose prices and of which month,
   and a link to the provider's own page. How much it reads is one press further, for those who want it.
6. **Undo on the change's line** in the chat, as well as in the bar.
7. **[The free limit](pictures/new-limit.png)** said in words, with what to do.

**For the person who knows the app.** Setting up another connection loses two steps. The model is chosen on the last page or
in Settings, no longer on the way. "47k" moves one press away: under Cost…, How much it reads…. Nothing that is stored changes.

**For the builder** (R7.8b). The words of the set-up are `core/ai/providers/SetupGuide.kt`; the order is `WizardState`; prices are
`Prices.of(connection)`, which the crews' start already reads; the context panel's `costUsd` is empty for every provider that
does not send one, and `Prices` fills it. The choice of a model is `Providers.recommended`. Moving any of these moves the
lanes that hold them, on purpose: the providers' and the set-up guide's.

## The strangers

Each was a fresh agent given the screen, a mouse and keyboard, a goal in a player's words and nothing else. One at a time.

| | App | In, free | A deck | A swap | Taken back | The cost |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Release 1.3.0 | 14 presses, and only because a model was already running on the test machine. "Sam would have closed it at Find the server." | 2 | 2 | 1 | Not found in 9 |
| 2 | The redesign | 6 presses and a paste, no wrong press | 2 | 3 | 1 | 1 |
| 3 | The redesign, phone | 6 and a paste | 6, three of them dead: the deck was behind the chat | 4 | 1 | 1 |
| 4 | The same, with `See the deck →` | 5 and a paste | 4 | 4 | 1 | 1 |

**It held up at the first try, on the desktop, and at the second on the phone.** What the second still paused on: "API key", rescued by the sentence that says
what a key is; and a suggestion that fills the box and does not send, which for a moment looked as if nothing had happened.
The first stays, because it is the word on Google's own button. The second stays too, so that nothing is sent, or paid for,
by one press.

**How far to trust this.** The strangers are agents, not people. They are told of the app's name and Ai's by their session,
and they read faster and more patiently than a player. Google's page was described to them, not shown, and it may ask for
more than one press. **Nobody has yet tried the free way with a real key**; that is the one thing left to prove, and it needs
kai or someone with a Google account.

## Faults

Found on the way, for the hunters' list. Seen in Kotlin 1.3.0; Rust ports the same tables.

1. **The wizard picks a live voice model for Google.** `Providers.recommended` (`core/ai/providers/Providers.kt:259`) takes the
   last name in alphabetical order among those it prefers, and `NOT_CHAT` does not leave out names with `live`. Given the names on
   Google's pricing page of 23 December 2026 it chooses a live voice one. Steps: set up Google with a server
   that lists them; the model step has it filled in. Not known: whether Google's list call returns that name to a new key.
2. **"Deleted deck · 55cf" for a deck that is open.** `label` in `neue/ai/MemoryDialog.kt` takes `.md` off a path to find the
   deck, and a guide's file ends in `.book.json`. Steps: have Ai write a guide, press Finish….
3. **The note about Ai's change covers the message box and Send** while it is up, at 1440 by 900 with the panel open.
4. **The panel says "47k of 32k tokens · 145%"** with a model on this computer, after one question.
