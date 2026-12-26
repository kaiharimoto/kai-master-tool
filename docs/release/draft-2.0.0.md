<!--
A draft of docs/releases/2.0.0.md, which both releases of 2.0.0 carry. It stands here because `rust-release.yml` takes a file of that name for a go.
How to install is not in it: `tools/release/notes.sh` writes that at the end, for each system's release its own.

Before it goes out, by whoever moves it:
- The numbers under "Faster" are of 24 December 2026, against 1.3.5 (docs/release/SLOW.md, "The whole app, beside Kotlin's" and "The downloads"). Measure
  again if either app has changed much. No real computer or phone of a person's is among them.
- "How long it takes" is GitHub's Windows machine, run 51802106894, and a disk made slow by hand (SLOW.md, "A slow disk").
- "Your keys": on a phone or tablet nobody has seen the new app read them yet (R8, day 5). If day 5 says otherwise, say so here.
- "The way back" names the last release before this one: 1.3.x and 1.5.x are to be its real numbers.
- "Not here yet" is read from docs/rust/LATER.md: take out what has come since.
- Take this comment away.
-->

**This is the Neue you know, written anew.** The pages, the keys, the look and your decks are the same. It starts in a moment and takes far less memory. The first start keeps a copy of all you have before it changes anything, and you can go back.

## What is the same

- Every page, every shortcut, every gesture. Nothing has to be learned again.
- Your decks, groups, siding, webs, Prep, replays, guides, conversations with Ai and settings. You don't move or import anything.
- Deck files, backups and sync. A device that still has the older Neue can go on syncing with this one.
- Ai, its connections and what it has learned. On a phone or tablet, connect it again if it says that it has no key.

## Faster

Both apps did the same things, one after the other, on one computer made slow on purpose: one processor core, 2 GB of memory, no graphics card, and as many decks, guides and replays as a year of use leaves. The older one was 1.3.5.

- **Starting**: 0.3 seconds, where it took 8.
- **Going to another page**: under a tenth of a second for most, where it took a third to two thirds of one.
- **Dealing a duel**: 0.1 seconds, where it took 2.8.
- **The first letter of a search**: 0.3 seconds, where it took 1.
- **Memory**: 174 MB, where it took 446 to 589. While it syncs for the first time, 228, where it took 421.
- **The download** for a computer: 61 to 82 MB, where it was 196 to 211. For a phone or tablet it has grown, from 35 to 84.

On a quick computer you notice less of it. How it was measured, and what was not: `docs/release/SLOW.md`.

## The first start

- **It makes a copy first**, of your decks, settings and files as the older Neue left them. Card pictures, your keys, recorded takes, the sound of your seminars, earlier backups, the speech model and installers are not in it: they stay where they are, and are not touched. Until the copy is whole and has been read back, nothing of yours is touched.
- **How long it takes** goes by how many files you have. A test computer needed 7 seconds for 1,000 files, 25 for 6,000 and 58 for 20,000. An old, slow disk may need half a minute for every thousand. After the first second a small window counts them.
- **You may close that window, and the power may go.** Your data is whole, and the next start begins the copy again.
- **It needs room** for the copy. If there is too little, it says how much it needs, and changes nothing.
- **If it can't read your decks**, or the older Neue is still open, it says so and stops. Nothing has changed then, and the older one still opens.
- On a Mac, the system may ask once more for the microphone and the camera.

## What is different

- **A file it can't read is never written over.** Neue leaves it as it is and says so.
- **With Auto save off, a change you did not save is no longer lost when you close Neue on a computer.** The next start names the copy it kept, and Open brings it back as a deck of its own.
- **Settings › Sync says which version each of your other devices runs.**
- **Old swarms of Ai's are cleared** 30 days after they end, and one line of each stays. None that waits for your Keep is cleared, and none at all in the first 14 days.
- **If another program holds the file with your decks**, Neue says so and closes. Close that program and open Neue again. The older one waited.
- **If you put one of Neue's own folders elsewhere** and left a link to it, Neue names the folder and stops. Put the folder itself back.

## Not here yet

- A picture dragged out of a web browser is not taken for a card's art. Copy and paste it, or save it and drop the file.
- Zen, with the whole deck afloat on a 4K screen, is not smooth.

## Who stays on the older Neue

- **A phone or tablet with a 32-bit processor.**
- **A Mac with a macOS older than 11.**

It goes on working there with your decks. Neue doesn't offer such a device this version. If you sync one of them with this Neue, both keep your decks.

## The way back

1. **On a computer**, close Neue and run the installer of the older version. It is on the page of release 1.3.x, and in the `updates` folder of Neue's data if you updated from inside Neue.
2. Open Neue. It has the decks you have now, those made in the new one too.
3. Only if your decks themselves are wrong, do this before step 1: in Settings › Backups, press Put back beside "Before this Neue", close Neue, and open it once more. If the older version is already installed, install this one again first. Your decks and settings then go back to how they were before this Neue. The ones you have now are set aside in the data folder, in `backups/replaced`, and files made since stay.
4. **On a phone or tablet, don't remove Neue to go back: that deletes your decks.** Export a backup first, in Settings › Backups.
