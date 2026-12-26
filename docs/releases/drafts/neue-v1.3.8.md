If you sync, and one of your devices is older than 1.3.7 (computer) or 1.5.13 (phone or tablet), read [the notes of 1.3.7](https://github.com/kaiharimoto/kai-master-tool/releases/tag/neue-v1.3.7) first. With those two or newer on every device, just update.

## Your work is kept

- **A deck you didn't save is copied as Neue closes**, when *Auto save* is off or the save doesn't come through, and when Neue closes after an error. The next time you open it, Neue says so, and *Open* puts the deck back on the builder as a deck of its own.
- **What you had half written to Ai is there again** when you open Neue and the conversation you wrote it in. It stays on this device. Pictures you had added are not kept, nor are messages that were waiting for Ai to finish.
- Ai's last answer, a swarm you just stopped, the duel's last move and what you just set in Prep are waited for as Neue closes. One file that can't be written no longer takes the others with it.
- The deck you asked for last is the one that opens. Before, one asked for earlier could take its place a moment later.
- A backup with a file this computer can't write is restored all the same, and the note names what was left out. When the disk is full, it stops and says so.
- The weekly backup is made again after a clock that ran ahead is put right.
- What you change in Prep before Neue has read it goes with what was there.

## Sync

- Before you delete a deck or a web, Neue says that sync deletes it on your other devices as well. A deck you have open that is deleted elsewhere stays open, and a note says so.
- When Neue can't read what it synced last, it deletes nothing on your other devices because of it.

## Siding, Prep and Shootout

- **One siding plan for one opponent.** Ai no longer makes a second plan for a deck that has one. A deck that already has two shows the one made later, and the other stays in the list beside it. If you changed the older one last, look at both.
- The last siding plan of a deck from the old web tool can be deleted. It came back before.
- Until the card pool is there, Neue says that a deck isn't checked yet, and no longer that it has forty issues.
- You can open another deck in Shootout while Ai sits its exam. Ai is asked about the right deck, and a hand you erase stays erased.

## The duel table

- After *Undo* or *Redo*, Ai and *Search* wait until you have moved or asked them to go on. Before, they made the same move again at once.
- An Extra Deck monster you send to the hand or the Deck goes back to the Extra Deck.
- A guest at a game for two, or in the Lounge, sees what is left in their own Deck when they open it, by name and never in its order. Both sides need this version.
- In the Lounge you see when the other player is away or has left. A friend is asked before a deck is deleted, and can build one on a phone.
- *Copy* in the Lounge gives an address that works for a friend on your network.
- A replay can be closed, and *Solve* reached, in a small window or with large letters.
- *Test hand* says which deck it deals.
- When a search for the turn's best line is cut short, Neue shows the best it had found.

## Ai, guides and Present

- A scheduled run's report comes even when Neue was closed under it.
- When a swarm can't start because Ai is answering, the dialog stays open with your words in it.
- When a conversation can't be saved, Neue says so.
- A card set face down in a guide shows its back.
- Present: what you change on a slide while Ai adds to it stays. A recorded take has all of the camera's pictures, and a finished video is kept when the one before is open in a player.

## The app itself

- On a small or enlarged screen Neue's window opens with all of it in sight, and a window too large for its screen fills it.
- In a narrow window `Ctrl F`, `/` and the filters bring out the card pool. Before, you typed into a list you couldn't see.
- *Update* shows a release's notes as plain words.
- **Windows**: updates and *Keep Neue running* work when your user name has an accent or is in another script.
- **Mac**: Neue no longer stops the Mac from logging out or shutting down, and *Keep Neue running* starts it again after a shutdown.

## Good to know

- **Some notes of Ai's may be with the wrong deck.** When you left a chat about one deck, opened another and began a new chat, Ai could keep what it had learned with the deck then open. That no longer happens, but notes from before stay where they are, and nothing marks them. To look: press `Ctrl K`, type "memory", choose *Read Ai's memory*, and look under *Deck notes*, *Deck guides* and *Webs* for a line about another deck. *Edit* lets you take it out.
- **Linux**: the `.deb` needs Ubuntu 24.04, Debian 13 or newer.

Many smaller faults are mended too. Stored settings, the database and deck files keep their format.

<!-- A draft by rust-work/r67c, from 129f1fce3..c3e3ed9dd and 4b7993526, for the lead to finish. "Some notes of Ai's" needs B1156 (hunt/ai's
73498bebf), which is not in c3e3ed9dd: take it out if that commit does not go in. Prep and the duel's last move under "Your work is kept" need
4b7993526. Look again once the next base is there. -->
