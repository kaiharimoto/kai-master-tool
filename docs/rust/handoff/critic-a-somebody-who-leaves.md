# Somebody who leaves again (critic A, 1 January)

Read in the code and the help pages at `d49a42b309`; no installer was run and nothing was uninstalled. A month of use: a PC and a phone, a sync folder, a guide on a site, the Lounge, Ai's key, a night on a schedule.

## The four ways

| | Steps | What of it is hard |
|---|---|---|
| (a) Take everything along in files other programs read | **About four presses a deck** (the row, *Export…*, *YDK file*, save). Fifty decks are two hundred | There is no way to write them all at once. A web goes out whole as `.ydkw`, which no other program reads. A backup holds all, and only Neue reads it. Guides: PDF or HTML, one at a time |
| (b) Give the computer away | Seven things in the right order (below), of which the help names two | Nothing in the app says what there is |
| (c) Off the phone alone | One, as with any app. Everything goes with it | With sync on, or a backup sent away first, nothing is lost. The help says so. The PC goes on listing the phone until it is unpaired |
| (d) Stop Ai, keep the rest | Settings, Assistant, Connections, *Off* | **The key stays**, and with Ai off the press that takes it away, *Forget*, is not shown |

## What stays behind

| What | Where | Who says so today |
|---|---|---|
| Decks, notes, backups, **Ai's key, the site's token, sync's password** | The data folder, after the app is taken off. The keys lie there in a plain file which only that sign-in can read. Whoever gets the computer with its sign-in has them | The help says "your decks are in that folder", not that the keys are |
| Every deck, conversation and guide there ever was, **deleted ones too** | The sync folder. Sync never deletes anything there (`own_place.rs`) | Nobody. For Google Drive the privacy page says how to empty it; for a folder or WebDAV nothing does |
| What "Forget everything" took away | The last ten backups, and the sync folder | Nobody: the question says "will be deleted" |
| The guide on the site | GitHub, until *Take down* | The app says it where a deck is deleted; not where the app is |
| The key itself | At its maker, good until it is deleted there | Nobody |
| *Keep Neue running* and *Start when you log in*, where they were on | Windows: a scheduled task, a script in Startup, an entry at sign-in. A Mac: two files in LaunchAgents. Linux: one in autostart. Taking the app off leaves them | Nobody. By reading, the script in Startup then has no program to start, and Windows may say so at each sign-in |
| The tunnel | `cloudflared` is a program of its own, and the tunnel stands at Cloudflare | *The Lounge*, for who sets it up |
| Claude Code's or Codex's sign-in | Those programs' own | Nobody |

## What is lost without a word

1. **"Forget everything" with sync on goes out to the other devices**: what Ai knew is deleted there too. The question before a deck is deleted says so; this one does not. Somebody who cleans the PC before giving it away clears their phone by it.
2. The same person who deletes the decks on the PC one by one is told, at each: good. But nobody tells them that turning sync off first is what they want.

## Must, for the launch

1. *Forget everything* says with sync on, as a deck does: "Sync is on: it is deleted on your other devices too." And always: "Your backups and your sync folder still hold what was there before."
2. **A help page, *Leave Neue, or give the computer away***. What it has to hold, in this order:
   - Take a backup out first (*Export*), and on the new device open it.
   - **Turn sync off before you delete anything.** What is deleted while it is on goes from your other devices too.
   - Ai's key: *Forget* beside the connection, then delete the key at its maker. The site's token: *Remove*, then at GitHub. Take the guide down, if it is to go.
   - Turn off *Keep Neue running*, *Start when you log in* and the Lounge.
   - Take the app off, then delete the data folder: where it is on each system (it stands in *Get Neue* already). Until then the decks, the conversations and the keys are on that computer.
   - The sync folder: delete *NeueMasterTool* in it, once no device syncs any more. It holds all there ever was.
   - On a phone: taking the app off is enough. Then *Unpair* it on the computer.

## Should

3. **Every deck in one press**: on *Decks*, *Export every deck…*, a zip of `.ydk` files by name. It is the one thing that somebody asks before they trust an app with fifty decks, and worth a line in the launch's words: your decks are yours.
4. With Ai off, *Forget* stays on the page where a connection is kept: "Its key is still on this device." The row's words today, "what it remembers is kept", do not say it.
5. The privacy page's "Deleting the data folder removes them" is so for the device. Add: "What you synced stays in the place you chose until you delete it there."
6. The installer, or the app at its next start, need do nothing for the entries at sign-in; the help page's line is enough for now.
