# When setting up fails: a key, a plan, and the first evening of Device sync

1 January 2027, critic A, on `usability/practice` at `7f820cd7dd`, the phone's window for keys and the desk's for plans and sync. Everything was against stand-ins on this machine: pretend services behind the real addresses, pretend `claude`
and `codex` programs, a pretend WebDAV server. Nothing was paid for and no real account was asked. Their answers are written from how these services answer; one thing was checked at the real one, without a key: OpenRouter
gives its list of models to anybody.

## A key

| What was wrong | What it says | Could somebody go on? |
| --- | --- | --- |
| Typed wrong: Anthropic, Google (OpenAI by reading) | "Anthropic did not accept that key. Copy the whole of it again, or make a new one.", and small what came back | **Yes.** Good |
| Typed wrong: **OpenRouter** | "**Ai is ready.** Your key is kept, and is not asked for again." Then in the chat "HTTP 401: User not found.", *Fix the connection →* | No: the setup said yes to a wrong key |
| No credit: Anthropic | "Ai is ready", then "Anthropic answered 400: Your credit balance is too low … There is no credit left with the provider: add some there, or choose another model." | Yes, though it is said twice, and "another model" of the same account does not help |
| The free limit: Google | After three tries nine lines: "HTTP 429: You exceeded your current quota … Quota exceeded for metric: generativelanguage.googleapis.com/generate_content_free_tier_requests, limit: 20 …" | No. And this is the first failure that somebody on the free way meets, in the first week |
| *Fix the connection →* | A list, *Add a connection →*, and all the steps again | Half. It should open this connection's own key, as LATER 96 does an address |

## A plan's program

| What was wrong | What it says | Could somebody go on? |
| --- | --- | --- |
| Not installed | Two lines for a terminal, *Open a terminal*, *Check again*, and "Claude Code is not installed, or not where the app can see it." | Hardly, if they never saw a terminal: not which of the two lines, nor what to do with it |
| Not signed in | "Not signed in yet." with *Sign in* and *Check again* | Yes. *Sign in* should be the strong one |
| Signed in to another account | "**Signed in.**" and nothing of which account; *Sign in* is gone. Help below: "Signed in with the wrong account: Run claude, type /logout" | No: nobody can know that it is the wrong one. The program says it, name and plan |
| **Signed in with a key, and not with a plan** | "Signed in.", then "**What it costs: Nothing more than your plan.**" | **It is not true**: each question is paid for. Claude Code and Codex alike, and both say which it is when they are asked |
| In the chat: logged out, no credit, limit reached, not allowed by a school's account | The program's own sentence **twice**: first as if Ai had said it, ending in "…", then as the failure. *Fix the connection* only for the first, and no *Ask again* for the other three | Yes, but it looks broken |
| Codex on an account without a plan | "To use Codex with your ChatGPT plan, upgrade to Plus: chatgpt.com" | Yes |

On a phone this way says "only on a computer: set it up there"; here the window was a computer's, so that was not seen.

## Device sync's first evening

The best of the three.

| What was wrong | What it says | Could somebody go on? |
| --- | --- | --- |
| WebDAV, a wrong password | "The server refused the sign-in. Check the user name, and use an app password where the service has them." | Yes. "Check the user name and the password" would be whole |
| WebDAV, a wrong address | "The address was not found. It should be the WebDAV address of a folder." | Yes |
| A place where nobody else syncs | "Synced at 14:35: 3 sent. No other device has synced here yet." | Yes, on the first day. A folder was not chosen (no file dialog here), its line is the same |
| The other device is on an older Neue | "With Robin's tablet (the older app, last changed 12 Dec 2026)." | Yes |
| **This** device is the older one, and the other's list has a format it does not know | "Invalid or unsupported device list in devices/rs-cccc2222dddd.json. Check the other device and sync again." | **No, and it points at the wrong device** |

## Musts

1. **A plan that is a key.** `claude auth status` gives `authMethod` and `apiKeySource`, `codex login status` says "Logged in using an API key". Then, at *Sign in*: "Claude Code is signed in with a key, not with your plan: each question is paid for."
   with *Sign in* still there; and at *Ready* the cost as for a key. An unknown answer says neither. The app that is out has it too, by reading.
2. **Which account.** "Signed in as robin@example.com, Claude Pro." with *Another account…* beside *Next*. Where the program does not say, "Signed in." as today.
3. **OpenRouter's key is checked** where it can be: it answers `GET /api/v1/key` with 401 for a wrong one. And for every service whose list is open to anybody, *Ready* does not say that the key was accepted.
4. **The program's own words once.** What Claude Code says itself (`<synthetic>`) is taken into Ai's answer in `claude.rs`, `message`, and again as the failure. It is never Ai's answer.
5. **The newer list of sync, said now.** Whoever has today's Neue on one device will read this sentence when a later one changes the list, and by then it cannot be changed: "Robin's laptop has a newer Neue than this device. Update this one, then sync again. Nothing was changed."
   Only where the list reads and its format is higher; a damaged one as today.
6. **Google's limit in a sentence**: "Google's free limit is reached, for this minute or for today. Ask again in a minute; if it says the same, tomorrow. Or choose another model." Where the answer says which, only that half. What came back stays small under it.

## Shoulds

- No credit: "There is no credit left at Anthropic. Add some on their page, then ask again." with the press *Open Anthropic's page →*. Once.
- Install: "Copy the first line. Open a terminal, paste it there and press Enter. When it has finished, press Check again." The second line under "If that does not work". "Not installed" is no failure before anybody has pressed something: say it as the first sentence, not as the last in black.
- The failure of the last key goes as another is typed.
- "about < $0.01": "less than a cent".
- "No other device has synced here yet.", after a day: "If one should have, see that both use the same folder, and that the app that syncs it is running."
