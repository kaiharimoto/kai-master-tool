# The joined tree's pictures (`3903b9609f`), read by critic A, 31 December

243 pictures of 485 files, against their parent: 116 boxes in which they differ ([by-box.txt](by-box.txt), made by `sort.py`), 14 kinds. The words
beside each were compared by `sem.py`; `sheet.py` lays before and after side by side. Opened by eye: one or more of each kind and most that stand
alone, 69 in all. The rest were judged by their box and their words.

| Kind | Which | From |
| --- | --- | --- |
| 1 | An upright phone's tabs: Duel for Shootout, the page that is on marked | usability |
| 2 | A phone lying down: names for numbers at the left, with Settings | usability |
| 3 | The table on a phone: it stands a little higher, and the hand shows its foot | the tabs' height |
| 4 | Ai's face, a moment further, and its count of tokens (41k and 42k to 43k) | its tools have grown |
| 5 | The setup: *Light or dark*, what the app asks for by itself, *Privacy*, a name for the Lounge, Google Drive | usability, r713 |
| 6 | Settings: example.com for a real address; what the app asks for | hunt, 107 |
| 7 | *Keep this computer awake* in Start a swarm | IMPROVEMENTS |
| 8 | The rail and More say what each page is for; New deck, Import and Export stand higher in More | usability |
| 9 | Prep on a phone: odds above the plan, rounds first on The day, *Show the list alone* | `prep`, `judge`, `day` |
| 10 | A dialog on a phone has *Done*, and New duel, Replays and the Mapper's line fade the whole window | LATER 49 |
| 11 | New duel: choices go on to a second line; the Lounge is not offered where it is not set up | hunt/duel |
| 12 | What the log counts of a finished match of Ai; *1-0, game 2 of 3* and *Next game* after a duel | B1068, matches |
| 13 | Siding keeps the room of a side's cards where there are none yet, so the deck is drawn smaller; *deck…* | the siding rows |
| 14 | The World: *Settings › Assistant › Connections*, the hour, a run's number; *Mute* in a take's bar | B950, 119 |

## What is wrong

1. **Ai's face has no eyes**: `world/status-waiting.png` and `world/status-running-phone.png`. The pictures' app has Ai turned off, and
   `ai/face.rs` `follow` steps no face then, so it is drawn as it is before its first step. All eight `status-` shots drawn by the Rust app are so
   (tried, after 0, 1 and 2 ticks); the other six in the tree are still Kotlin's. No test sees it, for a face is left out of what is compared.
   A fault of the pictures, by reading: in the app the figure wakes with a turn of Ai's, and then Ai is on and its face is stepped.
2. **Two names for one thing**: More on a phone says *Ink, the dark theme* (`shell/commands.rs:317`; in the words of `frame/phone-menu`, below what is
   seen), and the setup and Settings say *Light* and *Dark* now.
3. *Should*: a mouse's pointer stands in a phone's picture, `settings/sync-webdav-phone.png`, for it was pressed with a mouse.
4. *Should*: `ai/crew.png`, `ai/crew-tall.png`, `ai/crew-proposed-tall.png` still say *Settings › Ai*, which the app does not: the pictures are
   drawn with `places::as_the_studio(true)`. Now that they are ours, that can go.
5. *Could*: *Start a swarm* says "It asks in the Questions tray" (`ai/crew/start.rs:484`); no place on the screen is called that.
6. *Could*: on a phone some dialogs fade the tabs and the page's name (`duel/library`, `records`, `host`, `join`) and others leave them
   (`duel/combos`, `shootout/hands`, `shootout/trust`). Each is as Kotlin had it or as was chosen, but side by side they are two looks.
   **Which is right**, asked by the lead: the whole window fades, tabs and page's name too, on a phone, because what stays bright looks as if it could be pressed, and
   while a dialog fills a phone its *Done* is the one way on.
7. *Could*: a day and an hour stand in some (`prep/plan-phone`, `decks/versions-phone`, the World's), so they move each time they are drawn.

Looked for and not found: a sentence cut that was whole before, one over another, a box too small for its words. In `ai/crew.png` the last
sentence goes on below the fold of a dialog that scrolls; `crew-tall` shows it whole. In `duel/match-over.png` the bar cuts its sentence, and the log
beside it has it whole. In the duel lying down at its lowest, *Search* is gone from the names at the left on purpose; More has it.
