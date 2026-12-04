# Release notes — neue-v1.2.18 (desktop) and v1.4.94 (APK)

*After neue-v1.2.17 / v1.4.93.* **Claude at your desk can now work the app for you, and keep it running and up to date
while you are away.** These are desktop features. The APK carries the shared code and has no change you will see on a phone
or tablet.

## New: Claude can work the app for you

While Claude at your desk is on, Claude can act in the app as you would, not only read it:

- press any of the app's keys or menu commands;
- use any of Ai's tools as you would;
- change a setting. The whole change is checked first, so a mistake changes nothing;
- start, stop or resume a crew, answer its questions, and Keep, Undo or Hold its work and Heavy Swarm's;
- leave you a note in the app ("Claude: …").

Each of these is marked as one that changes things, so your Claude app asks before it runs unless you have allowed it.

The app records what Claude did as Claude's:

- a crew it started says so;
- a Heavy Swarm decision says "Claude, for you at the desk";
- a duel move stays your seat's, with a mark that Claude made it.

Every call is still written down in Settings › Claude at your desk.

**What it will not do:**

- read your keys;
- turn Python on, run a World's Python, or start the Mapper's trainer;
- run anything of Ai's while a Codex connection is in use, since Codex can read this computer's files;
- change anything that says where a key is sent. That covers your Ai connections, and Sync's service, folder, WebDAV address
  and account;
- open its own door or change its address. The one change it may make to its own switches is to turn itself off.

Ai's own helpers never inherit what Claude may do: the permission covers the one call Claude makes, not the work that call
sets going.

## New: updates with a way back

- Claude can update the app for you. First it says what it would install and how it would come back. It installs only when
  asked a second time. It waits for running work to finish, or stops and says what is running.
- The build you had is kept in `updates/` in the app's data folder. If the new build does not say it is alive within two
  minutes, or crashes three times within its first hour, the one you had is put back by itself.
- An update that changes the database is installed only when Claude is told to go ahead anyway. Putting the old build back
  would keep the newer database, so the backup the new build takes at its first start is the way back for your data.
- How each update ended is written in `operator/update.log`, and Claude reads it.
- Claude can also restart the app.

## New: Keep Neue running

Turn it on in Settings › Claude at your desk › **Keep Neue running** (off until you do).

- It starts the app when you sign in, and again within ten minutes if the app closed without you quitting it. So Claude and
  running work come back after a crash with nobody there.
- When you quit the app yourself, it stays closed.
- It is a task that belongs to your own user (Task Scheduler on Windows, a LaunchAgent on a Mac) and needs no administrator.
- Turning it off removes it. One left behind by a reset is removed at the next start.

## Changed: a crash no longer waits for a click

- After a crash, the app opens straight away and says what went wrong in a note, with **Copy trace**. The trace is kept in
  `last-crash.txt` and in the crash journal.
- **If the app crashed at startup twice in a row**, the plain crash screen shows instead (Copy, Report, Continue), because the
  window that would show the note is what is failing. Once a start gets past it, the screen does not come back.
- The tablet's and phone's crash screen is unchanged.

## Stored data

The schema and the deck file are unchanged. New, all read as absent or off from what older builds wrote (held in
`OldDataTest`):

- a preference, `operator.keepRunning`;
- `via` on a duel entry's provenance, and `person: "operator"` in Heavy Swarm's journal;
- the files `<data>/operator/update.log` and `<data>/operator/quit`, and installers kept in `<data>/updates/`. These belong
  to this device: never synced or backed up.

## Not verified

These can only be proved on your own computers. The scripts are held as text by tests here.

- On Windows: the update swap and its rollback. Also whether the scheduled task registers without an administrator, and
  whether the Startup file and the quit marker behave as described.
- On the Mac: the update swap with its alive check, and the LaunchAgent.
- The three-crash rollback, and the crash screen after two crashes at startup. The rule is tested; the window is not.
