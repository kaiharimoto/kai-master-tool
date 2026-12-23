# Writing, marking and sharing a guide: the design, for its builder

Why, and how it was tested: [writing-a-guide.md](writing-a-guide.md). To see it move: `python3 -I tools/usability/serve.py 8123`,
then `http://127.0.0.1:8123/tools/usability/proto.html?ai`. **Where the try and this page differ, this page is right.**

It goes on top of R7.9a and R7.10b, once the rewrite is complete. `{deck}` is the deck's name, `{name}` the assistant's.

## 1. One word, one thing

**The guide** is the book a person reads. Ai's own file about a deck is **{name}'s notes on this deck**, wherever the app shows it:
the brain, Teaching notes, Fine Tuning's text and the empty page that says "Ai writes here as it learns". Only words change; the
files and the tools keep their names.

## 2. No guide yet

> **No guide yet**
> A guide is a small book about this deck, to read before an event or to give to a friend.
> `Write it myself →` *Begin with one paragraph. Add more whenever you like.*
> `Have {name} write it →` *It reads the deck and writes a chapter at a time: ten minutes or so. You can change every word.*

- **A deck never saved** is saved first, under the name it has. With no cards, Guide says "Put some cards in the deck first".
- **Have {name} write it**, not connected: it opens the set-up ([§2 there](design-using-ai.md#2-which-of-these-is-you)), and comes back
  here. Connected: it starts writing at Standard at once, and the reader stays open with "{name} is writing" in its bar and `Stop`.
  With Ai turned off, this choice is not shown.
- The line about sync shows only when sync is on. "Guides on other decks" stays as it is.

## 3. Writing it by hand

**Write it myself** opens a dialog, with the caret in the second field:

> **Your first chapter**
> **Chapter** / How I play it
> **First paragraph** / *Write here*
> `Cancel`  **`Save`**

Save makes the book: a title (`{deck}`), one chapter, one section with no title of its own, one `text` block, each with a new id.
It then opens the page in editing. An empty paragraph says "Write something first" and keeps the dialog open.

**Editing** is a state of the reader.

| Where | What | A press |
| --- | --- | --- |
| Bar | `Undo` `Redo` **`Done editing`** | §4 |
| Under the title | *Press any words to change them. To mark a sentence, press Done editing first.* | |
| Any passage | caption: Change these words | Today's editor for that passage, with `Delete the paragraph` added at its left |
| Under a chapter's last passage | `+ Add a paragraph` | "A new paragraph": one field, Save |
| At the end | `+ Add a chapter` | "A new chapter": both fields, the first empty |
| A chapter's name | caption: Change the name | Its name, with `Delete the chapter` |

- Deleting a chapter asks: "Delete “{chapter}” and its {n} paragraphs?" `Cancel` `Delete`. A paragraph does not ask: it has an Undo.
- A paragraph goes at the end of the chapter's last section. Ordering by hand is not in this design.
- Passages Ai wrote and passages written by hand are the same thing. Ai is told nothing new; it reads the book as it stands.
- Esc, and Back on the phone, leave editing first and the guide second.

## 4. Undo

- Every save, every deletion and every mark is one step. The steps are kept while the reader is open on that guide, fifty at most,
  and are not stored.
- After a step, a note: `Saved  Undo` (or `Deleted  Undo`), for nine seconds. Ctrl Z, Ctrl Shift Z and the bar do the same. Inside
  a field, Ctrl Z is the field's own.
- A step holds the chapter's JSON before and after. Undo puts "before" back only if the chapter still equals "after". Otherwise:
  "This chapter has changed since, so it was left as it is." That happens when Ai or another device wrote meanwhile.
- It writes through `GuideTextEdit`'s own path: `BookLocks`, reread before writing, unknown JSON kept, then `bookChanged()`.

## 5. Marking

Reading, under the title until the first mark is made: *Press a sentence to mark it.*

- **A press on a sentence** shades it and shows, under its paragraph: **`Mark this sentence`** `Add a note…` `Change the words…`. A
  second press, or Esc, puts them away. On a sentence already marked the first reads `Take the mark off`.
- A press on a card's name still opens the card, and on a reference still goes there.
- Tables, charts, boards and decks take a mark whole: `Mark this`.
- **Contents** has "You marked" under the chapters, each mark by its words, in the book's order. A press goes there. A note
  shows its first line under it. With nothing marked: "Nothing yet. Press a sentence to mark it."
- Suggest keeps its own way of pressing a passage. The two are never on together.

**Stored.** `BookNotes.Mark` gains `sentences: List<Int> = emptyList()`, by place in the block's text, and keeps `highlight`:

| The person marks | `highlight` | `sentences` | An older build shows |
| --- | --- | --- | --- |
| A whole block | true | empty | The block highlighted |
| Some sentences | true | their places | The block highlighted |

The words of each marked sentence are kept beside it, `said: List<String> = emptyList()`. When the paragraph changes, a mark
follows its words; where they are gone, the whole block stays marked. Both shapes go into `OldDataTest`, both fields into the
notes' lanes. Sentences are cut as the PDF's prose pass cuts them, so a decimal point and "Lv. 4" do not end one.

## 6. Share

`Share…` stands in the bar between Edit… and More…. Publish… and More…'s exports go.

> **Share the guide**
> `A file to send…` *It opens in any browser, on a phone too, with the pictures inside. Send it as you would a photo. Your friend needs nothing else.*
> `A PDF…` *To print, or to send.*
> `A link that anyone can open →` *The guide on the web, at an address of its own. It needs a free GitHub account: about ten minutes the first time, one press after that.*
> *Your marks and notes stay with you, whichever you choose.*
> `Slides, or a file for Neue…`  **`Close`**

- **A file to send** is today's HTML export. On the desktop it asks where to save, then says "Saved {file}" with `Show it`, which
  opens the folder. On a phone or tablet it opens **the system's own share sheet** with the file; saving is one of its choices.
- **A PDF** is the same with the PDF.
- Neue's own export of HTML draws the person's notes when it is theirs to keep. **What is shared carries none**: it is drawn with
  `BookNotes()`, as the published page is, and without Heavy Swarm's chapters.
- **Set up already**, the third reads `Put the changes up` with "Your guide is at {address}. It has changed since {date}.", or "It is
  up as it is here." with `Open it →` and `Take it down`.

## 7. The link, the first time

> **A link that anyone can open**
> GitHub is a free service that keeps web pages. You make the page's place there once, and Neue puts the guide in it.
> `01` Make a free account, or sign in. `Open GitHub →`
> `02` Make a place for the guide. GitHub calls it a repository. Its name is filled in: press Create repository. `Make the place →`
> `03` Make a key for that place and no other. GitHub calls it an access token. Under Repository access choose Only select
> repositories, then my-guide. Press Generate token and copy what it shows: it is shown once. `Make the key →`
> `04` Paste the key here. / *Paste it here*
> *Anyone with the link can read the guide. Nothing goes up before you press the button.*
> `← Back`  **`Put the guide on the web`**

| Button | Opens |
| --- | --- |
| Open GitHub | `https://github.com/signup` |
| Make the place | `https://github.com/new?name=my-guide&visibility=public` |
| Make the key | `https://github.com/settings/personal-access-tokens/new?name=Neue&contents=write&pages=write` |

**Check these addresses when building**: what they fill in is from memory and GitHub may have changed it. If one no longer fills
the page in, the step's words must say what to choose there.

**Put the guide on the web**, in this order: read whose key it is and which repositories it opens; with exactly one, take it, with
several, ask "Which of these?"; turn its Pages on; check what is there already (`checkForeign`, unchanged, asked before anything is
replaced); write the page as Publish does; read the address back. Then:

> **Your guide is on the web**
> Anyone with this address can read it: **{address}**
> *It can take a minute to appear the first time. When you change the guide, Share has “Put the changes up”.*
> `Take it down`  `Copy the address`  **`Close`**

| What came back | Words |
| --- | --- |
| Not `github_pat_…` | That is not a key from GitHub: those begin with github_pat_. |
| 401 | GitHub did not accept that key. Make a new one with the step above. |
| It opens no repository | That key opens nothing yet. Make it again, and choose my-guide under Repository access. |
| It may not write | That key may read and not write. Make it again with the button above, which asks for both. |
| Pages refused | The guide is there, but GitHub has not turned its web page on. `Open its Pages →`, choose the branch main, and come back. |
| No network | GitHub could not be reached. Nothing went up. What you pasted is still here. |

- The key goes where it goes today (`site:github` in the secret store), and the rest into `site.json`: `repo`, `branch`, `address`.
  No field is new. Settings › Your site is unchanged.
- **`SiteLawTest` stands.** Only this button, `Put the changes up` and `Take it down` write. No action, tool or preference names them.
- **"Sign in with GitHub"** would take steps 2 to 4 away. It needs the app registered with GitHub, which is kai's to decide.

## 8. The bar

| | Reading | Editing |
| --- | --- | --- |
| Desktop | `×` {deck} … `Contents` `Edit…` `Share…` `More…` | `×` {deck} … `Undo` `Redo` **`Done editing`** |
| Phone | `×` {deck} … `Contents…` `Edit…` `Share…` `More…` | `×` {deck} … `Undo` **`Done editing`** |

- At 360 dp More… goes last into Contents…, below the chapters, when the four do not fit.
- **More…** holds what is left: Suggest, Writing style, Review Center, Writing pass, Update with {name}, Guide design, Key tagline,
  Make a deck profile. A choice that cannot be used says why under it.
- **"{name} is writing"** stands only while a run that writes this guide is under way. When it ends: "{name} wrote {n} chapters", with
  `Undo`, which takes that run's writes back. The dialog at Finish… asks nothing about chapters of the book; it still asks about
  what {name} noted.

## 9. With no network

Reading, writing by hand, marking, undoing, and the file and the PDF all work. Pictures not yet fetched are left as they are drawn
today. Only the link and {name} need a network, and each says so where it is pressed.

## 10. For the person who has written guides for months

Every guide, mark, suggestion and published page is as it was. They will notice: Publish is inside Share; Suggest and Update are
inside More; Edit has its own bar; a press on a sentence shows three words under it, where the pointer below a paragraph did
before; and marks have a list. A guide that is up stays up, and `Put the changes up` is the press Update was.

## 11. What proves it

- A hand-made book passes the guide's own checks on the scroll, the PDF, the HTML and the slides ([FORMAT §13](../guide/FORMAT.md#13-checking-guide-changes)).
- Undo: after each kind of step the file equals what it was, byte for byte but for `updatedAt`; and it refuses after another write.
- Marks: an old file reads, a new file reads in the older shape, and a mark follows its sentence through an edit before it.
- What is shared holds no note, no mark and no `swarm-` chapter, for each of the three ways.
- Each row of §7's table, against a pretend GitHub.
- A stranger goes through it again in the real app, on the desktop and the phone, before its help is written.
