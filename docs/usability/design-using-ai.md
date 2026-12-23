# Connecting Ai and knowing what it costs: the design, for its builder

Why, and how it was tested: [using-ai.md](using-ai.md). To see it move: `python3 -I tools/usability/serve.py 8123`, then
`http://127.0.0.1:8123/tools/usability/proto.html`. **Where the try and this page differ, this page is right.**

It goes on top of R7.8b, once the rewrite is complete. `{name}` is the assistant's name, `{device}` is "computer" or "phone"
or "tablet". Everything is in Neue UI's own kit: `Title`, `Label`, `Words`, `Field`, `Action`, `NuDialog`.

## 1. The welcome's step

> **Meet {name}**
> An assistant you can talk to. It builds a deck with you, changes the one that is open, explains a card, plans your siding and
> writes a guide to your deck.
> It can be free: a Google account is enough. Setting it up takes about two minutes.
> `Leave it for later`  **`Set up {name} →`**

- "Turn it off" moves under the two, in quiet: "Do not want it at all? Settings › Assistant hides every trace of it."
- **Set up** opens §2. When that ends in **Start chatting**, the welcome closes, the panel opens, and the steps not seen stay
  under Settings › Updates › Setup, as `Later` leaves them today. A note says so once: "The rest of the setting up waits in Settings".
- `Not now` in §2 comes back to this step.

## 2. Which of these is you?

Rail: `01 How   02 Connect   03 Ready`. A step already done can be pressed, and goes back to it.

> **Which of these is you?**
> {name} thinks with a service outside Neue. Neue charges nothing for it; the service may.

| Action, in ink, with → | Under it, in quiet | Goes to |
| --- | --- | --- |
| I have a Google account | Free, up to a limit each day. About two minutes. On the free plan Google may read what you send it. | §3 with Google |
| I pay for Claude or ChatGPT | Nothing more to pay. It needs one more program on this computer: about five minutes. | A choice of the two, then today's Install and Sign in, then §4 |
| I will pay for what I use | An account with Anthropic, OpenAI or another, and about five dollars to begin with. | Today's list of providers with keys, Google left out, then §3 |
| I already run a model of my own | Free and private. For someone who has Ollama or LM Studio on a computer. | Today's Server step, then §4 |

- On a phone or tablet the second reads "Nothing more to pay, but only on a computer: set it up there." It is quiet, and a tap says
  the same words as a note.
- **Someone who has a connection** sees today's "Your connections" first, unchanged. "Add a connection" opens this page.

## 3. Connect, with a key

> `← Another way`
> **Get a free key from Google**  (others: **Get a key from {provider}**)
> A key is a long password that Google makes for you. It lets {name} think with Google's model.
> `01` Open Google's page and sign in. **`Open Google's page →`**
> `02` Press Create API key there, and copy what it shows.
> `03` Paste it here.
> **Your key** / *Paste it here* · `Show`
> *It stays on this {device}. It is never put in a deck file or an export.*
> **`Check the key →`**

- The other providers keep their own numbered lines (`SetupWizard`'s `KeyStep`), with "Add credit" where they need it.
- Medium stands on **Open Google's page** until it is pressed or the field holds something, then on **Check the key**. Enter in the
  field checks.
- **Check the key** asks for the list of models, chooses one (§5), and asks that model to call a tool (`tryTools`, which exists).
  The word is "Checking" meanwhile. All of it done opens §4. Nothing is stored before that.

| What came back | What stands under the field, in Medium |
| --- | --- |
| Nothing typed | Paste the key first. |
| The wrong beginning (`keyPrefix`) | That is not a key from Google: those begin with AIza. Copy the whole of it again. |
| 400, 401 or 403 | Google did not accept that key. Copy the whole of it again, or make a new one. |
| 402, or credit too low | The key works, and there is no credit on the account yet. Add some on {provider}'s page, then check again. |
| 429 | The key works, and its limit is used up for now. Try again in a minute, or tomorrow. |
| No answer, no network | {provider} could not be reached. Check the internet connection, then try again. What you pasted is still here. |
| Listed, and no model could call a tool | The key works, but none of its models can act in the app. `Choose one yourself…` opens today's model step. |

The words the provider sent stay reachable: `What it said…` under any of these shows them as they came.

**The four keys' prefixes** are `Provider.keyPrefix`. Google's is `AI` today and `AIza` here: both begin the same keys.

## 4. Ready

> **{name} is ready**
> It answered. It thinks with {provider}'s {model}, on your key.
> **What it costs** / see the table
> **What it may do** / Change a deck when you ask: every change has an Undo. It asks you before it deletes anything.
> *The model, its name and what it may do are in Settings › Assistant.*
> **`Start chatting →`**

| The way | What it costs |
| --- | --- |
| Google | Nothing, while your Google account has no billing turned on. When the day's limit is reached it stops until the next day. |
| A plan | Nothing more than your plan. When the plan's limit is reached it stops until the plan allows more. |
| A key, with a price in `Prices` | You pay {provider} for what you use. A first question is about {first} at its prices of {AS_OF}, and the ones after it less. |
| A key, with no price | You pay {provider} for what you use. Its own page has the prices. |
| Your own model | Nothing. |

- `{first}` is `Prices.cost` of the prompt `ContextBreakdown` counts for an empty conversation, read and not cached, with 300 tokens
  written. It replaces "a few cents a conversation", which is too low.
- **Start chatting** stores what `Finish` stores today: the connection, the key in the secret store, `alwaysAllow = false`, the
  provider's default effort. No stored field is new.

## 5. The model, chosen for them

`Providers.recommended` keeps its order, with two changes:

1. `NOT_CHAT` also leaves out `live`, `translate`, `robotics` and `computer-use`.
2. For Google, a name with `flash` comes before the others, since its strongest models are not on the free plan. The newest one
   with no `preview` and no `lite` is taken.

If the one chosen cannot call the tool, the next is tried, three at most.

This moves the lanes that hold the providers' table and the set-up guide's words, on purpose.

## 6. The panel

- **`Cost…`** stands where "47k" does, before Chat. It opens §7. Past 80 % of what the model can read, the figure comes back beside
  it, "Nearly full", and opens today's context panel.
- **A change's line** in the chat has `Undo` after it, while that change is the newest step of the deck's undo. Pressed, it reads
  "−1 Lantern, +1 Easel · taken back". When something else was changed after it, the Undo is not there.
- **A new deck** reads "Built “Lantern” · 40 cards". Cards left out follow it: "Left out 3, over the limit: Lantern, Easel".
- **The note** about a change stands over the deck and not over the panel.
- **On the phone** the panel's head has `Deck →`, and a line about a deck has `See the deck →`. Both show the deck.
- **"What can you do?"** keeps its seven scenes. Each has the label **An example** over it, and under it `Ask this →`, which puts
  the words in the box.

## 7. What {name} has cost

> **What {name} has cost**
> **This conversation:** …
> *Neue takes nothing, and cannot see your bill.* `See it at {provider} →`
> `How much it reads…`  **`Close`**

| The way | After "This conversation" |
| --- | --- |
| Google | nothing on Google's free plan. A new Google key is on the free plan until you turn billing on there. With billing on, it would be about {cost}, at Google's prices of {AS_OF}. |
| A plan | nothing more than your plan. |
| A key, priced | about {cost}, at {provider}'s prices of {AS_OF}. |
| A key, not priced | {read} words read and {written} written, roughly. {Provider}'s own page has the prices. |
| Your own model | nothing. |

- `{cost}` is `usage.costUsd` when the provider sends it, else `Prices.cost(Prices.of(connection), usage)`; under a cent it reads
  "less than a cent". Words are tokens times three quarters.
- Before the first question: "Nothing yet: you have not asked it anything."
- Below it, one line for the month, from the traces kept on this device: "The last two weeks on this {device}: about {cost}."
- `How much it reads…` opens today's context panel, whole.

## 8. When it cannot answer

In the chat, as the app's words and not as {name}'s, with `Try again`:

| What came back | Words |
| --- | --- |
| Google's 429, by the minute | Google's free limit is reached for now. Nothing was charged. Try again in a minute. |
| Google's 429, by the day | Google's free limit for today is reached. Nothing was charged. It comes back tomorrow. |
| Another 429 | {provider} asks for a pause. Try again in a minute. |
| 402, or credit too low | There is no credit left on your {provider} account. `Add some →` |
| 401 or 403 | {provider} no longer accepts the key. `Check the key →` opens §3 with this connection. |
| No network | No internet. Your question is kept: press Try again when it is back. |

"By the minute" and "by the day" are read from the `quotaId` in the answer's details. **That field is from memory and must be
checked against a real answer.** Where it is missing, say both, as [the picture](pictures/new-limit.png) does. "Nothing was
charged" is said for Google only when its answer names the free tier.

**With no network at all** the app works as it does: only the chat, the check of a key and the writing of a guide need one.

## 9. For the person who has used it for months

Nothing stored changes, and nothing has to be set up again. They will notice: "47k" reads "Cost…", with the old panel one press
further; the note is in another place; a change has its own Undo; and adding a connection takes two steps fewer.

## 10. What proves it

- Each table above is a table in core with a test that reads every row.
- `recommended` is held to a list of names with a live voice model at its end.
- The set-up is walked in the pages' tests by mouse, keys and finger, once for each of the four ways, with every row of §3.
- A stranger goes through it again in the real app, on the desktop and the phone, before its help is written.
