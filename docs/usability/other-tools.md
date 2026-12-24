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

B870, B871, B872 and B873 are mended on this branch, each with its test; B874 waits for the switch. Still open: the Lounge's web page reads an uploaded file
as UTF-8 (`app/guest` `Web.kt`, `chooseText`), so a UTF-16 deck has no cards there (critic A).

## One way in

**The goal in a player's words:** "Here is what I have. Put it in." They do not know whether it is a code, a list or a file, and should not have to.

**There is one Import**, on Decks, on the builder and in the setup's third step, and it is one sheet called **Bring decks in**:

> Paste a code or a decklist here, or drop your files anywhere in the window.
>
> [ a field of several lines ]
>
> Choose files… · Choose a folder… · *on a phone:* Scan a code · A picture

- **Whatever arrives is looked at, never asked about.** A `ydke://` code, the app's own code, a list as text, `.ydk`, `.ydkx`, `.ydkw`, a folder with folders in it, a
  picture with a QR code. What it is, the app says.
- **The sheet is not needed.** Dropping on the window, or pasting words on Decks or the builder with no field in hand, is the same as opening it. A picture dropped on
  the builder is looked at for a code first; with none in it, it is a card's art as today.

**One deck** goes as it goes now: onto the builder, saved, "Imported 40 cards" with Undo. Three presses stay three.

**More than one** never go through the builder, so nothing there is asked about or replaced. The sheet says what it found and adds nothing yet:

> **38 decks found**
> 33 new
> 3 already here · *Show*
> 2 not read · *Show*
>
> **Add 33 decks** · Cancel

*Show* opens the lines in place, each with its name and one reason:

> Reed Boat · already here as "Reed Boat"
> Clay Pot · the same name as one of yours, other cards · added as "Clay Pot 2"
> page.ydk · holds no cards: 2 lines in it could not be read
> Tin Kettle · 3 cards the app does not know · added, their numbers in their places

After it, on Decks, with the new ones first: "33 decks added", with Undo, which takes those 33 out again and nothing else.

**Never twice without saying.** A deck is here already when each section holds the same cards as many times, whatever their order and whichever artwork
(`CardIdentity`), not when its name is the same. Such a one is left out, and pressing it takes it in all the same. The same name over other cards is a deck of its own and gets a
number. Nothing of the library is ever replaced by an import. For one deck: "You have this deck as ‘Reed Boat’", with *Open it* and *Add it again*.

**A list as text.** Lines like "3 Made-up Lantern", "Made-up Lantern x3", and headings, as `deck_list` reads them for Ai today, now without Ai. A line it cannot place stands
under the deck with the nearest names to press, and Add waits for no one: a line left is left out, and counted.

**A photo of a list** has no code in it. The sheet says so in one line: "No code in this picture. Ai can read a photo of a decklist", which goes to Ai with the picture attached
where Ai is connected, and to its setup where it is not.

**While it works** the count goes up in the sheet's own line and Stop keeps what was found. The reading is off the window's thread. One file is at most 64 MB, as now.

**What there is to build it from:** `deck_exports::read_codes`, `deck_file::text` and `refusal`, `card_words::deck_list`, the web codec, and the QR reader Android's import has. New: the
list of what was found and how each is judged, in core with tests; saving many in one go with one Undo; the sheet.

**Tried on strangers before it is called done:** 40 files from another tool with two broken and three they already have; a code from a website; a list copied from a post.
It holds when each is in without help, and they can say how many decks they have and which did not come.

**Smaller, and worth having alone:** "or drop your .ydk files here" on the empty Decks page, since the Rust app takes them today and says so nowhere.
