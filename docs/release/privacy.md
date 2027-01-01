# Privacy: what the app does

Written on 23 December 2026 from the code, and watched running; the network read and watched again on 25 December, and once more on 28 and 29 December
for the Kotlin app. It covers that app (desktop 1.3.8) and the Rust app that takes its place. "The person" is whoever uses the app. The page people
read is [site/privacy.html](../../site/privacy.html).

**In short.** The developer runs no server and receives nothing. There are no accounts, adverts, analytics or automatic
crash reports. What the person makes stays in the app's folder on their device until they turn on something that sends it.

## What the app asks for by itself

A new folder was opened in a closed network that answered every name and wrote down every request; then every page was turned to on
a folder with a deck in it. The joined tree was watched the same way on 1 January 2027, and asked the same four.
**These four are all the Rust app asked, the first three of them before the first question of the setup was answered.** No request had a
body, a cookie or an identifier; each says only that it is from Neue, and to some which version. Whoever answers sees the device's internet address and the time, as
any website does.

| Who is asked | For what | When |
| --- | --- | --- |
| YGOPRODeck, `db.ygoprodeck.com` | The list of cards | At the first start, then at a start once it is a week old. In the Rust app, while it has no cards at all, again by itself: once a minute while nobody answers, and ever more seldom, up to an hour, where somebody does (B1748). The same question, and nothing more in it |
| Yugipedia, `yugipedia.com` | Where cards were printed, and the Forbidden & Limited lists | The same |
| GitHub, `api.github.com` | Whether there is a newer version | At each start |
| YGOPRODeck, `images.ygoprodeck.com` | A small picture of each card on screen | As a card is first shown, then kept. In the Rust app after 2.0.0, one that was kept before its card's English release, or within 60 days after it, is asked about again once a week from four weeks before that day until 60 days after it, since the English picture takes the Japanese one's place there; and any of them when *Get picture again* is pressed. YGOPRODeck can tell which cards were looked at |

**None of the four can be turned off in the app**, and neither the setup nor Settings says that they are asked. Without a network the app
works all the same, with what it has.

**The Kotlin app up to 1.3.6 asks a fifth**: every card's large picture, about 2 GB, from the first minute, before the setup's question about it
is answered. 1.3.6 was watched doing it. From 1.3.7 it waits for a yes, as the Rust app does. That was watched on 25 December at the commit 1.3.7 is made
from, run from its source: in a new folder, and in one where 1.3.6 had begun and the setup was still unanswered, no large picture was asked for; 1.3.7's and 1.3.8's own packages, watched on 28 and 29 December, ask the same four and nothing else. **Whoever
pressed *Later* in 1.3.6 and never said yes is not asked again**: 1.3.7 goes on fetching, and Settings turns it off. The Rust app in the old one's place did the same with both folders.

`tools/release/network-watch.py` is that closed network. `rust-release.yml` runs it on the Linux package before anything is published, and stops if the
app, with nobody's yes, asks for anything but these four or says anything of the person. It passes on the Rust app and fails on 1.3.6, as it should.

## What the app asks for once the person says so

| What | Who is asked | On whose word | What is sent | To stop it |
| --- | --- | --- | --- | --- |
| Every card's large picture, about 2 GB | `images.ygoprodeck.com` | The setup's step *Offline art* or Settings. Asked about again as the small ones are. Until it is answered nothing is fetched. On Android only on Wi-Fi. Somebody who updates goes on as they had it | Which picture | Settings |
| A newer version's installer | GitHub, and its file host `release-assets.githubusercontent.com` | *Download* in the update's window | Nothing more | Do not press it |
| Tournament lists | `ygoprodeck.com` | *Read the field* on Format, or Ai asked about the field | Which event sizes, which page | |
| The newest set's name | `db.ygoprodeck.com` | A picture made of a deck | Nothing more | |
| Ai | The provider the person connected (Anthropic, OpenAI, Google, OpenRouter, another by its address, or a program or model on their own computer) | The setup of a connection, then each message. A crew, a study or a schedule goes on by itself once the person started it | Messages, attached pictures, and what Ai reads to answer: decks, notes, plans, games, pages of the web. With each message the date, whether it is a computer or a phone, the open page and the open deck. A longer conversation that is left is sent once more by itself, for Ai to note what it learned. The key. OpenRouter is told the app's name and its page on GitHub | Settings: remove the connection, or turn Ai off whole |
| Ai looking things up | DuckDuckGo, Yugipedia, YGOResources (`db.ygoresources.com`), YGOPRODeck, any public page. With Anthropic, their own search | Ai, while it answers | The words searched for, the page's address; to `ygoprodeck.com` a player's name that is looked up | Settings: what Ai may do outside the app |
| Ai watching a video | YouTube, for the title; Google Gemini | The person's ask, with their key | The video's address; to Google its title too, and what to look for | |
| Speech on a computer | Hugging Face (`huggingface.co`, `*.hf.co`), once | *Download*, in the setup or where speech is turned on | Which of four models. The sound never leaves | |
| Speech on Android | The phone's own speech service | The microphone pressed | The sound, perhaps to the maker of that service | |
| Words read aloud | The computer's own voice, which asks nobody; on Android the phone's own voice service | Talking with Ai, or *Say the moves aloud* at the duel table, off until then | The words read, perhaps to the maker of that service: an answer of Ai's, or from 1.3.8 the other player's moves | Settings |
| Studying a course | The course's site, and DuelingBook for a replay linked there, in a browser of the app's on the person's computer | The address given and *Begin*. That browser talks to its own maker too, as any browser does | What a visitor sends, under the person's login | *Stop* |
| Sync | The folder, WebDAV server or Google Drive the person chose | The place chosen; from then on by itself while the app is open, every ten to twenty seconds on Drive | Decks, webs, Prep, settings, guides, slides, finished duels, Ai's notes and conversations, what was written out of a seminar, own pictures. The device's own name, which on a phone often has its owner's in it. In Prep, where they were typed for a decklist, the person's name, Card Game ID and country; Ai's tools do not read those. **Not encrypted by the app**: whoever can open that place can read them | Settings: Sync off |
| A duel on one network | The other player's device, and no server | A table opened or joined | The moves, and what that seat may see. Not encrypted | Leave the table |
| The Lounge | Friends' browsers; through Cloudflare where a tunnel is set up | A passcode, then *Open*. The host's computer keeps friends' nicknames, decks and duels | What each seat may see. Where Ai is let into a room, what friends ask it goes to the host's provider with their nicknames and the table, and for one who asks privately their own hand | Close it |
| Your site | The person's own GitHub repository | Their click, each time | The guide | *Take down*. What was up before stays in the repository's history |
| Claude at your desk, the phone remote | Whoever holds the token; the paired phone. The first through Cloudflare where its door is on | Turned on by the person | What they ask for, never a key | Settings |
| Python in Ai World | Whatever the script asks | Allowed by the person, off until then. JavaScript there has no network | What the script sends | Settings |
| Report an issue | GitHub, in the browser | The person | The version and system. After a crash, its trace: read it before sending. The Rust app takes the person's folders out of it | |

A guide saved as HTML or PDF goes where the person puts it. Their own highlights and notes are in it only where they turn on
**Include my highlights and notes**, which is off each time.

The first table was watched. Of the second, messages to three providers, Ai's lookups, the large pictures, WebDAV and Drive were watched on 1 January 2027 against stand-ins ([how, and what is missing on the page](../rust/handoff/release-prep-security/what-goes-out.md)); the rest was read from the code.

**Which recogniser listens on Android.** From Android 12 on, where the phone has a recogniser that works on the device and knows the person's
language, that one listens: it is made to work without sending the sound away, by its maker's word; we have not watched it. Everywhere else the
phone's ordinary speech service listens, and it may send the sound to its maker. A spoken command asks that service to work offline where it can;
it need not. From Android 13 on whichever listens is also given names of cards in the deck, so that it spells them right, and the ordinary one may
send those with the sound.

The Rust app says so for as long as the ordinary one listens: "Your phone's speech service is listening. It may send what you say to its maker."
It takes over from the one on the device only where that one lacks the language (B1647, on kai's word of 1 January 2027, with that line). The
Kotlin app says nothing of it, and where the one on the device lacks the language it hears nobody.

## What is kept, and who else can read it

| | Where | Who else on the computer |
| --- | --- | --- |
| Everything but keys | The app's folder: `%APPDATA%\NeueMasterTool`, `~/Library/Application Support/NeueMasterTool`, `~/.local/share/neue-master-tool`, or the app's private storage on Android | Any program the person runs. Other users where the system lets them into the home folder: Windows and macOS do not, some Linux systems do. The Rust app closes its folder to them |
| Keys and logins | `secrets/credentials.json` in it, in plain text; on Android `credentials.bin`, encrypted by the device | Any program the person runs. No other user |
| Ai's conversations | `ai/sessions`, plain text | As the rest |

Planted keys of all nine kinds, with sync on, were found after a run in the keys file alone: not in the log, the settings,
the synced copy or any request. Backups and the diagnostics file name the folders they take, and the keys' is not one.

- **Backups** stay on the device. They hold Ai's conversations and are not encrypted, so one is not for sharing.
- **The diagnostics file** is made and sent by hand. It has the log, crashes and how long Ai's runs took, with no words of
  a conversation. A deck's name can be in the log.
- **Android's own backup** takes nothing of either app: the Kotlin app has turned it off since 1.5.11.
- **Removing the app** on a computer leaves its folder. Delete it by hand.

## The public page

[site/privacy.html](../../site/privacy.html) is what people read. It is up since 25 December 2026, on kai's word, with three corrections of 31 December (what is read aloud on Android; what a guide's page keeps in the browser; the way to sync's settings), and is the only text of it. Until then the
page of 1 October stood, which was wrong on uninstalling, on Yugipedia and on Google Drive, and left out much of the tables above.

**Whoever changes what the app sends anywhere writes the change to that page in the same work, here below. Only kai puts it up**: whatever is on `main` in
`site/` is published.

Waiting for kai:

1. The only contact is a public issue. A private address is needed (K13).
2. Who is responsible, and the parts for the EU and the UK (K14); an age, if the page is to name one (K5).

**Said since the first of these went up** (25 December, on kai's word): what the app asks for by itself "[doesn't] include your name or your deck lists, but YGOPRODeck can tell which
cards you looked at". It is so in 1.3.6 and in 1.3.7: the card list, small pictures by their card's number and one at a time, two public lists of Yugipedia's and GitHub's
releases, each with the app's name and version or nothing. A new request that begins by itself makes that sentence be read again.

**labrynth.info/privacy.html is a copy**, in kai's repository for that site (`privacy.html` on its `main`), of the same text word for word; only the link at its head differs, since the page
before it there is kai's guide. When the page here changes, so does that one, on kai's word.
