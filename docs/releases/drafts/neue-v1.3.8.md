If you sync, and one of your devices is older than 1.3.7 (computer) or 1.5.13 (phone or tablet), read [the notes of 1.3.7](https://github.com/kaiharimoto/kai-master-tool/releases/tag/neue-v1.3.7) first. With those two or newer on every device, just update.

## Your work is kept

- **A deck you didn't save is copied as Neue closes**, when *Auto save* is off or the save doesn't come through, and when Neue closes after an error. The next time you open it, Neue says so, and *Open* puts the deck back on the builder as a deck of its own. The copy also stays in the `recovered` folder: Settings › Diagnostics & performance › Data folder › *Open*.
- **What you had half written to Ai is there again** when you open Neue and the conversation you wrote it in. It stays on this device. Pictures you had added are not kept, nor are messages that were waiting for Ai to finish.
- Neue waits a few seconds, as it closes, for Ai's last answer, a swarm you just stopped, the duel's last move and what you just set in Prep. One file that can't be written no longer takes the others with it.
- The deck you asked for last is the one that opens. Before, one asked for earlier could take its place a moment later.
- A backup with a file this computer can't write is restored all the same, and the note names what was left out. When the disk is full, it stops and says so.
- The weekly backup is made again after a clock that ran ahead is put right.
- A backup made just after you changed a web has that change in it.
- What you change in Prep before Neue has read it goes with what was there.

## Sync

- Before you delete a deck or a web, Neue says that sync deletes it on your other devices as well. A deck you have open that is deleted elsewhere stays open, and a note says so. Its guide and its playbook are gone.
- When Neue can't read what it synced last, it deletes nothing on your other devices because of it.
- With a phone paired, sync comes to rest. Before, it sent the same few files at every sync.

## Siding, Prep and Shootout

- **One siding plan for one opponent.** Ai no longer makes a second plan for a deck that has one. A deck that already has two shows the one made later, and the other stays in the list beside it. If you changed the older one last, look at both.
- The last siding plan of a deck from the old web tool can be deleted. It came back before.
- Until the card pool is there, Neue says that a deck isn't checked yet, and no longer that it has forty issues.
- You can open another deck in Shootout while Ai sits its exam. Ai is asked about the right deck, and a hand you erase stays erased.

## The duel table

- After *Undo* or *Redo*, Ai and *Search* wait until you have moved or asked them to go on. Before, they made the same move again at once.
- An Extra Deck monster you send to the hand or the Deck goes back to the Extra Deck.
- **A Field Spell can be placed over your own.** The old one goes to the GY.
- *Say the moves aloud* reads the other player's moves too, as the setting says.
- A guest at a game for two, or in the Lounge, sees what is left in their own Deck when they open it, by name and never in its order. In a game between two devices, both need this version.
- In the Lounge you see when the other player is away or has left. A friend is asked before a deck is deleted, and can build one on a phone.
- *Copy* in the Lounge gives an address that works for a friend on your network.
- A replay can be closed, and *Solve* reached, in a small window or with large letters.
- *Test hand* says which deck it deals.
- When a search for the turn's best line is cut short, Neue shows the best it had found.

## Ai, guides and Present

- A scheduled run's report comes even when Neue was closed under it.
- **A swarm's Stop reaches an agent that is only just starting.** Before, that agent worked on, and its work was paid for.
- The time your computer sleeps is no swarm's work. Before, a laptop shut for the night could use up a budget in minutes, and the swarm stopped.
- When a swarm can't start because Ai is answering, the dialog stays open with your words in it.
- An answer that takes longer than ten minutes is no longer cut off while its words still come, so a slow model on your own computer can finish.
- When a conversation is too long for its model, Neue says how to go on: *Start fresh with a summary*.
- When a conversation can't be saved, Neue says so.
- A card set face down in a guide shows its back.
- Present: what you change on a slide while Ai adds to it stays. A recorded take has all of the camera's pictures, and a finished video is kept when the one before is open in a player.

## The app itself

- On a small or enlarged screen Neue's window opens with all of it in sight, and a window too large for its screen fills it.
- In a narrow window `Ctrl F`, `/` and the filters bring out the card pool. Before, you typed into a list you couldn't see.
- **A card Neue doesn't know can be moved, read and taken out of a deck.** Before, you saw its number and couldn't press it.
- On a system in another language, numbers and dates read as in English, like the rest of Neue. In Arabic, Persian or Hebrew the window is no longer mirrored.
- When your computer can't open a folder or a guide's page, Neue says where it is.
- From the next update on, *Update* shows a release's notes as plain words.
- **Windows**: updates and *Keep Neue running* work when your user name has an accent or is in another script.
- **Mac**: Neue no longer stops the Mac from logging out or shutting down, and *Keep Neue running* starts it again after a shutdown.

## Good to know

- **Some notes of Ai's may be with the wrong deck.** When you left a chat about one deck, opened another and began a new chat, Ai could keep what it had learned with the deck then open. That no longer happens, but notes from before stay where they are, and nothing marks them. To look: press `Ctrl K`, type "brain", choose *Ai's brain*, and look under *Deck notes*, *Deck guides* and *Webs* for a line about another deck. *Edit* lets you take it out.
- **Linux**: the `.deb` needs Ubuntu 24.04, Debian 13 or newer.

Many smaller faults are mended too. Stored settings, the database and deck files keep their format.

