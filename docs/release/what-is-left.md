# What is left: the faults a person will meet

For somebody who opens the new Neue every evening. Made on 26 December 2026 from the 44 rows under "Open today" in [BUGS](../rust/BUGS.md), the rows other branches have added since, and the open lines of [LATER](../rust/LATER.md),
at the lead's base `ba76b75c8`. **How far it was checked:** each row below was looked up in the Rust source or in the branch that says it is mended. Nothing was run for this page. "Read" means that the lines are there; "by its row" means that I take the row's
word for how it shows. That 1.3.6 has the same is the rows' word too.

## I would not release without these

Both are mended already, in both apps, and only wait to be joined.

| | What happens | Why not | Mended on | 1.3.6 |
| --- | --- | --- | --- | --- |
| B105 | On a phone lying down, Shootout asks how a hand goes and **shows no card of it**. The answers can be pressed | People answer blind, the app keeps it, and it moves the cards' ratings. Nothing tells them later. The studio's own picture shows it (`fixtures/ui/shootout/trial-lying.png`) | `rust-work/r67c`, `91bead408` | The same |
| B1160 | Against the app's own player, *Undo* does not bring your turn back: the app ends its turn again at once. *End turn* pressed twice loses you a turn | Undo is what people trust when something went wrong. Its row is not on the base's list at all | `usability/practice`, `88fa2aa40` and `b64307759` | The same |

Nothing else that is open keeps anybody from opening Neue. One can lose a version of a deck, and only where a device's clock was wrong (B1009; 1.3.6 loses more). The three about sync (below, 15) can lose a setting or a line of Ai's notes, seldom.

## What people will meet, the likeliest first

Leaving out what is mended on a branch, which is the next table.

| | In their words | Row | Looked up | 1.3.6 |
| --- | --- | --- | --- | --- |
| 1 | "I can't put down my new Field Spell. It says *The Field Zone is taken*." The old one has to be sent away by hand first | B1192 (`review/c`) | Read: `duel/verbs.rs`, `NO_FIELD_ZONE` | The same |
| 2 | "On my phone the monster's numbers are cut: *600 / 1*." It reads as another number | B1065 (`hunt/duel`) | Read: the plate makes its letters smaller once, and no further (`duel/marks.rs`, `plate`) | The same |
| 3 | "There is a number in my deck where a card should be, and I can't take it out." With a card newer than the card list, or a wrong number in a file. Undo takes it out, just after it came | B923 | Read: it is drawn as words that hear no press (`builder.rs`, `number_in_place`) | The same |
| 4 | "The duel page isn't at the bottom of my phone." It is in *More…* | B182 | Read: `shell/rail.rs`, `TABS`. Which pages stand there is kai's to choose | The same |
| 5 | "The computer never attacks. I set one card and it just sat there." | B1035 | Read: with an unread number the step is none (`battle_plan.rs`, `step`) | The same |
| 6 | "The app's player lost its own effect", or Set another card than it meant to | B230, B231, B232 | Read: a chain is compared by its length alone (`match_referee.rs`), and a pass is all that is left when time is up (`search_player.rs`, `fallback`). B232 by its row | The same |
| 7 | "My friend and I finished game one, and there is no game two." Between two devices both leave and join again. In the Lounge a match goes on | B176 | Read: only `lounge/host.rs` deals another game | The same |
| 8 | "I made the letters larger, and the guide is as small as before." | B899 | Read: the page is laid out by its width. kai's to choose | The same |
| 9 | "On my small phone the cards in Shootout are tiny", upright and against an opponent | B789 | By its row, measured there | The same |
| 10 | "Under every card in Shootout it says *Cards*." With a deck that has no groups | B1151 (`usability/practice`) | Read: `deck_bench.rs`, `ALL_CARDS`, drawn by `hand_card` | The same |
| 11 | "Android wants to open every file with Neue." | B608 | Read: the manifest takes any host and any kind. To be tried on devices before it is narrowed | The same |
| 12 | "It told me to look under Settings › Ai, and there is no such page." | B950 | Its list says that the app's own sentences are mended in Rust. Left: what Ai and some refusals say | The same, and more |
| 13 | "I dragged a picture from the browser onto the card and nothing happened." Copy and paste it, or save it first | LATER 15 | By its line: the window's library hands on files alone | **It takes it** |
| 14 | "It says another program has it open, and closed." Close that program, and open Neue again | LATER 35 | Read: `main.rs`, "Another program has it open." | **It waits, and opens by itself** |
| 15 | "I changed that on my tablet, and it is the old way again." When two devices change settings or notes before they have synced. Seldom | B1007, B901, B1006 | Read: a merge is sent with the time it was made at (`sync_engine.rs`); how often, by the rows | B901 the same. **The other two came with 1.3.7's mend**, which stopped worse: 1.3.6 takes the later device's settings whole |
| 16 | "Sync never stops sending." With a phone paired to the desk for Ai. It costs battery and data, and loses nothing | B1190 (`release-prep/installs`) | Read in part: the desk writes the feed itself (`remote/desk.rs`); that it differs each time, by its row | The same |
| 17 | "I closed Neue while Ai was answering, and my question just stands there." | LATER 36 | By its line | The same |
| 18 | "In the match of two Ai's both monsters should be gone, and one stayed." | B1069 (`hunt/duel`) | By its row | The same |
| 19 | "Present's check says *e6sry7ug3 is a card slot with no cards in it*." | B944 | Read: `present_report.rs`, the same words | The same |
| 20 | "In Chessy's film I can't read *Skip*." For half a second. And small parts of the picture flash | B667, B668 | By their rows. **The flashing is kai's to decide before strangers get the app** | The same |
| 21 | "With the art full screen there is a strip of frame at the edge." | B887 | By its row | The same |

If you can only mend a few: 1, 2 and 3. Each is small, each is met in the first evenings, and each looks to a newcomer like a broken app.
2 waits for a choice (the number that battles alone, which was tried and holds, or two lines).

## Mended already, and still called open

**14 of the 44**, each on a branch that is not joined yet. Once they are, the list is 30 long. I read that the branch says so and has the commits; I did not test them again.

| Rows | Branch |
| --- | --- |
| B105, B23, B1052, B1053 (three small things of B1053 stay small) | `rust-work/r67c` |
| B752, B475, B62, B175, B617 | `rust-work/r76b`. B475's row still says "open" there: its commits are `783cfec4f` and `1767563e8` |
| B614, B966 | `rust-work/r72a-decks` |
| B641 | `rust-work/r64b-studying` |
| B238 | `hunt/duel` |
| B873 | `rust-work/r712` |

In LATER, **13 is mended too**: Windows ending the session is known by its own log at the next start, and is called no crash (`neue-host/src/session_end.rs`, asked in `neue-app/src/crashes.rs`). It has not been seen on a real Windows.

## Open, and not met in a week

- **Seldom, or only with a clock that is wrong**: B904, B1005, B1009. B117 shows nothing: two versions of the app send each other the same settings while both are open.
- **What only the app's own search and the ladder see**: B13, B97, B57, B58, B233.
- **Nothing to see**: B696, a list asked for again. B40 and B546 are the preview's.

## Worth a line in the notes of 2.0.0

What somebody would take for a fault of the new Neue, and can do something about:

- Neue closes when another program has its data open. Close that one, and open Neue again. (14)
- A picture dragged straight from a browser is not taken. Copy it and paste it. (13)
- Your old Field Spell has to go to the GY by hand before the next one. (1, unless it is mended)
- A deck shows a number for a card Neue doesn't know yet. (3; what helps is a newer card list, where the card is new)
- A match between two devices is one game. In the Lounge it goes on to the next. (7)
