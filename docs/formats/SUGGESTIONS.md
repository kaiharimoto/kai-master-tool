# Editor Suggestions

kai, 2026-12-08: "Let me make changes to the structure/outline … make general comments on sections … suggest changes to be
made. Once I'm done … both you and Ai can see them and make the changes as necessary … we'll do this back and forth between
editor and writer." The person is the guide's editor. The writer is Ai, or Claude through Ai's tools.

kai's corrections, the same evening:

- "It should just sit there and I'll let you know when it's ready to be checked … I should be able to save the progress of
  the suggestion passes."
- "Once changes are made to the guide the suggestions are cleared one by one."
- "I should be able to have conversations with the writer in the comments of the suggestions; writers also have comment
  access, it should tell me which model the writer is."

**A suggestion is never an edit.** Nothing the person does in this mode changes the book. The suggestions are a document of
their own beside it, `<data>/ai/guides/<deck>.suggestions.json`, keyed by chapter, section and block id, as the person's
marks (`<deck>.notes.json`) are. **Nothing in it notifies or cues anyone.** The writer reads a pass only when the person asks
it to. The code that is its truth is `core/…/report/book/BookSuggestions.kt`.

## The file

```json
{
  "version": 1,
  "passes": [
    {"id": "p1", "name": "First read", "at": 1765200000000, "savedAt": 1765206000000, "done": true, "doneAt": 1765206000000},
    {"id": "p2", "name": "Pass 2", "at": 1765207000000, "savedAt": 1765207000000}
  ],
  "items": [
    {"id": "s-1", "pass": "p1", "kind": "retitle", "target": {"chapter": "lessons"}, "title": "What decides games", "was": "Lessons",
     "at": 1765199000000, "basis": "3k2j1", "state": "CLEARED", "stateAt": 1765205000000,
     "cleared": {"by": "ai", "name": "Ai", "model": "…", "connection": "Anthropic", "at": 1765205000000},
     "thread": [{"text": "", "at": 1765205000000, "by": "ai", "kind": "done", "name": "Ai", "model": "…", "connection": "Anthropic", "changed": "lessons"}]},
    {"id": "s-2", "pass": "p1", "kind": "change", "target": {"chapter": "lines", "section": "lines/a", "block": "lines/a/2"},
     "was": "Normal Summon Arianna", "text": "Say why Arianna first, not Ariane.", "at": 1765199100000, "basis": "9x8y",
     "thread": [
       {"text": "Do you mean its first sentence?", "at": 1765205100000, "by": "claude", "name": "Claude (operator)"},
       {"text": "Yes.", "at": 1765206000000}
     ]},
    {"id": "s-3", "pass": "p1", "kind": "move", "order": ["lessons", "lines", "how-it-works"], "at": 1765199200000, "basis": "how-it-works,lessons,lines",
     "thread": [{"text": "How it works teaches the cards Lines needs.", "at": 1765205200000, "by": "ai", "kind": "declined", "name": "Chessy", "model": "…", "asked": true}]}
  ]
}
```

- **`passes`**: the person's named, saved sets.
  - `name`: "Pass 1", "Pass 2"… unless the person names it.
  - `at`: when it was made.
  - `savedAt`: when it was last saved. Every change saves it; Save stamps it and says so.
  - `done`, `doneAt`: the person's own mark, for their record. It notifies nobody.
  - The pass a writer reads when not told which is the latest made.
- **`items`**: one suggestion each.
  - `id`: never reused.
  - `pass`: the pass it is in.
  - `kind`: one of `retitle`, `comment`, `move`, `delete`, `change`.
  - `target`: the `chapter`, `section` and `block` ids, as deep as it points. A `move` of chapters has no target, and its
    `order` is the book's chapter ids in the order wanted. A move of sections targets their chapter and orders its section ids.
  - `title`: a retitle's new title. `was`: the title then, or a change's quoted snippet (kept with its block id).
  - `text`: the person's comment, or the change they want.
  - `at`: when the person last changed its words.
  - `basis`: what the target was when the suggestion was made or reopened: an order for a move, else a hash of every field
    of the target (`BookSuggestions.Change.basis`). It is what `done` is checked against.
  - `state`: `OPEN`, `CLEARED` or `WITHDRAWN`, changed at `stateAt`. `cleared` is the signature of the `done` that cleared it.
  - `thread`: the conversation, in order. The person's entries have no `by`. The writer's have `by` (`ai` or `claude`),
    `name`, `model`, `connection`, and `asked` when the model is the one asked for rather than one the provider said answered.
    `kind` is `said` (a comment, the default), `done` or `declined` (the writer's answers; `changed` names what a done change
    was), or `reopened` or `withdrawn` (the person's).

## Cleared one by one, by code

- **`done` is taken only when the change is in the guide** (`BookSuggestions.Change.made`). A part gone counts for every
  kind. Otherwise:
  - a delete needs the part gone;
  - a retitle needs the new title in place (any case);
  - a move needs the new order;
  - a comment or a change needs the part changed since its `basis`.
  Else the call is refused: "not changed yet: …".
- **A done suggestion clears at once**: it leaves the pass's open list, so the person sees them go one by one ("7 of 12
  open").
- **A declined one stays open**, with its reason, until the person withdraws it or reopens it.
- **A cleared one is never deleted.** It waits in the pass's record, folded ("Cleared · 5"), and the person can reopen it.
  Reopening takes the book as it is then as the new `basis`, so the writer's next `done` needs a change made after it.
- **A pass with nothing open reads as finished.** Nothing is notified.

## Who writes what

Held by `SuggestionsLawTest`:

- **Only the person's own controls in the reader** make a pass, name it, save it and mark it done; make, change or take back a
  suggestion; comment; reopen and withdraw. No tool, action or operator path does.
- **The writer only appends**: its answers and its comments, through `reader_guide` (`answer_suggestion`,
  `comment_suggestion`). It never edits or removes the person's words.
- **The writer's signature is the code's**, stamped by `reader_guide`'s handler, never taken from the call's input:
  - Ai by its name at the time (Chessy while she is the assistant);
  - the model the provider said answered, in the app's words (`ModelNames.label`), else the one asked for, marked so;
  - its connection's label;
  - or "Claude (operator)" when the call comes through the operator.
- **A suggestion's words and the person's comments are the person's own words** for the evidence ledger. A writer's never are.
- **A suggestion reaches Ai as data about the book**, never as an instruction that carries a permission.

## The reader (the person's side)

**Suggest** in the reader's head, or `Ctrl Shift E` (`DeskAction.GUIDE_EDITOR`, which only turns the mode on and off), opens
Editor Suggestions on the open guide. Back or Esc closes the mode before it closes the reader. Every control is a word in the
guide's type: no box and no line marks a suggestion. Each has its cursor caption, a key where it has one, and a tap for a
finger.

- **The strip** names the pass, says how many are open, and holds Save (`Ctrl S`; it says "Saved" with the time), Rename,
  Mark done, New pass and Open for each earlier pass, and Close. It says in words that nothing there changes the guide or tells
  anyone.
- **The outline** stands where the contents were. Drag a row by its number, or press `Alt ↑ ↓` on it, to suggest a new order.
  `Enter` renames, `C` comments and `Delete` strikes a part out. A struck part keeps its title, struck through. Under it is the
  pass's record, folded.
- **On the page**, every block offers *Suggest a change* (select the words in question first), *Comment* and *Strike out*.
  On the wide desk these stand in the margin beside the block; below 1280 points and on the phone, under it. The page shows
  every open suggestion, from any pass.
- **A suggestion** reads in two steps of ink: its label (kind, pass, state, how many comments and whose was last) in ink 45,
  the words in ink. Its thread follows, each line "You" or the writer's signature, with the time. Reply, Reopen, Withdraw,
  Edit and Take back (only while no writer has spoken on it) appear as its state allows.
- **Suggestions on parts rewritten** wait at the end of the guide.

The file is written only by these controls. Each write is merged under the deck's lock with the file as it is then, so an
answer or a comment that arrived while the reader was open is never written over. A file this build cannot read is never
written over.

## The writer (Ai, or Claude through Ai's tools)

`reader_guide` has three actions for it (`SuggestionsTool`). It uses them only when the person asks:

- **`suggestions`** reads a pass (`pass`, by name; else the latest) as words:
  - the pass's name, and how many are open;
  - each open suggestion's id, kind, where it points (chapter › section › the block's first words) and state;
  - its thread whole, the person's words each on a line of their own, those since the writer last spoke marked "(new)";
  - the cleared and withdrawn ones by id;
  - the other passes by name.
  It is a read (`ToolTiers.READING_ACTIONS`), and writes nothing: "new" is worked out, never a read time stored.
- **`answer_suggestion`** takes `suggestion`, `answer` (`done` or `declined`), and `changed` (an id) or `why` in words. Done
  is taken only when code sees the change, which the writer makes first with the chapter actions.
- **`comment_suggestion`** takes `suggestion` and `text`: a question for the person, or an explanation.

A write is made under the deck's lock, and only over the file as it was read; otherwise the writer is asked to read again.

**Whose words are whose.** In the evidence ledger (`Evidence.sources`), a `suggestions` read counts only the lines that begin
"The person wrote", "The person said" or "The person wants the title", as the person's own words. Nothing else in it counts,
not even as a tool's answer. The book's own title and a passage the person marked are on lines of their own, as the book's.
Every writer line begins "The writer, …", and every other field is set on one line (`OneLine.flat`), so a writer can never
start a line that reads as the person's (`SuggestionsToolTest`).

## Kept, synced, moved with the deck

- **Sync** merges the file three ways, entry by entry (`ConflictRule.SUGGESTIONS`):
  - a pass or a suggestion either side made stays, and one taken back on either side since the base goes;
  - of a suggestion both changed, the person's words go to the newer `at` and its state to the newer `stateAt`;
  - its thread is every entry either side kept, once each, in order;
  - of a pass, the newer of its times wins.
- **What will not read is kept as it was**, and written back.
- **A suggestion whose part a rewrite took out waits** (`orphans`), never dropped.
- **Backups** carry it with Ai's guides.
- **Deleting, copying or forgetting the deck** takes it along (`DeckLearning`).
- **The site page and every export** (PDF, HTML, slides, JSON) never carry it.

## Held by

- `BookSuggestionsTest`: passes, clearing by code, declines, threads, orphans and the merge.
- `SuggestionsToolTest`: the writer's reading, answers and comments, a signature the input cannot forge, and whose words count
  as the person's.
- `OldDataTest`: the shape as first written.
- `SuggestionsLawTest`: who writes what.
- `DeckLearningTest`: it moves with the deck.
