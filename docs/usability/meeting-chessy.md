# Meeting Chessy: a choice for kai

**Decided on 23 December 2026**: the takeover starts by itself, as it does today. What follows is the page kai chose from.

## What happens now

A second and a half after Ai's fifth finished answer, the takeover plays by itself, once, for 44 seconds, with its sound on.
Its first nine seconds are [a break-in](pictures/now-takeover.png): "Unknown process chessy.exe is rewriting the interface", "Bypassing the
firewall", INTRUSION, "Unsigned code running", "Undo is disabled". Chessy appears after ten.

**What it did to a stranger.** They knew the game, had set the app up the night before with a key from their Google account, and were
asking about their deck. Nobody had told them.

> "I've got a virus, and I gave this thing my Google key last night." Real fear. […] At home I'd have closed the window or pulled the plug at
> the red screen, never seen the cat, and deleted the Google key.

They would probably have removed the app. The cat herself they liked: "Relief, then annoyance". They saw Skip and did not read it as a
button, because it was drawn over other words. When it was over, "she's still listening" made them uneasy again.

It is one stranger, and an agent and not a person. But the joke works by looking real, and the people who will meet it next year have
just given a new app a key, or pay for one.

## The choice

| | A. She is invited | B. She still surprises, and it cannot be taken for real |
| --- | --- | --- |
| Someone new sees | A few lines in an empty chat, and two words to press | The takeover by itself, in other words |
| The takeover | Exactly as it is | Its first nine seconds reworded and marked as a show |
| Someone frightened | Nobody: they were told | Fewer. Red windows that open by themselves still look like trouble for a second or two |
| What is lost | The surprise. Some will press Not now and not meet her | The hacker's joke loses its teeth |
| Size | Small | Middling: every word below, on every platform, and new pictures |

**Recommended: A.** The show is good, and it is better when someone chose it. Whoever knows the app already has met her, so nothing
changes for them, and `/takeover` plays her as she is.

**Both could be had**: A, and B's words too. Leaving it as it is stays possible, and is not recommended for a public release.

## What is mended whichever is chosen

1. **An unsent message is still in the box afterwards** (B164). Today a question being typed when it starts goes to the page as shortcuts:
   a card opened, and the question was lost. While it plays, no key reaches the page but Esc and Back. When it ends, the box has its words
   and its caret as they were.
2. **Skip and Sound stand on paper of their own**, above everything the show draws, from the first frame to the last. Nothing of the app shows
   through behind them.
3. **At the end Ai says it was a show.** Now:
   > Sorry about that. I've got control back. That was Chessy. She slipped in through the cracks, and she wants to help. She can do everything I
   > do. … And she's still listening, isn't she.

   Proposed:
   > That was Chessy. It was a show, and nothing on your {device} was touched: your decks and your key are as they were. She can do
   > everything I do, if you would like her instead.
4. **`Switch back to {name}` is in Medium and last.** Today "Keep Chessy" is, and it changes the assistant.
5. **It never starts while the box holds words**, or while a dialog is open. It waits for the next answer.

## A, for its builder

**When.** Where `TakeoverGate.due` is asked today (`respond`'s end, `neue/ai/AiRun.kt`), after the fifth answer in an ordinary chat. The show is no
longer started there. The invitation waits for the next empty chat, a new
conversation or the next opening, and stands under the suggestions. It is the app's words and not a turn: Ai is not told of it, and it costs
nothing.

> **There is a cat in this app**
> Her name is Chessy, and she puts on a short show: noise, red windows and a fight with {name} over the app. All of it is pretend.
> `Not now`  `Meet Chessy`

| A press | Does | Stores |
| --- | --- | --- |
| Meet Chessy | Plays the takeover from its beginning, as `/takeover` does | `takeover = "seen"` when it ends, as today |
| Not now | The line becomes "Not now. Settings › Assistant has her whenever you like." | `takeover = "seen"` |
| Neither | It stays where it is in that conversation, and is not said again in another | `takeover = "seen"` when it is first shown |

- **No stored field is new.** Someone who has met her has `"seen"` already and is not asked. An older build on another device reads the same
  value and does not play it.
- Settings › Assistant has `Meet Chessy →` beside her name, for whoever said Not now.
- With Ai turned off, or Chessy already the assistant, it is never said.
- On the phone the same words stand in the chat. The show then puts the chat away and brings it back, as today.
- Reduced motion, when the system asks for it: the invitation says "It moves and flashes a little" in place of "short show".

**A stranger met the first wording of it**, in the middle of an evening's work, signed by Ai and with the word "hacker" in it. They were asked, pressed
Not now, and went on: "'All of it pretend' and being asked first calmed me". It was still the worst moment of their evening: "I only put my
Google key in here last night". Hence no "hacker", no signature of Ai's, and an empty chat and not an answer's foot. They added what the show would have
done unasked, never having seen it: "I'd have closed the program, and probably removed it and deleted my Google key." The words above are the
second wording, and no stranger has met them.

**What proves it**: after five answers nothing plays and the invitation is there once; each press stores what the table says; six answers, a
restart and a second device never ask twice; the show drawn from the invitation is the show drawn from `/takeover`, frame for frame.

## B, for its builder

Only words, marks and the place of things. The times in `core/ai/chessy/Takeover.kt`, the horn and the pictures stay as they are.

**The first window, from the first red frame**, says so: its head reads **A SHOW** in place of SECURITY BREACH, and its first line "Chessy is
playing at breaking in. Nothing is touched." It stays until she speaks.

| Now | Proposed |
| --- | --- |
| Unknown process chessy.exe is rewriting the interface | A cat is climbing in through the cards |
| chessy.exe owns the interface now. nya. | The cat is in. nya. |
| Bypassing the firewall · Firewall: cute | Looking for a gap · Found one |
| Taking over the assistant · Assistant replaced | Tickling the assistant · Assistant napping |
| WARNING: Unknown process: chessy.exe | PSST: Paws at the window |
| ACCESS DENIED: 0xC4E55Y · ring 0 | NOPE: This cushion is taken |
| INTRUSION: Firewall: eaten | SNACK: Your biscuits: eaten |
| CAUTION: Interface integrity 12% | CAREFUL: Yarn on the floor |
| ERROR: ai.exe not responding | SHH: Ai is having a nap |
| WARNING: Paws detected in memory | PSST: Paw prints on the deck |
| ALERT: Rewriting /ui/\* | BUSY: Moving the furniture |
| CRITICAL: Assistant overwritten | OOPS: Knocked something over |
| DENIED: Undo is disabled. nya | NOPE: No shooing. nya |
| WARNING: Deck files: purring | PSST: Your deck is purring |
| SECURITY: Unsigned code running | FOUND: A warm spot |
| ERROR: Too many cats (1) | COUNT: Too many cats (1) |

- Her second line, "Your firewall was sooo cute. I ate it", becomes "Your window was sooo open. I came right in".
- The signs drawn in the windows (a lock, a crossed circle, stripes) become a paw, a ball of yarn and a fish bone.
- What is stored, and when it plays, stay as they are.

**What proves it**: no word shown before she speaks holds security, breach, virus, intrusion, firewall, denied, unsigned, process, memory
or undo; the first red frame already holds "A SHOW"; and **a fresh stranger meets it without being told and says at once that it is a joke**. If
one does not, A is the answer.
