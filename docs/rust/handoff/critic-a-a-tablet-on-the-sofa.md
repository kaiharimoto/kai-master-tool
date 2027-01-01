# A tablet held upright, on the sofa

1 January 2027, critic A, on `rust-work/r710a-sync` at `27e7deb92b`, a tablet upright (800 × 1280), pressed by a finger through the app's own touch code, everything made up. The reader's guide, a course half studied, and a question of Ai's with three answers. Not walked: a real tablet, its keyboard, sound, a guide with a home page of its own.

| What | By finger | |
| --- | --- | --- |
| Reading a guide | Opens by *Guide*; the page is the whole screen, one column, a card's picture beside its words. A tap on *Figure 2.1* lays that place over the page, *Close* goes back and *Continue here* goes on from it | Very good |
| Finding a chapter | *Contents*, at the top left: every chapter and passage, and the search | Good |
| Marking | *Highlight*, *Note*. The keyboard comes with *Note*, as it should | See 1 and 2 |
| Answering Ai | "What I heard", the question, the two cards, three answers in one's own hand's reach. One tap answers; no keyboard; *Or say it your way* brings it | Very good |
| Seeing the deck meanwhile | The panel lies over two thirds of it: three cards of ten in a row | See 3 |
| **Reading a course's notes** | **There is no way**, on no device | See 4 |

## Must

1. ***Highlight* and *Note* stand under every paragraph of the guide**, on whatever is touched, eight pairs on one screen. At a desk they come with the pointer. They are for one passage in fifty and are read at every one. A tap on a paragraph brings its pair, a second tap or the next paragraph takes it away, and what is marked shows it, as now. By its code 1.90.3 does the same (`BookReader.kt`, `if (hot || touch || …)`).
4. **A course's notes can be read by Ai and by nobody else.** The app takes them chapter by chapter, for hours and for money, and says "2 of 4 chapters"; only Ai's tools open the files (`notes_path` is asked for in `tools/learn.rs` and `study/tools.rs` alone, and 1.90.3 is the same). The notes on a replay can be read, in *Replays…*. Beside it: *Notes…*, a chapter at a time, as a
   page to read, with the course's address on it. They stay on the computer that studied, so a tablet does not have them at all: say that there, or carry the notes (words, a few hundred kB) and not the pages.

## Shoulds

2. *Keep* and *Cancel* under a note are 24 high and a thumb's breadth apart, and *Highlight* lies straight under them. Everything else on a tablet is 48. *Cancel* beside *Keep* loses what was written; give them the height, or let *Cancel* of a written note ask by an *Undo*.
3. On an upright tablet Ai's panel could stand under the deck, as it does on a phone, and not over it: while one answers "Which of these two is your starter?" the deck is what one looks at.
- "Kept on this computer", "Every DuelingBook replay kept on this computer": the strip says it on any device. "On this device".
- "1 messages" in the list of conversations.
