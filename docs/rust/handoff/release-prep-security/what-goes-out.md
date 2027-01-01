# What the app sends, beside what we say it sends

Read on 1 January 2027 from the joined tree at `828d5566b2`, and watched running at `b43ccb12ce`, which differs from it by one test. "The page" is
[`site/privacy.html`](../../../../site/privacy.html), "the long form" [`privacy.md`](../../../release/privacy.md), "next" [`privacy-next.md`](../../../release/privacy-next.md), whose rows
are named by number. The sentences that are missing stand there, for kai to read first. Nothing here is on the page.

**In short.** With nobody's yes the joined tree asks the four things the page names, and nothing else. No request had the person's name, their folder or a key in
it, but for a key where it belongs, and the computer's own name in the synced place. Every host asked was one the page covers. What the page lacks is mostly *what* goes: eight
sentences, nearly all of them true of the app people have today as well.

## On a desk, and on a phone where it is not said otherwise

| What goes out, when and to whom | Where the page says it | What is missing, or no longer true |
| --- | --- | --- |
| The card list, its version, `db.ygoprodeck.com`: at the first start, then weekly | By itself | Nothing. While there are no cards at all it is asked again by itself (B1748), which the long form says |
| Where cards were printed and the lists, `yugipedia.com`: the same | By itself | Nothing |
| Small pictures by the card's number, `images.ygoprodeck.com` | By itself | The Japanese pictures asked about again: next, 1 |
| Whether there is a newer version and what is new in it, `api.github.com`: each start | By itself | Nothing |
| Every large picture, `images.ygoprodeck.com`, after a yes | When you ask | Nothing |
| The installer, GitHub and its file host, after *Download* | When you ask | Nothing |
| A message to Ai, to the provider connected: the words, the rules Ai goes by, its notes and skills' names, what its tools can do; and by itself **the date, whether it is a computer or a phone, the page that is open, and the open deck's name and counts** | "the deck or event context the assistant needs" | Near enough. **What it reads to answer, a web page or a course among them, goes too**: next, 4 |
| The same conversation once more, after one with enough said in it is left, for Ai to note what it learned. Only to a provider by key, and never one that read outside the app | "Work you start and leave running" | **It begins by itself**: next, 4 |
| OpenRouter alone is told the app's name and its page on GitHub | Not said | In the long form. Says nothing of the person |
| Ai's searches and pages: `html.duckduckgo.com`, `yugipedia.com`, `db.ygoresources.com`, any public page | "the search words or the page's address are sent" | Nothing for these |
| **A player's name Ai looks up**, and decks by number, `ygoprodeck.com` | "published tournament decklists" | **The name typed is sent to YGOPRODeck**: next, 5 |
| A film: its address to YouTube; its address, its title and what to look for to Google, with the key | "the video's address is sent" | The title and what was asked for go too: next, 5 |
| A course: its site and DuelingBook, in a browser of the app's | When you ask | Nothing |
| The speech model, Hugging Face, once; the sound stays | "What you say is written out on your computer and never leaves it" | **No longer quite true, and never was**: the sound stays, but words said to Ai go to the provider as typed ones do: next, 6 |
| Sync, to the place chosen: decks, webs, event preparation, settings, guides, Ai's notes and **conversations, pictures of the person's own, talks' slides, what was written out of a seminar, finished duels** | "copies of your decks, settings and notes" | **Much less is said than goes**: next, 7 |
| In that place too: **the device's own name**. A computer's as its owner called it; a phone's as its owner called it, which often has their name in it. Another may be typed in Settings | Not said, on the page or in the long form | Next, 7 |
| In that place too, where the person wrote them for a tournament's decklist: **their name, Card Game ID and country** | "event preparation" stays on the device; not said that it may hold these | Next, 7. Ai's tools do not read them |
| Google: the tokens, the files, the account's address read | Sync and Google Drive | Nothing |
| The guide to the person's own repository, at their press; its title is in the change's words | "publishing a guide to your own site" | **Taking it down leaves it in the repository's history**, where anybody may read it if the repository is public: next, 8 |
| A phone that is paired, an assistant let in: what they ask, never a key | When you ask | Through Cloudflare where that door is on: the page says so of the Lounge alone. Next, 9 |
| A duel on one network, to the other device | When you ask | Nothing. Not encrypted, which the long form says |
| Python in Ai World, Report an issue | When you ask | Nothing |

**No longer true on the page**: "if you have Android's own backup turned on, the encrypted file may be copied with it". Both apps have told Android to take
nothing since 1.5.11 (`allowBackup="false"`): next, 10. It warns of more than happens, so nobody was misled to their harm.

## A phone besides

| What goes out | Where the page says it | What is missing |
| --- | --- | --- |
| What is said, and names of cards, to the phone's own speech service | When you ask | Next, 2 |
| What is read aloud, to its own voice service | When you ask | Nothing |

## A friend in the Lounge

| What goes out, when and to whom | Where the page says it | What is missing |
| --- | --- | --- |
| The passcode, their nickname, decks, moves and words, to the host's computer, through Cloudflare where that is set up | "friends' browsers reach your computer" | Nothing. The friend's page asks nobody else: cards' pictures come from the host's computer too, by each address in `page.js` |
| Two cookies, and what their own browser keeps | Not said | Next, 3 |
| **Where the host lets Ai into a room: a friend's nickname and question, the table with everybody's names, and for one who asks privately their own hand, to the host's provider.** The same where Ai plays a seat, but for that hand | Not said | **Next, 11**. The room says "Ai, on the host's connection", and not where that leads |

## How it was watched

The app was built from the tree and run on Linux in the closed network of `tools/release/network-watch.py`, where every name is that computer. First as that program does it: a new folder, nobody's hand, 120
seconds. It passed. Then on a folder with a made-up deck and made-up keys, with stand-ins for OpenAI, OpenRouter, Anthropic, Google, YouTube, DuckDuckGo, YGOResources, a WebDAV server and Google Drive, and the
app driven through its own door for Claude: each host, method, header and body was written down. Of every header sent none says more than the app's name, a version of the service's own, what kind of answer is
wanted, and the key where one belongs.

**Not watched, and read from the code alone**: Android, Windows and a Mac; a friend's browser in the Lounge; publishing a guide; the large installer; a course's browser; the programs of Anthropic and OpenAI that
a person may connect instead of a key, and Cloudflare's, which ask for themselves. On Android, Windows and a Mac the system checks a server's certificate its own way and may ask its maker about it.
