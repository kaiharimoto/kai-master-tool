# Writing a guide, as someone who has never seen it

Tested on 23 December 2026 with the desktop release 1.3.0 and its phone preview, with a pretend model for Ai.
[What I thought the first time](first-look-guide-ai.md) is kept apart. The redesign is a clickable try,
[`tools/usability/proto.html`](../../tools/usability/proto.html), because the guide's reader is not in Rust yet (R7.9a, R7.10b).

## In short

- **A person cannot write a guide.** Only Ai can begin one, and nothing in the app adds a paragraph or a chapter by hand.
- **A stranger cannot publish.** "Publish…" asks for "the repository as owner/name" and has no box to type it in.
- **A change to a guide cannot be taken back**, by a key, a button or a list.
- **Reading is the best part**, and changing a paragraph and saving a PDF work as anyone would expect.

## The steps today

| Goal | Steps | How it goes |
| --- | --- | --- |
| Start one with Ai | 3 | Guide, Write the player's guide, Start writing. The middle one opens "Fine Tuning", five ways to teach Ai, with the one just chosen chosen again. |
| Start one without Ai | none | The page offers Ai alone. |
| Read it | 1 | Guide. |
| Change a line | 4 | Edit, the paragraph, type, Save. |
| Take that back | none | Type the old words again. |
| Mark a line | 2 | Point at the empty strip **under** a paragraph; Highlight and Note appear there. Whole paragraphs only. |
| Find the mark again | none | Nothing lists the marks. |
| A copy for a friend | 4 | More…, PDF or HTML, a name, Save. |
| Put it on the web | none | The dialog cannot be finished. The way is in Settings › Your site: a repository, a branch and a token, none of them explained to someone who has not used GitHub. |

On the phone the reader's bar holds Contents, Update and More…; Edit, Suggest and Publish are inside More…. Highlight and Note
stand under every paragraph, so marking is easier there than on the desktop. Back while editing closes the whole guide.

## Where someone gets stuck

**Stops them** means they do not reach the goal. **Costs them** means they get there late or by luck. **Small** is the rest.

| # | Where | How bad | The least change |
| --- | --- | --- | --- |
| 1 | [Publish](pictures/now-publish.png): "Type the repository as owner/name." and no box | Stops them | Lead to the set-up from here, step by step, with the pages filled in. |
| 2 | [No guide yet](pictures/now-noguide.png) offers Ai alone | Stops them | "Write it myself", beside "Have Ai write it". |
| 3 | **Two things are called the guide.** Ai's own notes on the deck say "The guide is empty … switch to Edit and write it yourself". The stranger did, saved, and went back to "No guide yet" | Stops them | Call Ai's notes "Ai's notes on this deck" everywhere. Keep "guide" for the book. |
| 4 | No undo after "Guide saved" | Stops them | Undo in the note, in the bar while editing, and on Ctrl Z. |
| 5 | Highlight shows only while the pointer is below the paragraph, never on it | Costs them | Pressing a sentence offers "Mark this sentence". |
| 6 | Marks are listed nowhere | Costs them | "You marked", under Contents. |
| 7 | "Write the player's guide" reads as "I write it"; the next page is [five ways to teach Ai](pictures/now-tuning.png) | Costs them | "Have Ai write it" begins the writing. The five ways stay under Teach. |
| 8 | PDF and HTML are under More…; the app's Export is for the deck alone | Costs them | "Share…" in the reader's bar. |
| 9 | "Ai is writing" stands over a guide that is finished, until Finish… is pressed in the chat | Costs them | Say it only while Ai is writing. |
| 10 | Edit and Suggest are grey, being switches that are off, and look disabled | Costs them | Actions, with "…", in ink. |
| 11 | "Update" opens two grey choices and no reason | Small | Leave it out until it can do something. |
| 12 | Finish… asks about "3 changes to its memory" under "Deleted deck"; Undo there takes the chapters away | Costs them | "Ai wrote three chapters. Keep them?" |
| 13 | "Save the deck first" on a new deck, beside Auto save | Small | Save it, and open the guide. |
| 14 | "On this device. Connect both devices in Settings › Sync." with one device | Small | Say nothing until sync is on. |

Words nobody new understood: repository, owner/name, branch, token, pass, block, Review Center, release checks, Fine Tuning,
Refactor, HTML, JSON, Heavy Swarm, the brain.

