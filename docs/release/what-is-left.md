# What is left: the faults a person will meet

For somebody who opens the new Neue every evening. Made on 26 December 2026 and read again the same day, 04:30 UTC, at the lead's base `21d00d10e`: the 40 rows under "Open today" in [BUGS](../rust/BUGS.md), what the branches not joined
yet say of them and have added, and the open lines of [LATER](../rust/LATER.md). **How far it was checked:** each row below was looked up in the Rust source or in the branch that says it is mended. Nothing was run for this page. "Read" means that
the lines are there; "by its row" means that I take the row's word for how it shows. That 1.3.6 has the same is the rows' word too.

## Nothing that is open keeps the release back

The two that did are mended and joined: B105 (a phone lying down asked how a hand goes and showed no card of it) and B1160 (*Undo* did not bring your turn back from the app's own player).

One can still lose a version of a deck, and only where a device's clock was wrong (B1009; 1.3.6 loses more). The three about sync (below, 15) can lose a setting or a line of Ai's notes, seldom.

**Join these eight first.** They are mended in both apps on branches not joined yet, and are met in the first evenings or never stop. Below they are left out. I read that the branches say so and have the commits; I did not test them.

| | In their words | Mended on |
| --- | --- | --- |
| B1192 | "I can't put down my new Field Spell. It says *The Field Zone is taken*." The app's own Search still does not do it | `rust-work/r62-book`: `b171c7822`, `de841f7c9`, `b197a3f5c`, `2bbf94e45` |
| B1065 | "On my phone the monster's numbers are cut: *600 / 1*." The number that battles stands alone now | `rust-work/r72a-decks`: `3ff97b4fa` |
| B1190 | "Sync never stops sending", with a phone paired to the desk | `rust-work/r710a-sync`: `ad9c059e1`, `1f4d76bdf`, `92d8d5cc2`, `a5048cb1c` |
| B1191 | "I press *Open* beside the data folder and nothing happens" | `rust-work/r72a-decks`: `47e6e778c` |
| B1194 | With the system's largest letters a phone lying down shows no hand to judge | `rust-work/r72a-decks`: `97262465c` |
| B614 | A question in the Shortcut window stays after the table it was asked on has moved | `rust-work/r72a-decks`: `0d532fcad` |
| B617 | "*Say the moves aloud* reads nothing of the other player's" | `rust-work/r76b`: `5e5117c43`, `8b8475d7a`, `e20c0fdaf` |
| B1202 | On a phone, after *Undo* against the app's own player the table stands still and nothing says why. What B1160's mend left | `usability/practice`: `534787f5e`, `6d1c461ca` |

Four more wait on `improve/a`: B923, B1151, B1159 and LATER 35.

## What people will meet, the likeliest first

Leaving out what is mended on a branch. A number that is missing here was mended; the others keep theirs, since other pages name them.

| | In their words | Row | Looked up | 1.3.6 |
| --- | --- | --- | --- | --- |
| 4 | "The duel page isn't at the bottom of my phone." It is in *More…* | B182 | Read: `shell/rail.rs`, `TABS`. Which pages stand there is kai's to choose | The same |
| 5 | "The computer never attacks. I set one card and it just sat there." | B1035 | Read: with an unread number the step is none (`battle_plan.rs`, `step`) | The same |
| 6 | "The app's player lost its own effect", or Set another card than it meant to | B230, B231, B232 | Read: a chain is compared by its length alone (`match_referee.rs`), and a pass is all that is left when time is up (`search_player.rs`, `fallback`). B232 by its row | The same |
| 7 | "My friend and I finished game one, and there is no game two." Between two devices both leave and join again. In the Lounge a match goes on | B176 | Read: only `lounge/host.rs` deals another game | The same |
| 8 | "I made the letters larger, and the guide is as small as before." | B899 | Read: the page is laid out by its width. kai's to choose | The same |
| 9 | "On my small phone the cards in Shootout are tiny", upright, on 360 dp and against an opponent | B789 | By its row, measured there | The same |
| 11 | "Android wants to open every file with Neue." | B608 | Read: the manifest takes any host and any kind. To be tried on devices before it is narrowed | The same |
| 12 | "It told me to look under Settings › Ai, and there is no such page." | B950 | Its list says that the app's own sentences are mended in Rust. Left: what Ai and some refusals say | The same, and more |
| 13 | "I dragged a picture from the browser onto the card and nothing happened." Copy and paste it, or save it first | LATER 15 | By its line: the window's library hands on files alone | **It takes it** |
| 15 | "I changed that on my tablet, and it is the old way again." When two devices change settings or notes before they have synced. Seldom | B1007, B901, B1006 | Read: a merge is sent with the time it was made at (`sync_engine.rs`); how often, by the rows | B901 the same. **The other two came with 1.3.7's mend**, which stopped worse: 1.3.6 takes the later device's settings whole |
| 17 | "I closed Neue while Ai was answering, and my question just stands there." | LATER 36 | By its line | The same |
| 18 | "In the match of two Ai's both monsters should be gone, and one stayed." | B1069 (`hunt/duel`) | By its row | The same |
| 19 | "Present's check says *e6sry7ug3 is a card slot with no cards in it*." | B944 | Read: `present_report.rs`, the same words | The same |
| 20 | "In Chessy's film I can't read *Skip*." For half a second. And small parts of the picture flash | B667, B668 | By their rows. **The flashing is kai's to decide before strangers get the app** | The same |
| 22 | "The arrow of my attack still stands over the life points." Until the Battle Phase ends. And as a monster is carried onto the other player, *Attack directly* cannot be read | B1077, B1076 (`hunt/duel`) | By their rows, seen there in Rust | The same |
| 23 | "On my phone lying down the phases are cut through their letters" | B1075 (`hunt/duel`) | By its row | The same |
| 24 | "The combo I kept plays as another line." A Spell put on the chain twice, a Flip Summon in Defence Position; or it stops at a Summon in Defence Position | B1078, B1079 (`hunt/duel`) | By their rows | The same |
| 25 | "In the Lounge I attacked, and nobody says what it comes to." Each takes off their own life points by hand | LATER 38 | By its line | The same |
| 26 | "I answered the report of my scheduled run, and Ai knows nothing of it." | B477 | By its row. kai's to choose | The same |
| 21 | "With the art full screen there is a strip of frame at the edge." | B887 | By its row | The same |

If you can only mend a few more: **23, 22 and 24**, which are the table's own and need no choice. 4, 8, 9, 20 and 26 each wait for one.

In LATER, **13 is mended too**: Windows ending the session is known by its own log at the next start, and is called no crash (`neue-host/src/session_end.rs`, asked in `neue-app/src/crashes.rs`). It has not been seen on a real Windows.

## Open, and not met in a week

- **Seldom, or only with a clock that is wrong**: B904, B1005, B1009. B117 shows nothing: two versions of the app send each other the same settings while both are open.
- **What only the app's own search and the ladder see**: B13, B97, B57, B58, B233.
- **Ai against Ai is held to fewer rules than a person reads into it**: B1068. A model that miscounts its Normal Summons wins by it, and the record counts it.
- **A swarm can pass its budget** by one call for each agent at work, each time the app ends under it, and nothing says so: B1152 (LATER 39).
- **Only at Android's very largest letters**: LATER 30 to 34, words cut on the bars.
- **Nothing to see**: B696, a list asked for again. B40 and B546 are the preview's.

## Worth a line in the notes of 2.0.0

What somebody would take for a fault of the new Neue, and can do something about:

- A picture dragged straight from a browser is not taken. Copy it and paste it. (13)
- Where B1192 is not joined: your old Field Spell has to go to the GY by hand before the next one.
- A match between two devices is one game. In the Lounge it goes on to the next. (7)
