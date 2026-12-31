# Before strangers get Neue

31 December 2026. This is about telling the public, not about 2.0.0 on your own devices, which does not wait for any of it. Written by a program, **not a lawyer**.

## Yours, kai

**Before you tell anybody, in this order**

| | What | Why | How long |
| --- | --- | --- | --- |
| 1 | **Ask a lawyer about the cards.** Neue shows Konami's card names, texts and pictures. Ask three things: may a free app do that; may the project's page show them; and are your privacy page and terms right for people in the EU and the UK? | The largest risk there is. Other fan tools do the same, and nobody has found a rule that allows it | An hour with a lawyer. It costs money |
| 2 | **Write to YGOPRODeck.** Every card and picture comes from them. Tell them that you will offer the app to the public and roughly to how many, and ask whether that is fine and whether it may read their tournament lists | Neue keeps to their written rules, but the tournament page is not in them. If they shut the door, new people get no cards | One e-mail |
| 3 | **Say from what age.** Claude and Gemini both ask for 18, and children play this game | Question 23 of the lead's list. We advise one line where Ai is set up: "18 or older, or as your provider allows" | One answer |
| 4 | **Turn on private reports.** On GitHub: the project's *Settings*, *Advanced Security*, *Private vulnerability reporting*, *Enable* | Today somebody who finds a hole can only tell the whole world | A minute |
| 5 | **Guard your GitHub account.** Two-step sign-in, best with a key or passkey. Then protect `main`: *Settings*, *Rules*, *New branch ruleset*, no force pushes and no deleting | Whoever gets into that account can send an update to everybody who has Neue | Ten minutes |
| 6 | **Make the new Android key**, by [its page](android-key.md), and then register the app's name with Google | The old key is in the public project, so anybody could make a false Neue that Android takes for an update. Google's check costs 25 dollars, once | An evening. The lead says when |
| 7 | **Delete the old Google project** of the first tool | An old key of it can still be read in the project's history | Five minutes; the lead has the steps |

**A yes or a no from you, and we do the rest**

| | Question | We advise |
| --- | --- | --- |
| 8 | Real card pictures stand in some 600 pictures of the project itself (screenshots of the design work, the README, the guides, `legacy/`). Take them out before the launch? | Yes: made-up cards in their place, as in the help pages already. The project's history would still have them, so ask the lawyer whether that matters |
| 9 | Should the public version be able to study a paid course, and read replays from DuelingBook? | No. Metafy's rules forbid visits by a program. Keep it for yourself |
| 10 | Ai's own web search reads a page of DuckDuckGo's, and they ask programs to stay off it | Leave it out for the public, and let the provider's own search do it |
| 11 | Sign the updates with a key kept off GitHub? | Yes, in the months after. It makes 5 less frightening |

**Nice to have:** a private address for questions about privacy, and your answers to 24 and 25 of the lead's list (two sentences of the privacy page).

## Ours

| | |
| --- | --- |
| ☑ | [Every library looked up](known-faults.md) on the public lists of faults: nothing a stranger could use. A script asks again before each release |
| ☑ | The app says what it asks for by itself, in the setup and in Settings, and no large picture is fetched without a yes |
| ☑ | A privacy page and terms, up and true to what the app does. A robot watches at every release that it asks for nothing more |
| ☑ | The doors attacked, each on the app while it ran: the phone's, Claude's at the desk, the Lounge's |
| ☑ | Notices of 386 packages, in the installers for Windows, the Mac and Linux |
| ☑ | A release refuses itself where a test fell, and what others wrote for it is held to one version |
| ☐ | The notices in the APK too, and opened from *Licences* in Settings, with Yugipedia (CC BY-SA 4.0) named there. The session for the notices has it |
| ☐ | Once 4 is done: the words below at the head of `docs/SECURITY.md`, which GitHub shows to whoever asks how to report |
| ☐ | Once 3, 8, 9 and 10 are answered: each of them |
| ☐ | Skia raised, in the first months after 2.0.0 |
| ☐ | Keys kept by the system's own keychain on a computer. Today they are in a file that only the person's own account can read |

The words for `docs/SECURITY.md`:

> **Found a hole?** Please don't open an issue for it. On this page press *Report a vulnerability*: only the maker sees it. Say which version and system, and how to see it happen. Never send a real key or
> somebody else's data. There is no reward, and you will be named in the notes of the release that mends it if you wish.
