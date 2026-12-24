# Coming from another tool

24 December, by its builder and not by a newcomer. The Rust app: Import pressed in the release build at a desk, on Linux; everything else by a
scratch test that hands the window the same files a drop does. Kotlin and the phone **by reading the code**; no phone was used. The cards were made up.

## What one has, and what takes it

| What they bring | At a desk | On a phone |
|---|---|---|
| One `.ydk` | Import, and it is the deck on the builder, saved by itself | Import, a file |
| 200 of them | Kotlin: Import 200 times. Rust: the same, or all dropped on the window at once, which nothing says | Import 200 times |
| A `ydke://` code | **No way in**, though Export writes one | No way in, unless it is in a QR code |
| A decklist as text | **No way in** without Ai connected, though Export writes one | The same |
| A photo of a list | Ai connected, and only then. Dropped on the window in Rust: "Point at a card, then drop the picture to make it its art" | The same, by attaching it |
| A QR code from a friend's phone | **No way in** | Import, by the camera or from a picture |

**Time to a deck that is theirs:** three presses for one file. 200 files dropped in Rust: under a second in a debug build, and every one is in the
library, but the last, which is on the builder and is saved with the next change or the next deck.

## What holds

Names keep their accents and their kanji. A line that is no card is counted ("2 lines skipped"). A deck on the builder is saved before another takes its
place, and with Auto save off it is asked about. A file with a BOM, with Windows' line ends, or in an old encoding with a name in it is read. "Issues" names each card the app does not know by its number. A
file that cannot be opened says so in Rust. Undo takes an import back.

## Faults

| Number | What happens | Where | Which |
|---|---|---|---|
| B870 | A file with no deck in it (a web page saved as `.ydk`, an empty file, a `ydke://` line) takes the builder's place as an empty deck: "Imported 0 cards". A QR code with no deck in it is refused ("That code holds no deck.") and leaves the deck where it is; a file should be too | `DeckBuilderState.importFromFile`; `imports.rs` `document` | Both |
| B871 | With Auto save off, four files dropped together: the first is taken, the others each ask "Keep the unsaved deck?" at once, and one answer closes them all. Two of the four were in the library or on the builder after it, two nowhere, and nothing said so | `imports.rs`, `unsaved.rs` | Rust, which alone takes a dropped deck |
| B872 | A card the app does not know has no mark in the deck and cannot be pressed: 40 of them are an empty page under "Main 40". Kotlin draws its number in its place | `builder.rs` `section_pane`, `let Some(card) … else { continue }`; Kotlin `DeckColumn.kt` 1310 | Rust |
| B873 | A `.ydk` in UTF-16, which Windows' Notepad calls "Unicode", is "0 cards, 45 lines skipped" | `Files.kt` `readText`; `system.rs` `from_utf8_lossy` | Both |
| B874 | A file that cannot be read is nothing at all in Kotlin: the dialog closes and the app is as it was | `Files.kt` `getOrNull` | Kotlin |

Small: "Imported 1 cards."

## Proposed, none of it built

1. **Import takes what Export gives.** One Import at a desk too: files, "Paste a code or a list", a picture of a QR code. Pasting on the Decks page or the
   builder with no field in hand does the same. The reading is there already, since Ai's `import_deck` reads all three.
2. **Many files at once.** The file dialog takes several, or a folder; they go to the library, not one after another through the builder, and one line says
   how it went: "198 decks added. 2 could not be read" with their names.
3. **Not twice.** The same folder dropped again makes 400 decks of 200, each name twice. A deck whose name and cards are there already is left, and counted in that line.
4. **Say which.** "2 lines skipped" opens the lines. "Imported 40 cards" says "3 the app does not know" when it is so.
5. **Say that a drop works,** on the empty Decks page: "or drop your .ydk files here".
6. **The setup's third step** ("Bring your decks") is where these people are first met: it takes one file. It could take the folder.
