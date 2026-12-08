# Release notes — neue-v1.2.21 / v1.4.96

*After neue-v1.2.20 / v1.4.95.* Two things: **Neue is quiet when nobody is looking**, and **Claude at your desk and Ai now
work in turns**. The first reaches the desktop and the APK; the second is the desktop's alone.

## Quieter when nobody is looking

`docs/PERFORMANCE.md` §2. Measured on the build machines; your own PC's log is the proof, and Claude reads it after the
update.

Chessy's takeover no longer keeps the window drawing after it has played: 1.2.20 asked for a frame at every refresh from the takeover's end until the app closed. That is the likely cause of a desk drawing thousands of frames a minute overnight; it is not confirmed until a night on this build shows it.

**Not finished.** On a real Windows machine (the build service's, run 47979318564) a minimised Neue drew 0 frames a
minute, as meant. With the window up and nobody there it still drew about 320 frames a minute, around five a second,
focused or not: far below 1.2.20's every-refresh redraw, and not yet the zero the lines below aim at. What asks for
those frames, by the build service's own minute lines, is the first download of the HD card art: while originals
arrive the art's progress is redrawn every 400 ms, and the drawing stops when the download is complete (23 minutes into
that run). A desk whose HD art is already whole should rest at zero; a desk still downloading will not until the next
release, which holds that redraw until someone is back.

- **The window rests after you leave it, on the Builder too.** When the mouse left Neue's window in the middle of the
  cursor's little snap onto a card or button, the cursor kept redrawing the whole window at every refresh of the display
  until the mouse came back: on a 240 Hz monitor, 240 times a second all night, minimised too. It now stops as soon as the
  mouse is out. This was the "Chessy never rests" report of 1.2.20; it was never her.
- **A minimised Neue draws nothing.** While the window is down in the taskbar it no longer draws at all; Ai's work, a crew
  or a study carry on, and the window shows everything that happened the moment it comes back up. (Windows and Linux. The
  Mac stops a minimised window itself; not measured there.)
- **Ai's work no longer keeps the faces moving with nobody there.** Ai and Chessy hold still a minute after you last touch
  the app, or as soon as the window is in the background, even while Ai works through a crew or a study overnight. The work
  itself still shows as it happens: words, tool lines and status.
- **Zen holds still when you are not looking**, and floats on from the same place when you come back.
- **Chessy's room, her gift drawer and Ai's waiting ring in World rest too.**
- **Chessy's copies stand still while they stand still**: a copy beside Ai's work draws only while she blinks in or out.
- **Ai's face no longer redraws the window as the mouse moves.** Its eyes still follow the pointer, at the face's own pace.
- **An open gift no longer keeps the window busy.**
- **The log's minute line says which memory grew**: beside the process's private bytes it now gives the JVM's committed
  heap, non-heap, direct buffers and thread count. Memory still rises a little with each crew on Windows and the cause is
  not yet known; these numbers are how it will be found.

## Crews that keep going

- **An overnight crew no longer stops at its lead's 24th step.** On 1.2.20 a crew's lead was cut off after 24 rounds of
  tools, often before it had written anything. The lead of a crew started under a profile now has the rounds its profile
  gives (overnight: 200), and the app itself cues it on while its plan has open parts, never past its budget, never after
  Stop or an error, and it stops when three cues in a row change nothing.
- **A profiled crew survives New chat and a restart.** A lead cut off by a restart is cued again when its conversation is
  the panel's and idle.
- **Why a crew's run ended is kept** in its log and said to Claude.
- A question a profiled crew puts in the tray is answered "no" after 30 minutes. The overnight preset never asks.

## Claude at your desk and Ai, in turns (desktop)

`docs/operator/REDTEAM.md` is the red team's report; `docs/phases/K.md` §8 is what was built from it.

- **Ai can message Claude.** In a conversation Claude opened, Ai's own run can leave Claude a message (`tell_claude`).
  Everything about the message but its kind and words is stamped by the app, and the app limits how often, how far a thread
  may go back and forth, and how much a day may cost. A day that cannot be measured pauses the channel.
- **Claude can give Ai a turn** (`desk_ai_say`) and reads the answer in its inbox. One speaker at a time; the panel is never
  switched under you; you speaking in that conversation closes Claude's thread. Claude's words to Ai are marked as Claude's:
  never your words, never evidence, never memory of you.
- **While a message of Ai's is unread or fresh, Claude cannot change anything as you**: no crew Start or Keep, no action
  that changes, no settings. This is so that words Ai wrote can never steer Claude's hand on your app in the same breath.
- **Claude may keep a write that read from outside the app only when it is verified** (your decision of 7 December): every
  number proved by the app's own tools on the deck as it is, every playbook entry checked by a run, and Claude must have
  read it first. Anything else waits for your own Keep.
- **Conversations begun before this version, or brought from another device, are read by Claude as having read from
  outside the app**: Ai's messages from them hold Claude's changes longer, and Claude cannot keep their helpers' writes for
  you. Your own use is unchanged.
- **Claude never reverses a decision of yours within 30 days**: a draft you kept or refused, an edit or undo against a
  proposal, a card you changed in a deck, a setting you changed since Claude set it.
- **New for Claude to read**: the decisions made (`desk_decisions`), a digest since its last visit (`desk_digest`), the
  window's own accessibility tree (`desk_tree`), and screenshots cropped and compared. When Claude says how often it will
  check in and misses it, the app tells you once.
- **A crew's brief no longer proves a number.** A number in the brief Claude or a lead gives an agent is refused in a guide;
  the agent computes it itself.
- **Updates and restarts by Claude are sturdier.**
  - One app runs on one data folder. A second start waits 20 seconds for the first to let go, then leaves.
  - Your own Update waits for the old app to close before it installs.
  - Keep Neue running is held off while an update, rollback or restart runs, so it can no longer start the old build
    mid-install.
  - A Windows script that waits more than 60 seconds for the old app ends it and says so in `operator/update.log`.
  - The server and the tunnel come back by themselves with a backoff; a tunnel that is up but unreachable is tested from
    outside and logged.
- `reader_guide` for Ai: `read_chapter` returns pages, rewriting a written chapter needs its `base`, and `replace_block`
  is new.

**Not yet tried on a real desk**: a crew reopened after a real crash, `desk_wait` through the tunnel, and the update job on
an installed build. Claude tries each on your PC after this update and says what it finds.

**Installing this one**: 1.2.20's own update script does not hold Keep Neue running off. Switch Keep Neue running off
before Claude installs this version, and on again after. From this version on that is not needed.

## Stored data

All additions; older builds ignore them, and nothing is renamed or removed. Preferences, the schema and the deck file are
unchanged.

- A conversation's turn may carry who wrote it (`by`) when that is not you.
- A crew's log may carry why its run ended; a run profile may carry its parts and its lead's rounds.
- `ai/crews/…/outside.json` gains two keys, `@desk` and `@unknown`.
- Under `<data>/operator/`, this device only, never synced or backed up: `inbox.jsonl`, `channel.json`, `readers.json`,
  `requests.jsonl`, `delivered.json`, `settings.json`, `checkins.json`; `alive.json` gains `serverAt`.
- `<data>/neue.lock`, held while the app runs.
