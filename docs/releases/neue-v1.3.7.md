**Update every device you use before you turn sync on again.** What follows holds only where every device has this release. Until then, sync one device at a time: let it finish, and let its files arrive, before you open the next.

## Sync keeps what each device did

- Two devices that changed the same thing before either had the other's change both keep what they did. Before, the newer change was taken whole on both and the older one was gone, with nothing said. That went for decks, webs, Prep, settings and what Ai knows. (B900)
- Practice games you logged on two devices are all kept, and so are your events and your lists of cards. Before, only the newer device's were. (B143)
- What Ai learned about one deck on two devices is kept from both. Before, two new playbook entries could have one number, and one of them was dropped. (B400)
- What only one device changed in the playbook, or in the proofs of a guide's numbers, is kept, even where another device's clock runs ahead. (B808)
- Hands of one deck that you judged in Shootout on two devices are joined. (B681)
- A device whose library was lost, or put back from an older copy, no longer deletes your decks on the others. (B183)
- The same goes for the folders beside it: Ai's notes, guides, presentations, replays, worlds and the rest. One that is gone, or older, on one device deletes nothing and undoes nothing elsewhere. (B834)
- A device put back to an older copy of itself no longer takes out on the others what was added since. (B902)
- A broken copy of a file that a cloud's program leaves in the synced folder no longer stops sync for good. (B809)
- A guide that can't be read on one device waits, and the rest still syncs. Ai's reports and predictions that can't be read are left as they are. (B145, B146)
- Your webs, Prep and settings are written on this device before a sync counts them as shared.
- What you change while a sync is fetching a newer version stays, and waits for the next sync. (B144, B147)
- A file changed just as it is being read holds up one sync, not every one after it.
- Deleting a presentation that could not be saved no longer stops sync. (B994)
- A sync that is cut off seldom leaves you a needless second copy of a deck. (B551)

What sync still can't tell: a single file that went missing by itself reads as one you deleted. So does a library, or most folders, lost before the first sync with this release.

## New

- **Card pictures wait for your yes.** Neue asks before it fetches the 2 GB of full-size card pictures. *Skip* means none are fetched, and Settings can turn them on later. If you already have them, or have answered, nothing changes.
- **Heavy Swarm waits for you.** Once twenty drafts of a campaign are held for you, it starts nothing new until you have reviewed some. It says "Waiting for you", and goes on by itself.

## Fixes

**Your work is kept**

- What the disk refuses is said and tried again until it is written: your settings, webs and Prep, and your deck while Auto save is on. Before, closing the app lost it. (B501)
- A file this version can't read is left as it is, and the app says so. Before, the next save wrote over it. This goes for judged hands, presentations, and Ai's proposals, reports, schedules, predictions and proofs. (B102, B416, B431, B648, B660)
- A damaged duel left on the table is set aside whole, and the next duel is kept. Before, the next one wrote over it. (B118)
- A duel you have played goes to Replays when another takes its place on the table. (B172)
- A presentation you change or delete while Neue is still reading the folder stays as you left it. (B649)
- A deck you named is kept before it has a card. With Auto save off, you are asked about it. (B983)
- A damaged Mapper run no longer closes the app. (B644)
- A backup that can't be made before a new version is said to have failed, with why, and is tried again when Neue next opens. (B116)
- Two backups made in the same minute are both kept. (B109)
- Settings, webs or Prep that can't be read go into a backup as they are, and a restore never puts such a document over a good one. (B514)
- With sync on, a restore says first that your other devices get what is put back too. (B184)
- An export that failed is said, with why. (B513)
- When Neue restarts itself for memory it always keeps a copy of a deck that was not saved. (B646)
- A picture, PDF, video or presentation saved without its ending no longer replaces a file of the same name. It gets a number. (B88)
- A World's file keeps all of its contents when you rename it. Before, a picture was ruined. (B634)
- An app of Ai's that answers late no longer writes into the world you opened since. (B841)

**The builder and your decks**

- A question about your deck stays when the last copy of its card leaves, and says that the deck has none. It also counts the first change you make after asking it. (B601, B602)
- After you drag a card within the deck, *Delete* takes out that card. Before, it could take out the one that had moved into its place. (B15)
- On a touch screen, a tap between two cards and then one on a card no longer takes that card out. (B369)
- A search for cards that Special Summon no longer lists those that can't be Special Summoned, and a filter by type lets in no Spells or Traps by the same word. *Cards like this* finds cards whose text names an archetype. (B16, B18, B19)
- *Duplicate*, *Export* and *Copy to my library* take a deck's siding plans as they are now, with what Ai or another device has written since you opened the page. (B990)
- A deck with more than 37 groups that begin with one letter no longer hangs the app. (B8)
- With one card in the Main Deck, the card's panel says "1 card". (B922)
- Taking a group away keeps the order you gave the others in Fitted. (B661)

**Format, Prep and Shootout**

- The day turns at your own midnight. Before, it turned at midnight UTC, so Prep's countdown and what is legal today could be a day out. (B142)
- *Practise next* names a deck you haven't played yet, not a long code. (B89)
- Prep's *Decklist* says when the deck is not legal on the event's day, and why. (B980)
- An event with one game says "1 game". (B982)
- Choosing a field that has its own copy of your deck says that the event goes by that copy now, with *Keep the one I had*. (B984)
- A duel you play against the same deck on one screen is no longer logged in Prep. (B705)
- A practice game you took out of Prep stays out when the app opens again. (B140)
- A duel played on one screen is logged in Prep under your deck's own name. (B180)
- Shootout goes by the deck it has read, so *Try +1*, *Side it out* and the numbers in the builder work without choosing the deck by hand. A deck you changed is read again. A card compared with another no longer stops at a turn its decks can't deal. (B78, B127, B128)
- Shootout's keys for why a hand went as it did, and for the card that decided it, work. What *Trust* says follows its switches. (B932, B938)
- With *Write into the guide* open, Shootout's keys no longer work behind it. (B141)
- On Linux and macOS, a matchup's rubric can be written before Ai has kept anything. (B688)
- A matchup with only a reason written counts as started, and the siding guide has it. (B85)
- In a small window, Prep's tabs, the names in its matchup table and the last webs on Format can be reached. *Add from library* lists every deck. (B82, B301, B302, B313, B317)
- On Decks, a row's actions that have no room are under *More*. (B312)

**The duel table**

- You can read a card of your own Deck while the Deck lies open. (B920)
- The line that says what an attack waits for stands over the coin and the die. (B921)
- *Record this turn* records a Shortcut so that the combo plays again. Over a replay it records the replay's turn, into the replay's deck. A summon by dragging is kept as a Normal Summon. (B122, B612, B613)
- A replay you edited after its review no longer shows that review's marks over the wrong steps. (B206)
- An arrow to a card that went back to the hand goes with it. (B4)
- At a table of two devices, a guest sees a replay of their own when they open one, and the host hears when the guest changes what waits for them. A friend who joins with the code of a game that has ended is told that it is over. (B173, B187)
- On a phone, a card's menu no longer opens over the card, and an open panel is not covered by the line for the next phase. (B119, B120)
- Ai's words no longer name a hidden card of its own because you can see another copy. The names offered for a half-typed card come by the alphabet. A card put face-down in a Monster Zone counts in the turn's tally whatever it is. (B70, B95, B96)
- Nor does a question Ai asks you in a duel. (B687)
- An opening roll of a damaged duel is settled. (B59)
- A number that is far too large, or a damaged move, is refused in words. Before, it could fail. (B14, B71)

**Ai**

- An agent of a swarm that had written its answer when the app closed is not asked for it again. (B466)
- Heavy Swarm leaves a guide alone when a newer Neue wrote any part of it. (B99)
- Two agents of a crew never write one World file at once. (B405)
- A schedule runs again when it should after the computer's clock was wrong. (B418)
- A line of the playbook counts as made only when each of its steps was: a Fusion or Ritual Summon by that summon, and no card's own Set in place of a play. Lines checked before keep their check until they are run again. (B91, B92)
- A ruling in the playbook that has a position can be checked on the engine. (B689)
- In a match of Ai against Ai, only a monster that battled goes to the GY by battle. (B94)
- An empty line in a list you paste is passed over. (B49)
- One wrong colour or size in Ai's edit of a presentation is refused in words, and what came before it stays. (B7, B12)
- A combo Ai plays keeps the pace of its other moves, and no single step of Ai's can hold the window for minutes. (B827, B829)
- Folding a playbook entry into itself no longer deletes it. (B6)
- With an address of your own for Anthropic, a network error names that address. (B633)

**Guides**

- A chapter never takes the place of another that has the same title. (B893)
- The prose pass keeps a better title it found for a chapter. (B22)
- A deck profile made from a guide keeps each note with its own copy of a card. (B158, B159)
- Drawn words keep apart in every browser, and a card with no picture shows its whole name in the deck list. (B892, B894)
- A guide whose diagram has cards that find each other in a ring opens, and its PDF can be made. Before, it closed the app. (B76)
- A note you had begun is there again after you leave the guide. (B895)
- A tap on the title at the top of the page no longer opens what is hidden under it. (B897)
- In large letters, the guide's bar keeps all of its actions in reach. (B898)
- Striking out a chapter needs no reason. (B178)
- A search of your notes finds every word of a very long line. (B194)

**Studies, voice and the World**

- A course study presses less in your browser: only what is known to show more of the course. It knows more pages that ask for a login, and says which chapters it leaves out. (B10, B11)
- A course study never goes on over Codex. (B225)
- The siding study takes its cards in the form its help names, and the opening study names a hand by its own condition. (B135, B136)
- On the World's desktop every icon can be seen in a short window, and one you drag again lands where you let go. (B325, B341, B368)
- Stop ends an instrument that is running in a World, and a file you changed shows its new text at once. (B656, B657)
- A damaged sound file no longer stops a take. (B55)
- A speech model that was damaged on the disk is found out and offered again. (B647)

**The app itself**

- Neue opens where you can reach it when the screen it was left on is gone. (B107)
- In immersive mode, the title in the corner opens the index and says so, and a press on the bar no longer folds the index away. (B114, B115)
- One release with a broken version number no longer hides every other update. (B108)
- Going back a version and on again no longer offers the setup steps a second time. (B110)
- Present's card picker no longer closes the app when the deck holds one card in two artworks. (B992)
- A key pressed twice very quickly counts twice. (B111)
- The setup names Settings' topics as they are called. (B112, B113)
- Chessy asks less of your device in moods where she doesn't blink, and a gift you take out of her chest stays out, however many you hold. (B620, B622, B623)
- What you are typing stays when Chessy's takeover begins. (B164)
- The log holds no names of decks and none of the words you typed. (B625, B626)

## The Lounge

- A friend on a slow line misses no move. (B215)
- A friend's deck stays open until it is saved, and a save that is refused says why. (B220)
- A friend is asked for the passcode at once when Neue was opened again or the passcode was changed, and for another name when theirs was taken. (B222, B223, B912)
- A friend's keys work at the table from the start. (B914)
- A friend whose phone put the tab away for too long is told that their seat is free, and that they may sit down again. (B860)
- A friend's browser no longer fetches every card again at each visit. (B881)
- The Lounge's own window shows the decks you brought before. (B213)
- A Lounge passcode kept damaged lets nobody in. (B100)
- Closing the Lounge no longer holds the window. (B986)
- Enter in the empty field for the tunnel's token no longer takes away the one you kept. (B221)

## Claude at your desk

- The same message sent twice is kept once. (B196)
- What Claude reads of the window keeps each name on its own line. (B606)

Stored settings, the database and deck files keep their format. Update every device you use before you sync them.
