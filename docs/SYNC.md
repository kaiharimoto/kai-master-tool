# Sync — bring your cloud

Neue Master Tool keeps every device the same — decks, webs, Prep, the settings that are about you,
Ai's notes, guides and conversations, and your own card pictures — through a place you already have.
Settings › Sync chooses it:

| Choice | What it is | Set up |
|---|---|---|
| **Folder** | A folder another app keeps in sync: iCloud Drive, Dropbox, OneDrive, Google Drive for desktop, Syncthing. On Android, any folder the system's picker reaches (Syncthing, Nextcloud's app). | Choose the folder on each device. |
| **WebDAV** | Nextcloud, ownCloud, pCloud, Koofr, Synology, any WebDAV server. | The folder's WebDAV address, a user name and an app password. |
| **Google Drive** | Drive's hidden app data folder. | Sign in with Google. |

Everything is free on the person's side. Google Drive needs the app registered with Google once (below);
until its keys are in the repository's secrets it is not offered. Dropbox and OneDrive sign-ins were built and taken
out (kai: not popular enough); their desktop apps still work as a synced folder.

## Working on one guide from a phone and desktop

1. Update both apps in place. Choose the same Google account under **Settings › Sync › Google Drive** on both devices. Leave **By itself** on. Use **Sync now** to check immediately.
2. In **Decks**, tap **Guide** under the deck name. The chapter count identifies a deck with a book. Two copies of the same deck can have identical titles and separate books. Opening a different guide leaves the current builder draft in place.
3. Choose **Edit** and a heading or passage, then **Save**. Choose **Suggest** for a proposed change in a review pass. Suggestions leave the published wording alone. Neither operation updates a public site.
4. A local save can finish offline. The guide reports when a sync is pending, when the store has the guide, and when another device has acknowledged matching book, reader marks and suggestions. Open the app again after losing connectivity. Keep it open until the first download finishes. Android can suspend a backgrounded app.

Each saved passage travels as part of the book. The editor checks the latest copy before writing, keeps a draft when a passage changes, and preserves unknown JSON fields. The engine merges changes to different fields by stable chapter, section, block and mark IDs. An overlapping edit keeps both originals under `ai/guide-recovery/<source filename>/<sha256>.json`. Choose **Review copies** to read, copy or export them. Keep both apps current for simultaneous edits. A guide version can include the writers already incorporated and up to 16 recent ancestor hashes. Older manifests still load.

The current custom home points to its own immutable art pack. Sync verifies the pack's SHA-256 and validates the archive on import. An existing guide can receive missing artwork without a text edit. A pending pack leaves the text readable. A signed-in store shares the selected guide assets, including custom code. Other local packs stay on that device.

The separate **Your desk** remote still requires a paired phone and a running desktop. It uses the existing signed requests when connected through sync. Google sign-in alone grants no control of the desktop.

## What travels, and what stays

- **Travels:** saved decks (`decks/<id>.json`: name, sections in order, notes, the `.ydkx` payload),
  each web (`webs/<id>.json`), Prep (`prefs/prep.json`), the settings in `SyncedPrefs.SYNCED` and Ai's
  in `AI_SYNCED` (`prefs/neue.json`), TCG/OCG and effect search (`prefs/format.json`), everything in
  `<data>/ai` but its keys, `<data>/custom-art`, and Present's presentations and their pictures
  (`present/<id>.json`, `present/media/<sha>.<ext>`, 1.0.70; files, so the newer one is kept).
  Recordings never travel.
- **Stays:** the window, pane widths, zoom, orientation, text size, what is open (`SyncedPrefs.DEVICE`),
  Ai's connections and every key (`SecretStore`: they never leave a device), the card pool and the
  downloaded art (each device fetches its own), the voice models.
- `SyncedPrefsTest` (in `SyncTest`) fails when a setting is added to `NeuePreferences` or `AiPrefs`
  without being put on one side.

## How it works (`core/sync`)

- The store holds `blobs/<sha-256>` (an item's content, named by its hash, never rewritten) and
  `devices/<device>.json` (each device's `Manifest`: which version of every item it holds). **No two
  devices ever write the same file**, so a folder synced by another app cannot be left half one
  device's and half another's.
- Each device keeps what it last agreed (`<data>/sync/state.json`) and decides each item three ways
  (`SyncPlan`): changed here only → send; changed elsewhere only → take; both, the same → agree; both,
  differently → a conflict, by the item's rule: **decks** keep both (the newer wins, the other becomes
  "Name (from Phone)"), **settings and Prep** merge key by key (`JsonMerge`), **Ai's memory** (its `.md` files but
  `SOUL.md` and skills) merges entry by entry against the version both started from, and **a deck's session reports** are
  both devices' filings (1.0.98, `SyncMerges`: learning on one device never erases another's), **a deck's judged hands**
  (`shootout/`) join hand by hand, one erased staying erased (B681), **files** go to the newer, and the other version, where it is words, is put in `<data>/sync/kept` on the device that settles it, with a note. A list of things
  with ids in a JSON document (Prep's games and events, the lists of cards) merges one by one. An edit always beats a deletion. A
  device meeting a store for the first time takes what is there.
- **Every version says what it was made from** (B900, `GuideHistory`): the last edit it holds of each device, and up to 16
  ancestors by the first 12 letters of their hash. So two devices that each sent a change before seeing the other's are settled as any
  two edits are, by the device that made the one that was passed. A build from before sends no such history for anything but a
  guide, and beside it the newer of two such changes still stands alone. After long tangles (three devices, dozens of edits and no
  time to settle) something taken out may come back; nothing written is lost.
- **What does not read waits.** A file that merges and cannot be read on one side is not merged, written over or sent. Nor is a
  document of the app's own cut off in the middle (a presentation, a replay); what a world or a skill holds is not judged. The rest
  syncs, the log and Settings name the file, and it goes on once it reads again.
- Blobs go up before the manifest that names them; the state is saved only at the end; a failure part
  way is redone next time. A pulled blob is checked against its hash.
- Automatic sync runs at startup, on Android foreground return, on opening a guide, and about 1.5 seconds after a watched change settles. A save during a transfer queues another pass. A phone in the foreground or a running desktop checks Drive device manifests every 20 seconds, every 10 seconds with a guide or remote open. Full passes also run at least every three minutes while active and online. Other stores check every 10 seconds in the reader or remote and every three minutes otherwise. Network failures back off. **Sync now** bypasses that delay.

## Registering the app with Google

Free, done once, by the app's owner. The browser signs in on Google's own page and comes back to the app
at **`http://localhost:53682/`** (`CloudSignIn.REDIRECT`), where the app listens for that one request — on the
desk and on Android alike. The client id and secret live in the repository's GitHub secrets, `GOOGLE_OAUTH_CLIENT_ID` and
`GOOGLE_OAUTH_CLIENT_SECRET` (Settings › Secrets and variables › Actions). The release workflows hand them to
the build, and `:core`'s `generateCloudKeys` writes them into a generated `CloudKeys` — never into the
repository. A local or CI build has none, and Google Drive is not offered there.

### Google Drive

1. [console.cloud.google.com](https://console.cloud.google.com) → create a project, "Neue Master Tool".
2. APIs & Services → Library → **Google Drive API** → Enable.
3. Google Auth Platform → **Branding**: app name, support email, developer email. **Audience**: External,
   then **Publish app** (in Testing, sign-ins expire after seven days and only listed testers may sign in).
4. **Data Access** → Add scope `https://www.googleapis.com/auth/drive.appdata` (non-sensitive: no review).
5. **Clients** → Create client → **Desktop app** → copy the **Client ID** and **Client secret** into the
   repository's secrets `GOOGLE_OAUTH_CLIENT_ID` and `GOOGLE_OAUTH_CLIENT_SECRET`. (Google: an installed app's secret "is obviously not treated as a
   secret".) Desktop clients accept any loopback port; nothing else to register.

Once the id is in, Google Drive appears in Settings › Sync on the next release.
