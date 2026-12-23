# Writing a guide, as someone who has never seen it

Tested on 23 December 2026 with the desktop release 1.3.0 and its phone preview, with a pretend model for Ai.
[What I thought the first time](first-look-guide-ai.md) is kept apart. **[The design, for its builder](design-writing-a-guide.md).** The redesign is a clickable try,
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
| 14 | The HTML file and the PDF print the person's private notes in full, under "Your note", and "Highlighted" over a mark, and nothing says so where they are saved. Tried in 1.3.0 with one of each. JSON and Slides carry neither | Costs them | What is shared never holds them. |
| 16 | The box for a note opens without the caret in it, so the first words typed go nowhere | Costs them | Put the caret in it. |
| 15 | "On this device. Connect both devices in Settings › Sync." with one device | Small | Say nothing until sync is on. |

Words nobody new understood: repository, owner/name, branch, token, pass, block, Review Center, release checks, Fine Tuning,
Refactor, HTML, JSON, Heavy Swarm, the brain.

## The redesign

| Now | Proposed |
| --- | --- |
| ![Now: Ai alone may write](pictures/now-noguide.png) | ![Proposed: write it myself, or have Ai write it](pictures/new-noguide.png) |
| ![Now: Publish cannot be finished](pictures/now-publish.png) | ![Proposed: share the guide](pictures/new-share.png) |

1. **No guide yet** says what a guide is and offers two ways: **Write it myself** and **Have Ai write it**. The first opens one
   dialog: a chapter's name, already filled in, and a first paragraph. The second starts the writing at once, at Standard;
   Quick and Deep, and the ways to teach Ai, stay under Teach in Ai's panel.
2. **[Editing](pictures/new-edit.png)** is a state with its own bar: Undo, Redo, Done editing. "+ Add a paragraph" stands under
   each chapter and "+ Add a chapter" at the end. Every save says "Saved" with Undo beside it, and Ctrl Z does the same.
3. **[Marking](pictures/new-mark.png)**: press a sentence while reading, and Mark this sentence, Add a note… and Change the words…
   stand under its paragraph. Contents lists what is marked.
4. **Share…** in the bar takes the place of Publish… and of the exports under More…. A file to send, a PDF, and
   [a link that anyone can open](pictures/new-link.png). Slides and JSON are one press further.
5. **The link** is four steps, each with the button that opens the right page already filled in. The app works out the
   repository, the branch and the address from the key; Settings › Your site keeps them for whoever wants to change them.
6. **On the phone** the bar is ×, the name, Contents…, Edit… and Share…. Contents… holds the chapters, the marks and More…. A file goes
   to the phone's own share sheet.

**For the person who knows the app.** Publish is one press further, through Share…. Update and Suggest move into More…, with the
Review Center and the writing passes beside them. Nobody has to use Undo or the new words. A guide that has been published
stays published, from the same repository.

**For the builder** (R7.9a, R7.10b).
- Adding a paragraph or a chapter is new: `GuideTextEdit` only changes what is there. It writes through the same path, under
  the deck's `BookLocks`, with stable ids and unknown JSON kept, and a hand-made chapter is an ordinary one with `text` blocks.
- Undo keeps the book's earlier text for as long as the guide is open. It must refuse, in words, when Ai or another device
  has changed that chapter since.
- `BookNotes.Mark` marks a whole block. A sentence needs a new field with a default, so that an older build still shows the
  block as marked; its shape goes into `OldDataTest`. If that is not wanted, mark the paragraph and say "Mark this paragraph".
- `SiteLawTest` stands as it is: only the person's press on "Put the guide on the web" writes anything. Asking GitHub which
  repository a key opens is a read.

## The strangers

Each was a fresh agent given the screen, a mouse and keyboard, a goal in a player's words and nothing else. One at a time.

| Goal | Release 1.3.0 | The redesign |
| --- | --- | --- |
| Write the first paragraph myself | Failed after 11 | 5 |
| Have Ai write it | 3 | not needed |
| Read it | 1 | 1 |
| Change a sentence | 5 | 5 |
| The old sentence back | 15, by typing it again | 1 |
| Mark a sentence | 8, by luck, and the whole paragraph | 3 |
| A copy for a friend | 4 | 2 |
| On the web | Failed after 11 | 8, with GitHub's pages described and not shown |

**On the phone**, two more. The first wrote, changed, undid, marked and saved a copy with no help, and could not find the list of marks
("Contents lists it", and there was no Contents), nor would have found the file in Downloads. Contents… and the phone's own sheet
came of it. The second did everything, sending included, and found one dead press: a mark in the list went nowhere. It goes to
its sentence now; **that last mend was checked by hand and not by another stranger**.

The desktop's stranger reached all eight goals with no wrong turn. **The link is the one part that is not proven.** That stranger said a real
Robin would probably stop at GitHub's own page for a key, and send the file. Two changes came of it: the steps now use GitHub's own
words for what is on its pages, and they say which repository to choose. **What would mend it for good** is "Sign in with GitHub",
which gives the app a key with no page of settings to read. It needs the app to be registered with GitHub, so it is kai's to
decide.

