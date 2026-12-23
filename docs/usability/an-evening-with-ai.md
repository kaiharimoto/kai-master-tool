# An evening with Ai

Someone who has Ai connected, and uses it for what it is for: a card, a hand, a siding plan, a change, what it cost, and the first
answer again. Tested on 23 December 2026 with the desktop release 1.3.0 and a pretend model that was told to be wrong once.
Getting in is [another page](using-ai.md).

## In short

- **By itself, after the fifth answer, the app says it has been broken into.** Chessy's takeover fills the window with
  [SECURITY BREACH, INTRUSION, "Firewall: eaten", "Undo is disabled"](pictures/now-takeover.png). A stranger took it for a virus and
  thought of the key given to the app the night before. "I'd have closed the window or pulled the plug at the red screen, never seen
  the cat, and deleted the Google key."
- **The check on a wrong answer is the best thing here.** It found the mistake, said so and mended it, and was believed.
- **A plan Ai writes cannot be reached from where it says so**, and a card cannot be read by clicking it while Ai's panel is open.

## The steps today

| Goal | Presses | How it went |
| --- | --- | --- |
| Ask when a card can be used | 1, and typing | Wrong, then "1 of 1 claim was wrong — corrected below…" in small type, then the correction. The wrong answer stays above it in full ink. |
| How often it opens | 1, and typing | Good. Under the odds stands "Checked 1 claim against the card text", which is not where odds come from. |
| A siding plan | 1, and typing | Written. |
| Find the plan on Saturday | 4, two of them wasted | "It is on the Siding page", with no way there. The pages are behind the word Builder. The page opens on Going first; the plan was for second. |
| Read a card in the deck | not reached in 8 | A click says Select and shows nothing: Ai's panel stands where the card's text would be. A right-click takes the card out. Holding the card, or pressing its name in the chat, opens it, and nothing says so. |
| A change, and back | 2, and typing | Good. |
| What it cost | not reached in 10 | "Spent in this conversation: 725k read · 598 written". Searching "cost" finds nothing. |
| The first answer again | 1 | Good: the conversation is listed under its own first question. Marks such as `[[ ]]` and `**` show in the list. |

## Where someone gets stuck

| # | Where | How bad | The least change |
| --- | --- | --- | --- |
| 1 | The takeover, uninvited | **They remove the app** | Ask first (below) |
| 2 | During it, Skip is drawn over the bar's words, and what is being typed goes to the page as shortcuts and is lost | Costs them | Skip on paper of its own, from the first frame. Typing is kept in the box. |
| 3 | After it: "She slipped in through the cracks … And she's still listening" and no word that it was a show. "Keep Chessy" is the one in Medium | Costs them | Say that it was a show and that nothing was touched. "Switch back to {name}" is the one to press. |
| 4 | The cost | Stops them | [Cost…](design-using-ai.md#7-what-name-has-cost) |
| 5 | A card clicked while the panel is open | Stops them | The click opens the card, as holding it does. |
| 6 | "It is on the Siding page" | Costs them | `Open the plan →` on the change's line, to that matchup and that turn. |
| 7 | A wrong answer stands in full ink above its correction | Costs them | It turns quiet, "That was wrong" stands under it, and then what is true. |
| 8 | "Checked against the card text" under odds | Small | "Worked out by the app", when a tool computed the number. |
| 9 | `[[ ]]` and `**` in the list of conversations | Small | Take the marks off. |

## The redesign

![Proposed: a wrong answer mended in place, a way to the plan, and Chessy asked in](pictures/new-evening.png)

1. **Chessy is invited** ([the choice, for kai](meeting-chessy.md)). After the fifth answer, once, in the next empty
   chat:
   > **There is a cat in this app.** Her name is Chessy, and she puts on a short show: noise, red windows and a fight with {name} over the
   > app. All of it is pretend. `Not now`  `Meet Chessy`

   Meet Chessy plays the takeover exactly as it is. Not now says "Settings › Assistant has her whenever you like", and it is never asked
   again. `/takeover` and `/chessy` stay as they are. **This is kai's to decide**: the surprise is kai's own.
   - Stored: `AiPrefs.takeover` already says whether it has played. "Not now" sets it to seen. Nobody who has met her is asked.
   - `TakeoverGate.due` stays as it is; what is due is the question and not the show.
   - **If the surprise is to stay**: no words of security, virus, intrusion, firewall or a disabled Undo; "This is a show" in the first
     window; Skip readable at once.
2. **A wrong answer is mended in place**, as in row 7. The correction's own words are `Claim.correction`; {name} is asked for more only
   when advice rested on the mistake. That also saves a whole question's cost each time.
   - `Read the card…` stands under any answer that was checked against a card.
   - "1 of 3 was wrong" keeps the right parts in ink: only a sentence that holds a wrong claim turns quiet. Where the sentence
     cannot be found, nothing turns quiet, and "One thing in this was wrong" stands under it.
3. **What it was checked against** is said by the tool that settled it: the card's text, the rulings, the app's own sum.
4. **`Open the plan →`** opens Siding at that matchup with that turn chosen. A plan that brings in a card the Side Deck does not hold says so on its
   line: "2 Easel are not in the Side Deck".
5. **A click on a card with the panel open** opens the card large. With the panel closed nothing changes. Right-click stays as it is; its
   note's Undo has to last as long as the note.

**For the person who knows the app**: with the panel open, a click on a card now opens it. Someone who picks out several cards by
clicking while they talk to Ai uses Shift, as they do for the second card today. This is the one change here that could annoy, so it is
worth a week's use before it is kept.

## The strangers

| Goal | Release 1.3.0 | The redesign |
| --- | --- | --- |
| Decide whether to believe an answer | Yes, from knowing the card | Yes, by reading the card beside the answer |
| How often it opens | Yes | Yes, and "Worked out by the app" was why it was trusted |
| Find the plan again | 4 presses, 2 wasted | 1 |
| Read a card in the deck | No, after 8 | 1 |
| A change, and back | Yes | Yes |
| What it cost | No, after 10 | 1 |
| The first answer again | 1 | A scroll |
| Would have removed the app | **Yes, within a minute** | No |

**It held up.** The second would still have liked the undone change's "Done" below it to go quiet too, so it does in the design: when a change is
taken back, the sentence that announced it turns quiet with it. The strangers are agents and not people, and Ai's answers were written beforehand.
