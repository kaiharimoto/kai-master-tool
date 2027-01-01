# Security and privacy checklist for the public release

Begun on 23 December 2026. "Read" is by reading the code, "run" is by trying it. Anything a stranger could use is told to the
lead and kept off this page until it is mended.

**What is left for kai, in plain words: [launch.md](launch.md).**

## 1. Secrets in the repository

| | Item | How it was checked | Found |
| --- | --- | --- | --- |
| ☑ | Every branch, tag and pull request, whole history | Run: gitleaks, and patterns of our own over all 23,218 files ever committed. The patterns again on 24 December over 38,244, and both on 28 December over every commit of all 129 branches since. The patterns alone on 1 January 2027, over 71,056 files of 155 branches, 527 tags and every pull request | One thing of the first tool's to retire, told to kai. **Open: K1**. Nothing since: what is new and looks like a key is made up, for the tests of what hides keys. `tools/release/no-keys.py` asks it of the newest files |
| ☑ | Commit messages, pictures' hidden data | Run | Nothing. 1,391 pictures carry no place, camera or owner |
| ☑ | The newest desktop, Android and preview files | Run on the `.deb`, the APK and the preview | Google's desktop client id and secret, which every installed copy must carry and Google does not treat as secret. No key of kai's |
| ☑ | What else the five released files show somebody who unpacks them | Run on 1.3.6 / 1.5.12, 25 December, on 1.3.7 / 1.5.13, 28 December, and on 1.3.8 / 1.5.14, 29 December: every file, and every file in every package within them (143,280) | No path, address or e-mail of a person's: the paths are GitHub's machines' and the libraries' own makers', the e-mails are in the libraries' notices. No test, source, debug file or note is packed, and the APK cannot be debugged. The maker is "kaiharimoto". **Found**: a sample guide no page shows, with a real player's name and event, taken out by `968f462d1`. 1.3.7 and every release before still have it; **1.3.8 has not**; and some hundred sentences that say "kai" ([entry 107](../IMPROVEMENTS.md)). 1.3.8 shows no other key, address, path or test than those two did, and its five files are the ones GitHub built |
| ☑ | Logs of the last three release builds | Run | Nothing |
| ☐ | Older releases and logs, and 9,595 build artifacts | Not read one by one | |
| ☐ | The workflows | Read, and `rust-release.yml` on 24 December | No secret reaches a pull request from outside. Release jobs that hold secrets run other people's actions by a movable tag: pin each to a commit. `main` is not protected: **K7** |
| ☐ | The Rust release's workflow | Read | Started by hand alone, so no fork can. Google's registration is given to the two build steps only, and nothing but the installers, the Lounge's page and the sums is kept. One job may write. Its three outside actions and Emscripten's tools are pinned to a commit; what is left by a tag is GitHub's own. Left: let `publish` wait for kai's yes |

**Personal.** kai's name and Gmail address are the author of about 42 commits. kai's words, decks and working habits are all
through `docs/`. No postal address, phone number or person's folder name was found.

### The Android signing key

It and its password are in the repository on purpose ([why](../../app/androidApp/keystore/README.md)). Once the app is
public, anyone can make an app that Android takes for an **update** of Neue: put on a tablet that has Neue, it can read the
decks, conversations and keys there. They still have to get the person to install it. The app itself fetches only from this
repository's releases.

| Way out | Installed tablets keep updating? | |
| --- | --- | --- |
| **A new private key, handed over by Android's own key rotation.** The next APK is signed with both and carries proof that the old key passed to the new | Yes. Android 9 and later take the new key when the signing tool is told to begin there (its own default begins at 13). Android 8 still goes by the old one | Recommended. A tablet that has taken it refuses the old key from then on, unless the old key is given the right to go back |
| A new app id and key | No. People move by a backup | Cleanest, and the most work for them |
| Leave it | Yes | Only for a private app |

**In this order**, agreed with the session for installers on 23 December 2026:

1. Make the new key. It goes in a protected GitHub environment, with a copy kept offline, never in the repository.
2. **Rotate in a Kotlin release of its own**, tried on the emulator, before the public release and well before 2.0.0. From then
   on every APK, one that goes back to the Kotlin app included, needs the new key and its proof. The two places that check the
   certificate (`release.yml` and the installers' trial) change with it.
3. **Register the package name with Google, with both keys**, before the public release.

**Why register.** By [Google's pages](https://developer.android.com/developer-verification), read on that day, apps from the
taking-part stores in Brazil, Indonesia, Singapore and Thailand must come from a verified developer since 30 September 2026,
and the rest of the world follows in 2027. An app from a website is not touched yet; later its user must first allow such
apps, with a day's wait. The lead has a note for kai on
when. A full account is
25 USD, once. The free one covers 20 or 50 devices (Google's pages disagree) and is not enough.

**What stays open.** Android 8 goes on taking the old key. No page we could read says whether a rotated key is accepted for a
registered name; several keys for one name are.

## 2. What leaves the computer

| | Item | How | Found |
| --- | --- | --- | --- |
| ☑ | A first start, both apps | Run in a closed network with every request read | [The list](privacy.md#what-the-app-asks-for-by-itself), watched again on 25 December (Rust, and Kotlin 1.3.6 and 1.3.7), and the packages of 1.3.7 and 1.3.8 on 28 and 29 December: the four, and nothing else. `tools/release/network-watch.py` holds it at every release |
| ☑ | Full-size pictures wait for a yes | Run on both | The Rust app asks first. Kotlin does from 1.3.7; 1.3.6 was seen to begin at once, and whoever pressed *Later* there is not asked again |
| ☑ | The four things asked by themselves are said in the app | Read on the joined tree, 31 December | In the setup and in Settings, with a link to [the page on the web](../../site/privacy.html). They cannot be turned off |
| ☐ | Everything the person turns on | Read, not run: it needs accounts | [The list](privacy.md#what-the-app-asks-for-once-the-person-says-so) |

## 3. Keys and logins

| | Item | How | Found |
| --- | --- | --- | --- |
| ☑ | Linux | Run, nine planted keys | Only in the keys file, which the app closed to other users by itself |
| ☑ | Log, settings, synced folder, requests | Run | None |
| ☑ | Backup, diagnostics, Ai | Read, and the app's own tests | None |
| ☐ | Windows, macOS, Android | Read | As designed. To be run on each |
| ☐ | Plain text on a computer | Read | The system's own keychain would keep them from a copied folder. Recommended for R6.7b |
| ☑ | The app's folder on Linux and the Mac | Run | Open to other users of some computers. **Mended in Rust** |

## 4. The doors

| | Door | How | Found |
| --- | --- | --- | --- |
| ☑ | The Rust app's phone remote, attacked on a wire | A desk and a phone, each a process of its own and the app's own code, with a third between them that has everything but the keys (`neue-ai/tests/remote_attacked.rs`, `neue-core/tests/remote_signed.rs`) | Nothing passed can be read or played again; altered, doubled, cut or late it is not done; a pairing code is good for one phone; a phone's line without its owner's approval grants nothing; every field of a signed message is in what is signed |
| ☑ | What is off until asked | Read, and no listening socket on a first start | The Lounge, the operator, the remote, network duels, sync, Python: all off |
| ☑ | The operator, Ai's local server, the sign-in's return | Read | Loopback only, token or state checked, sizes bounded |
| ☑ | The operator in the Rust app, attacked while the app ran | Run: `tools/release/operator-try.py` beside the real window, on a made-up folder in a network of its own | It holds: a wrong token, another Origin, the tunnel's header forged, bodies without end, too many calls in one message, every road to the keys, and settings it may not change. Its own token, put into calls, is in no answer and no file |
| ☑ | The same on the Kotlin app | Run on 1.3.7's own package, 28 December | Every road to the keys is shut, and every wrong token, Origin and forged header refused. Four small things were weaker than in the Rust app; 1.3.8 mends them, and its own package held in every trial on 29 December |
| ☑ | The Lounge's door in the Kotlin app | Run on 1.3.7's own package, 28 December, open to the network with nobody else on it | Without the passcode it gives its page and no card, picture or table. A cookie cut or lengthened, a socket from another site or from none, and every way out of the page's folder are refused, and wrong passcodes wait |
| ☑ | The Lounge in the Rust app, as a friend with the passcode and a page of their own | Read whole, and tried against the host with made-up friends | Nobody reads a hand, a Deck, a file or a key that is not theirs, and nobody comes in without the passcode. What one friend can take up of an evening is bounded. Not run over the internet |
| ☑ | Deck, web and guide files, codes, room messages, card data, in Rust | Run: 6.2 million damaged ones, and very deep and very long ones | No crash. A 6 MB guide of brackets takes 2 seconds |
| ☐ | Backups | Read and run | With the lead. In Rust, contents out of proportion are refused |
| ☑ | Pages Ai reads | Read | Kept to public addresses and marked as other people's words. The new app also checks the address it has connected to, so a public name cannot lead it to a private one |
| ☑ | A World's scripts | Read | JavaScript has no files or network. Python has the person's rights, and is off |
| ☐ | Updates | Read | Trust rests on GitHub and HTTPS alone: whoever gets kai's GitHub account reaches everyone. Two-step sign-in there, and for R8 a signature by a key kept off GitHub: **K6** |
| ☑ | Libraries in Rust, and the Java inside the Rust app's APK | Run on 31 December: every lock file against OSV, and what is built in from C by hand | [Nothing that a stranger could use](known-faults.md). `zbus` raised for Linux, and once more on 1 January. `tools/release/known-faults.py` asks again, by hand and in every trial of a release (rust-release.yml, a warning in its first job). Skia is to be raised in the first months after 2.0.0 |
| ☑ | Libraries in Kotlin | Run: against OSV, 28 December, 189 packages on the desktop and 218 on Android; the desktop's again on 31 December | On 28 December Jackson alone was named, which comes with Anthropic's own library. It was raised on the 29th to 2.21.10, which mends all of it, and on the 31st nothing is named on the desktop |

## 5. What is not code

This was written by a program, **not a lawyer**. Rows marked § are for one.

| | What | State | Recommended |
| --- | --- | --- | --- |
| K1 | The old Google project | kai says the old tool "is not used at all" | kai deletes the project. The lead has the steps |
| K2 § | **Card pictures, names and texts belong to Konami and others.** The app fetches them, and the repository holds real ones in `docs/`, `legacy/` and the card back | No permission and no published rule for apps like this was found | The largest risk. Ask a lawyer before a public word. Take real card art out of the repository, `legacy/` first. Stay free, keep "not affiliated", have an address for complaints |
| K3 | YGOPRODeck | [Its guide](https://ygoprodeck.com/api-guide/) says to keep pictures and not link to them, or be blocked. The app keeps them and stays under the rate reported elsewhere, 20 a second. Its part *Deck Lists* forbids taking their lists to put up on a site of one's own, by programs and AI agents too, with no exceptions, and shuts out who does it. The app reads the lists for the person alone, when they or Ai ask, and puts none up; whether that is wanted is for YGOPRODeck to say | Write to them, before the release at the latest: how many people, how much, and may the lists be read |
| K4 | 2 GB of pictures for everyone | On by default | Off until asked |
| K5 § | **Age.** [Google's Gemini terms](https://ai.google.dev/gemini-api/terms) ask for users of 18 and bar apps likely to be used by minors. [Anthropic's consumer terms](https://www.anthropic.com/legal/archive/99fb8cc5-8a81-4f86-bd11-16ac3503419c) say 18. Children play this game | The app never asks | Ai off until set up, with "18 or older, or as your provider allows" there. Ask about leaving Gemini out |
| K6 | A key to sign updates | None | Yes, with R8 |
| K7 | `main` | Unprotected | Protect it, and put release secrets in an environment that needs kai's yes |
| K8 § | Courses and replays: reading a paid course by program, listening to its videos, DuelingBook | `docs/NEUE.md` says Metafy's code of conduct forbids automated access | Leave it out of the public build |
| K9 § | Web search reads DuckDuckGo's page for browsers | Its terms were not read | Offer the provider's own search instead |
| K10 | Words from Yugipedia | CC BY-SA | Name it in Licences and beside what is quoted |
| K11 § | **Notices.** The Rust app showed none for 208 packages, Skia and three fonts | Written: [THIRD-PARTY.txt](../../rust/packaging/THIRD-PARTY.txt), by `cargo xtask notices` | Put it in every installer and open it from Settings › Licences; run `--check` in CI |
| K12 § | The Kotlin installers carry notices for FFmpeg, and none seen for the rest | Read | The same list for Kotlin, if it is released to the public first |
| K13 | A private address for security and privacy, and a `SECURITY.md` people can find | None | Turn on GitHub's private reports |
| K15 | The signing key and the package's name | Above | Rotate, then register, both before the public release |
| K16 | Guides saved as HTML or PDF | They leave out the person's own highlights and notes unless asked for each time | Done, as kai decided on 24 December 2026 (B169) |
| K17 | Android's own backup in the Kotlin app | Off since 1.5.11, as in the Rust app | Done |
| K14 § | A privacy page for the EU and UK: who is responsible, and on what ground | [The page](../../site/privacy.html) is up since 25 December, without these parts. [What waits](privacy.md#the-public-page) | Have the final page read once by a lawyer |
