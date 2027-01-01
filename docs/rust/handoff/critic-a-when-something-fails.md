# What the app says when something fails

Critic A, 1 January 2027, on the second tree `7a5a5203c5`. The twenty a person is likeliest to meet, asked three things each: does it say **what** happened, whether anything is **lost**, and what to **press**. "Seen" is the real window, with no network, a full disk, a
damaged file, a folder taken away. "Read" is the sentence in the source, not met.

**In short:** most are good, some are very good, and the three that are not stand in the first minute and at the last. 1, 2 and 7 need a mend.

| | When | What it says | What | Lost | Press | |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | First start, no network | "No card pool yet". Nothing else, on the Builder or after the setup | no | no | no | **Seen. Worst of all: the first minute of somebody new.** Nothing says that cards are fetched, that there is no connection, or that they come |
| 2 | A list pasted before the cards are there | "What you copied is not a deck. Copy its ydke code or its list of cards, then paste again." | **wrong** | yes | wrong | Seen. It is a list. Neue has no cards yet to read it by, and sends the person to do again what they did |
| 3 | The cards asked for by hand, no network | "Couldn't reach YGOPRODeck · 0 cards on this device · checked 11:48", in Settings alone | yes | yes | no | Seen. For some seconds after the press nothing shows that anything is done |
| 4 | Checking for an update, no network | "Could not check · Could not connect to api.github.com: the network did not answer. Check the connection and try again." | yes | – | yes | Seen. "Could not" twice, and a name nobody knows: "GitHub did not answer." |
| 5 | A deck not saved, the disk full | "The deck was not saved: database or disk is full. It will be tried again." | yes | yes | no | Seen. "The disk is full, so the deck is not saved yet. Make some room, and Neue saves it by itself." |
| 6 | The save asked for by hand, the same | The same | yes | yes | no | Seen |
| 7 | Closing with that deck still not saved | Nothing. The changes are gone | no | **no** | no | **Seen. It loses work** (told to the lead by itself; 1.90.3 too, by reading) |
| 8 | The library damaged at a start | "Your library could not be read, so the app has started an empty one. The damaged file was kept as … To get your work back, open Settings › Data & offline › Backups & restore, and bring back the newest one that has decks in it." It stays until it is answered | yes | yes | nearly | Seen. Very good. A press *Backups* beside it would spare a frightened person the way |
| 9 | A deck file that is none | "“words.ydk” holds no cards: 2 lines in it could not be read. Your deck is as it was." | yes | yes | – | Seen. Very good. But it is gone after four seconds, and takes about that to read |
| 10 | A file that went away | "gone.ydk could not be read: No such file or directory (os error 2)" | half | no | no | Seen. "gone.ydk is not there any more." |
| 11 | Something copied that is no deck | "What you copied is not a deck. Copy its ydke code or its list of cards, then paste again." | yes | yes | yes | Seen. Good, where the cards are there |
| 12 | The sync's folder gone | "The sync folder is not there any more. Choose it again in Settings › Data & offline › Device sync." | yes | no | yes | Seen. "Your decks here are all there" is missing: that is what somebody asks first. On that page itself "above" is enough |
| 13 | A sync server not reached | "The server could not be reached. Check the address and that this device is online." | yes | no | yes | Read |
| 14 | Setting Ai up, no network | "Google could not be reached, so the key is not checked yet. Check the internet connection, then check again. The key stays here until the app is closed." | yes | yes | yes | Seen. The best of all. The grey paragraph under it ("could not look up generativelanguage…") says it again for a technician, and could go |
| 15 | A key that looks wrong | "Google Gemini keys start with “AI”. Is this the right key?" | yes | – | yes | Seen. Very good |
| 16 | The answer broke off | "The connection broke off before the answer was whole. Say “go on” for the rest." | yes | yes | yes | Read. Very good |
| 17 | Ai's limit reached | "The provider is busy, or this key has reached its limit: wait a little and try again, or look at its plan with the provider." | half | – | yes | Read. "The provider" is a word of ours: the service's own name is known there |
| 18 | The conversation too long for the model | "This conversation is longer than the model can read. Open Context and press “Start fresh with a summary” to go on with a short version of it." | yes | yes | yes | Read. Good |
| 19 | The Lounge's host away | "The host's computer did not answer. This page keeps trying.", with *Join again* | yes | no | yes | Seen. "Your decks and your seat wait" where it is so |
| 20 | A table between two devices lost | "The table closed. Join again with the same code to sit back down." | yes | yes | yes | Read. Good |

Two more met by the way: "This system has nothing to choose a file with. Install zenity, or your desktop's own portal (xdg-desktop-portal), and try again." is as good as it can be on Linux. "The page could not be opened: xdg-open: No such file or directory (os error 2)" is
the program talking.

## What I would write for the worst

1. Where the pool is empty and the last try failed: **"Neue has no cards yet. It fetches them from the internet the first time, and could not reach it. It tries again by itself."**, with *Try again*. While it is at it, as now: "Fetching the card pool". **Today it does not**: the cards
   are fetched at a start and by *Update now* alone (`neue-app/src/pool.rs`). A laptop that finds its Wi-Fi a minute later stands empty until Neue is opened again. That wants building with the sentence: once a minute while the pool is empty, and at once as the window is looked at again.
2. Where the cards are not there: **"Neue cannot read the list yet, as it has no cards. Paste it again once they are here."** Better still it is kept and read then.
7. **"“Lantern Parade” could not be saved: the disk is full. Make some room, and it is saved by itself. Close without it?"**, *Keep Neue open* first.

## For all of them

- **The system's own words come through**: "(os error 2)", "No such file or directory", "database or disk is full". The sources join a `{why}` to a sentence in a great many places. One function that turns the six commonest (not there, not allowed, full, in use by another
  program, no network, too large) into a person's words, asked for wherever a note or a dialog is made, would mend most of them at once. A law could then hold that no note ends in "os error".
- **"Is anything lost?" is the question least often answered.** Where nothing is, four words do it: "Nothing of yours changed."
- **How long a note stands**: four seconds for the builder's, six for the window's, whatever its length. A note of two lines should stand as long as it takes to read, and one that says a failure until something is pressed.
- **The same thing has two words**: "Could not" and "Couldn't", "Try again" and "tried again in a moment". Small.

Not met: a phone's own, which hunt/platform has in hand; the sound and the camera; a full sync service; a printer.
