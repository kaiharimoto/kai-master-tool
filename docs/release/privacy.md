# Privacy: what the app does

Written on 23 December 2026 from the code, and watched running. It covers the shipped Kotlin app (desktop 1.3.0, tablet
1.5.7) and the Rust preview. "The person" is whoever uses the app. The page people read is
[site/privacy.html](../../site/privacy.html); what it must change is [at the end](#what-the-public-page-must-change).

**In short.** The developer runs no server and receives nothing. There are no accounts, adverts, analytics or automatic
crash reports. What the person makes stays in the app's folder on their device until they turn on something that sends it.

## What leaves without being asked for

On a first start both apps were run on an empty profile inside a closed network that answered every name and wrote down
every request. Nothing else was contacted, no request had a body, a cookie or an identifier, and each names only the app.

| To | What is asked | When | Kotlin | Rust |
| --- | --- | --- | --- | --- |
| `db.ygoprodeck.com` | The version of the card list, then the list | Each start; the list when it changed | Yes | Yes |
| `images.ygoprodeck.com` | Small pictures of the cards on screen | As cards are shown, then kept | Yes | Yes |
| `images.ygoprodeck.com` | **Every** card's full picture, about 2 GB | From the first minute, before the setup asks. On a phone or tablet, only on Wi-Fi | Yes | No |
| `yugipedia.com` | Where cards were printed, and the banned lists | At a start, then kept | Yes | Yes |
| `api.github.com` | Whether there is a newer version | Each start | Yes | Yes |

Each of these sees the device's internet address and the time, as any website does. YGOPRODeck can tell from the small
pictures which cards were looked at.

## What leaves once the person turns it on or asks

The Rust preview has none of these yet but the duel on one network and the tournament lists.

| What | Where it goes | What is sent |
| --- | --- | --- |
| Ai | The provider the person connected, or a model on their own computer | Their messages, attached pictures, and what Ai reads to answer: decks, notes, plans, games |
| Ai looking things up | DuckDuckGo, Yugipedia, YGOResources, YGOPRODeck, and any public page Ai picks | The words searched for, the page's address |
| Ai watching a video | YouTube, and Google Gemini with the person's key | The video's address |
| Talking to the app | Desktop: nothing, once Hugging Face has given the speech model. Android: the phone's own speech service, which may send the sound to its maker | The sound, on Android |
| Studying a course | The course's own site, in a browser on the person's computer, under their login. DuelingBook for a replay linked there | What a visitor sends |
| Sync | The folder, WebDAV server or Google Drive the person chose | Decks, webs, Prep, settings, Ai's notes and conversations, own pictures. **Not encrypted by the app**: whoever can open that place can read them |
| A guide saved as HTML or PDF | Wherever the person puts it | The guide. Their own highlights and notes only where they turn on **Include my highlights and notes**, which is off each time |
| A duel on one network | The other player's device | The moves and what that seat may see. Not encrypted |
| The Lounge | Friends' browsers, through Cloudflare when a tunnel is set up | What each seat may see. The host's computer keeps friends' nicknames, decks and duels |
| Your site | The person's own GitHub repository | The guide they publish |
| Claude at your desk, the phone remote | Whoever holds the token, or the paired phone | What they ask for, but never a key |
| Report an issue | GitHub, in the browser | The version and system. After a crash, its trace: read it before sending. The Rust app takes the person's folders out of it |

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
- **Android's own backup** copies the Kotlin app's storage to the person's Google account when they have that on. The keys
  file goes too, and cannot be opened elsewhere. The Rust app turns this off.
- **Removing the app** on a computer leaves its folder. Delete it by hand.

## What the public page must change

The page is good and mostly true. These sentences are not, or say too little:

1. "Uninstalling the app … removes them": not on a computer.
2. Keys are "never put in a backup": true of the app's own, not of Android's.
3. Yugipedia is named only for Ai. It is asked at a start.
4. Not named: a saved guide holding the person's notes, the 2 GB of pictures, the Lounge and Cloudflare, duels on one network, the phone's speech service,
   YGOResources, YouTube, DuelingBook, course sites, Your site, the remote and Claude at your desk.
5. "The assistant is off until you set it up … Children: the app collects nothing": add the providers' own age limits.
6. It should say that synced copies and backups are not encrypted.
7. The only contact is a public issue. A private address is needed.

The page is published from `main`, so the lead or kai changes it.
