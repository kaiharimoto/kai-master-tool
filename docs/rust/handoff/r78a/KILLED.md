# What a phone loses when it ends the app out of sight

r78a, 1 January 2027, at 9a0ab1053f. Android says `Stop` to an app that leaves the screen, and may end it after that without a word. **Kept** is what is in a file by then
(`Host::out_of_sight`, `neue-host/src/lib.rs`, and `save` before it in `neue-android/src/shell.rs`). **By reading**, where no test is named. Kotlin's app writes at the same moment what
`NeueHolders.keepAll` names, and nothing of the lists of what is lost is in it; the one page that Android itself keeps anything of is Settings (its topic and its search, `SettingsNavigator.kt`), which
this app opens afresh. So what is lost here is lost there too.

## Kept

| What | Held by |
| --- | --- |
| The deck, whatever *Auto save* says; the settings; a web's notes; an event half made; the World's file in the editor; the duel in play; what is typed to Ai and the messages that wait | `neue-host/tests/killed.rs`; the deck with *Auto save* off by the Android shell alone, which that test does not run |
| A round written down; who the next one is against (B1665, lost in Kotlin's) | `killed.rs` |
| A reason or a note in Siding | each letter is saved in the deck (`save_siding`) |
| Words on a slide, the speaker's notes, names | the slide's own pending write, pressed through (`present::holder::out_of_sight`) |
| A guide's suggestions once added; a note once kept | written as they are pressed |
| The Companion's match, its clock with it, and its notes | `companion/match.json`, as it changes |

## Lost, and a person's own words, the longest first

| | What | Where it lives | My advice |
| --- | --- | --- | --- |
| 1 | The words of a guide edited in its *Edit* dialog: a section, the style, the methodology. Pages of writing | `TextEditor`, `reader/editors.rs` | Mend |
| 2 | A file of Ai's memory, edited by hand. Closing the dialog saves it; being ended does not | `Memory.typed`, `ai/memory.rs` | Mend: the same save, out of sight |
| 3 | A note or a suggestion in a guide, half written. Closing the reader keeps it while the app is there | `Books.left`, `reader/shelf.rs` | Mend |
| 4 | A review's reason and counterexample, and its scope | `reader/reviews.rs` | Mend |
| 5 | What a crew is to do (at a desk alone); what the slides are to become; what Ai got wrong and why | `ai/crew/start.rs`, `pages/present/with_ai.rs`, `ai/again.rs` | Mend, with 1, 3 and 4 in one way |
| 6 | A line: an answer to what Ai asks, a *why* in the tray, a replay's note, the duel's and the Lounge's chat, a phone's brief to the desk, a rubric's line | each in its dialog or page | Leave |

## Lost, and a few clicks to have again: leave

A picture attached to Ai and not sent (said so in `ai/unsent.rs`) · the pool's search and filters · a game half logged in *Practice* · the cards of an opponent being made in Siding ·
a siding drill under way · names and figures in start cards · a connection being set up, whose key is on purpose kept nowhere · the page that was open · undo.

## Done (B1674, a0e9fa2adc and 05ab547f28)

1 to 5 are mended as the next part says; 6 and the clicks are left. `neue-pages/tests/drafts.rs`, `lint.rs` and `ai_memory.rs` hold it. To know:

- The file is `ai/run/drafts.json`. The older app empties that folder of what it does not know, so a draft is gone once that app was started. That is all it takes.
- A crew is begun at a desk alone, so a phone meets 5 in the slides' *Build* and *Restyle* and in *Never again*.
- A draft over something that was deleted meanwhile (a passage taken out of its guide) is not asked for again. It lies in the file until its deck is deleted.
- What Ai marked in *Never again* is known by its own words: an update that changes how they are kept lets such a draft lie.
- A memory file that cannot be saved, the disk full or Ai's newer version in its place, waits in the same file and stands in the editor again over what it was begun on.
- The walk ends the app behind a guide's style, a note, a review's scope, *Restyle* and Ai's memory. On the stand-in all five were there again; no Android yet.

## How 1, 3, 4 and 5 are mended

One file of this device alone, beside `ai/run/unsent.json`: what each dialog held, by what it was of (the guide, its part, and what was there when it was begun). It is written out of sight and only where
something is unsaved. Nothing opens by itself: the next time the same thing is opened, the words stand in it as they were left, as Ai's box does today. Where the saved text has changed since, the
editor's own *Saved elsewhere* asks (1), so nothing newer is written over. It goes when the words are saved, cancelled, or the guide is deleted.
