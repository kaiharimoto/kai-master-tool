# Release notes fragment — Editor Suggestions on the reader's guide (`claude/guide-textbook`)

*Both tracks (it changes `:core`, Neue's reader and Ai's tools); the coordinating session folds it into the release it ships in.*

## New: Editor Suggestions — edit the guide as its editor

- **Suggest, never edit.** In the reader, **Suggest** (or `Ctrl Shift E`) lets you mark the guide up. Nothing you do there
  changes the book.
- **Passes you save and come back to.** Your suggestions go into a named pass, saved as you work; Save (`Ctrl S`) says when.
  Open an earlier pass to continue it, start a new one, or mark one done for your own record.
- **Nothing tells anyone.** When a pass is ready, ask Ai in the app, or Claude, to read it. Nothing is sent and nothing starts
  a run by itself.
- **The outline.** Rename a chapter or section where it stands. Drag a row by its number, or press `Alt ↑ ↓`, to suggest a
  new order. Strike a part out with your reason, or comment on it.
- **On the page.** Under every block (in the margin on a wide desk): *Suggest a change* on the words you select, *Comment*,
  *Strike out*.
- **Cleared one by one.** When the writer makes a change you asked for, that suggestion clears at once; the app checks the
  change is really in the guide. You see how many are left ("7 of 12 open"). Cleared ones wait, folded, in the pass's record,
  and you can reopen any. A declined one stays open with the writer's reason until you withdraw or reopen it.
- **Talk it through.** Every suggestion has a thread. Reply to the writer, and read its questions and answers, each signed with
  who wrote it, the model and the connection.
- **Your words are yours.** What you write counts as your own words when Ai checks its numbers. The writer's never do. Your
  suggestions never reach the site or an export.

## Needs these versions on every synced device

Older builds never open `guides/<deck>.suggestions.json`, and their sync carries it as a plain file, the newer copy winning.
Merging two devices' suggestions entry by entry needs this build on both.

## Stored data

One new file per deck, `<data>/ai/guides/<deck>.suggestions.json`, synced, backed up, and copied or deleted with the deck. No
preference, schema or deck-file change. One new keyboard action, `GUIDE_EDITOR` (`Ctrl Shift E`).
