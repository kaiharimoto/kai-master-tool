# What is left: the faults a person will meet

For somebody who opens the new Neue every evening. Made on 26 December 2026 and read again on 1 January 2027: the 68 rows under "Open today" in [BUGS](../rust/BUGS.md) that are the new Neue's too, and the open lines of [LATER](../rust/LATER.md).
**How far it was checked:** each row below was looked up in the Rust source, or is told by its row. Nothing was run for this page. "Read" means that the lines are there; "by its row" means that I take the row's word for how it shows. That 1.3.6 has the
same is the rows' word too.

## Nothing that is open keeps the release back

One can still lose a version of a deck, and only where a device's clock was wrong (B1009; 1.3.6 loses more). The three about sync (below, 15) can lose a setting or a line of Ai's notes, seldom. Everything that stood here as mended on a branch is joined.

## What people will meet, the likeliest first

A number that is missing here was mended; the others keep theirs, since other pages name them.

| | In their words | Row | Looked up | 1.3.6 |
| --- | --- | --- | --- | --- |
| 4 | "The duel page isn't at the bottom of my phone." It is in *More…* | B182 | Read: `shell/rail.rs`, `TABS`. Which pages stand there is kai's to choose | The same |
| 5 | "The computer never attacks. I set one card and it just sat there." | B1035 | Read: with an unread number the step is none (`battle_plan.rs`, `step`) | The same |
| 6 | "The app's player lost its own effect", or Set another card than it meant to | B230, B231, B232 | Read: a chain is compared by its length alone (`match_referee.rs`), and a pass is all that is left when time is up (`search_player.rs`, `fallback`). B232 by its row | The same |
| 7 | "My friend and I finished game one, and there is no game two." Between two devices both leave and join again. In the Lounge a match goes on | B176 | Read: only `lounge/host.rs` deals another game | The same |
| 8 | "I made the letters larger, and the guide is as small as before." | B899 | Read: the page is laid out by its width. kai's to choose | The same |
| 9 | "On my small phone the cards in Shootout are tiny", upright, on 360 dp and against an opponent | B789 | By its row, measured there | The same |
| 12 | "It told me to look under Settings › Ai, and there is no such page." | B950 | Its list says that the app's own sentences are mended in Rust. Left: what Ai and some refusals say | The same, and more |
| 13 | "I dragged a picture from the browser onto the card and nothing happened." Copy and paste it, or save it first | LATER 15 | By its line: the window's library hands on files alone | **It takes it** |
| 15 | "I changed that on my tablet, and it is the old way again." When two devices change settings or notes before they have synced. Seldom | B1007, B901, B1006 | Read: a merge is sent with the time it was made at (`sync_engine.rs`); how often, by the rows | B901 the same. **The other two came with 1.3.7's mend**, which stopped worse: 1.3.6 takes the later device's settings whole |
| 18 | "In the match of two Ai's both monsters should be gone, and one stayed." | B1069 | By its row | The same |
| 19 | "Present's check says *e6sry7ug3 is a card slot with no cards in it*." | B944 | Read: `present_report.rs`, the same words | The same |
| 20 | "In Chessy's film I can't read *Skip*." For half a second. And small parts of the picture flash | B667, B668 | By their rows. **The flashing is kai's to decide before strangers get the app** | The same |
| 25 | "In the Lounge I attacked, and nobody says what it comes to." Each takes off their own life points by hand | LATER 38 | By its line | The same |
| 26 | "I answered the report of my scheduled run, and Ai knows nothing of it." | B477 | By its row. kai's to choose | The same |
| 27 | "The deck I deleted is back." Where another device synced while the place looked empty to it: a server's disk not there, or a list that came short. Delete it again | B1164 | By its row | The same |
| 28 | "The copy I deleted, *Moss (from Desk)*, is back." Once, where two devices settled one deck at the same moment. Synced in turn it does not happen | B1236 | By its row | The same |
| 29 | "Over a slow line I press, and nothing happens for two seconds." A friend in the Lounge. The move does arrive | LATER 44 | By its line | The same |
| 30 | "One of the night's agents failed, since the provider was busy." A provider that stays busy for minutes ends an agent after two more tries | LATER 41 | By its line | The same |
| 21 | "With the art full screen there is a strip of frame at the edge." | B887 | By its row | The same |
| 31 | "On my phone *Shuffle* on the Deck reads *S…*" | B1403 | By its row | The same |
| 32 | "The attack's arrow stays over my life points" | B1077 | By its row | The same |
| 33 | "I cannot read what happens if I let go over their life points" | B1076 | By its row | The same |
| 34 | "My app was gone for a moment in a duel at home, and we cannot go on with it" | B1341 | By its row | The same |
| 35 | "Ai's undo took back my own change" | B1333 | By its row | The same |
| 36 | "TalkBack does not read me the guide" | B1430 | By its row | The same |
| 37 | "I cannot undo that line of the swarm's." Keep the line you proved, then delete the entry on the playbook's page | B1448 | By its row | The same |
| 38 | "I opened Neue again, and what the swarm changed has no *Keep* and no *Undo* any more." The changes stand; Heavy Swarm's report still reaches its own | B1463 | By the walk of usability, 31 December | The same, by reading alone |
| 39 | "At the event I brushed the ×, and round 3 was gone." Log it again: it gets the next number | B1486 | Read: `prep/practice.rs` | The same |
| 40 | "My screen reader says nothing when Ai answers, or when I draw a card." A person who hears the app and does not see it | B1478 to B1485 | Heard with a real screen reader on Linux, 31 December | Not tried |
| 41 | "The computer went off in the middle of the night, and one thing the swarm had just written stands there with no *Keep* and no *Undo*." Only if it ends in that very moment, some thousandths of a second. Delete it by hand | B1494 | By reading, both apps (hunt/ai). Mended for after the switch | The same |
| 42 | "I asked ten agents for a report, and it answers from eight." Keep a swarm to eight agents or fewer | B1627 | Tried by reviewer B, 31 December | The same |
| 43 | "On my ChatGPT plan Ai says what it would change, and changes nothing." With the newest Codex alone; another connection does it | B1624 | Tried with the real program, 31 December | The same |
| 44 | "My swarm cost a little more than its budget." The fact-checks of its answers are not in it, with an API key. Turn them off under *Chat settings* in Settings, or leave some room | B1631, B1632 | Counted by reviewer B, 31 December | The same |
| 45 | "I wrote on in a swarm's conversation after it was over, and it began new agents without a budget." Start a new swarm for it | B1628 | Counted by reviewer B, 31 December | The same |
| 46 | "Ai changed the wrong deck." I opened another one while it was still answering. Undo while that deck is open | B1649 | Tried by reviewer B, 1 January | The same |
| 47 | "I press *Update* under Published guide, and it says GitHub answered 307." The repository was renamed on GitHub. Type its new name there, and publish the guide again | B1658 | Read: `places.rs`, a write is not sent on | The same |
| 48 | "I changed the repository's name, and Neue says nothing of mine is up." Put the name right and publish the same guide again: it says that it did not write what stands there, and goes on | B1651 | Tried by critic A, 1 January | The same, by reading |
| 49 | "I typed an attack at a zone that had just become empty, and my monster went over to them." The line says so before Enter. Undo | B1653 | Played by reviewer C, 1 January | The same |
| 50 | "On my phone the keyboard lies over the last decks I searched for." Put the keyboard away | B1648 | By its row | Not there |

If you can only mend one more: **30**, which needs no choice. 4, 8, 9, 20 and 26 each wait for one.

In LATER, **13 is mended too**: Windows ending the session is known by its own log at the next start, and is called no crash (`neue-host/src/session_end.rs`, asked in `neue-app/src/crashes.rs`). It has not been seen on a real Windows.

## Open, and not met in a week

- **Seldom, or only with a clock that is wrong**: B904, B1005, B1009. B117 shows nothing: two versions of the app send each other the same settings while both are open.
- **What only the app's own search and the ladder see**: B13, B97, B57, B58, B233, and B1192: *Search* keeps a Field Spell in its hand while an old one lies there. A person can play theirs.
- **Two computers on one place, each with a phone paired**: they write one file over in turn, and sync does not rest (B1203).
- **A WebDAV server that lists names in capitals**: B1169. None is known.
- **A phone's start of a swarm**: signed days before, or sent twice after an answer was lost (LATER 42, 43).
- **A drive that sleeps**: Ai World, opened first, stands still until it wakes (LATER 45).
- **Ai against Ai is held to fewer rules than a person reads into it**: B1068. A model that miscounts its Normal Summons wins by it, and the record counts it.
- **A swarm can pass its budget** by one call for each agent at work, each time the app ends under it, and nothing says so: B1152 (LATER 39).
- **Only at Android's very largest letters**: LATER 30 to 34, words cut on the bars.
- **Nothing to see**: B696, a list asked for again. B40 is the preview's.

## Worth a line in the notes of 2.0.0

What somebody would take for a fault of the new Neue, and can do something about:

- A picture dragged straight from a browser is not taken. Copy it and paste it. (13)
- A match between two devices is one game. In the Lounge it goes on to the next. (7)
- While Ai answers, leave the deck open that it was asked about: what it changes goes to the deck that is open. (46)
- A guide's repository that was renamed on GitHub wants its new name in Settings, and the guide published there once more. (47)
