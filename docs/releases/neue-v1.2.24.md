Neue 1.2.24 (APK v1.4.99): Editor Suggestions on the guide, a cleaner corner and deck counts, a fix for the redesign's squashed side deck, and Claude at your desk.

## Editor Suggestions on the reader's guide

- **Suggest, never edit.** In the reader, **Suggest** (or `Ctrl Shift E`) lets you mark the guide up as its editor. Nothing you do there changes the book.
- **Passes you save and come back to.** Suggestions go into a named pass, saved as you work. Open an earlier pass, start a new one, or mark one done for your own record.
- **Nothing tells anyone.** When a pass is ready, ask Ai in the app, or Claude, to read it. Nothing is sent and nothing starts by itself.
- **The outline.** Rename a chapter or section where it stands, drag a row (or `Alt ↑ ↓`) to suggest a new order, strike a part out with your reason, or comment on it.
- **On the page.** Under every block (in the margin on a wide desk): *Suggest a change* on the words you select, *Comment*, *Strike out*.
- **Cleared one by one.** A suggestion clears when the app sees the change really made in the guide. Declined ones stay open with the writer's reason.
- **Talk it through.** Every suggestion has a thread with the writer. Each writer comment is signed with who wrote it, the model and the connection, stamped by the app.
- **Your words are yours.** What you write counts as your own words when Ai checks its numbers; the writer's never do. Suggestions never reach the site or an export.

## The builder

- **Deck counts on one line**: "Main 40 · Extra 15 · Side 15" over the main deck, the live counts with no 40–60 range. On a narrow phone it shows the numbers alone; a screen reader always hears the words. On a tight tablet row the As is / Fitted / Separate switch becomes its menu so the whole line fits.
- **The corner is the page's title alone** ("01 Builder"); pressing it opens the index. The app's icon is Ai's mark: the window, the taskbar, and the tablet and phone launcher (with a themed-icon layer for Android 13). With Ai disabled, the window icon is the plain mark.
- **Cards always keep their shape.** A card that runs short of room is never squashed.

## Claude at your desk

- **The hold ends when Claude reads Ai's message.** A message from Ai still holds every call that acts until Claude has read it; the wait after the read is gone.
- **Claude may keep a crew's write that read from outside the app once it has read it**, verified or not (never Ai's own code: that stays your Keep). An unverified Keep is journalled "read, not verified", rests on no proof and sets no check. Heavy Swarm drafts and writes in a conversation this desk does not know stay verified-only.
- **A crew started from your phone can be told to read nothing from outside the app.** The phone signs the switch; a desk without this build refuses such a start rather than run it outside.
- `reader_guide` can add one section to a chapter without rewriting the rest.

## Under the hood

- Ai's face runs on one clock the tests can step, so its cadence test is exact.
- The app's tests start from an empty test folder every run.

## Stored data

- One new file per deck, `<data>/ai/guides/<deck>.suggestions.json`, synced, backed up, and copied or deleted with the deck. Older builds sync it as a plain file, the newer copy winning; merging two devices' suggestions entry by entry needs this build on both.
- The logo setting is no longer offered; its stored value is kept and read.
- No preference renamed, no schema change, no deck-file change. One new keyboard action, `GUIDE_EDITOR` (`Ctrl Shift E`).
