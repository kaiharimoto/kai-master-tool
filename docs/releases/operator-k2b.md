# Release notes fragment — Claude at your desk runs unattended, K.2b (`claude/operator-k2`)

*Desktop only. `docs/phases/K.md` §3½, `NEUE.md` §4Ω.*

## New: updates with a way back

- Claude can update the app for you (`desk_update`). First it says what it would install, and only installs when asked a
  second time. It waits for running work to finish, or stops and says what is running.
- The build you had is kept in `updates/` in the app's data folder. If the new version does not start properly within two
  minutes, or crashes three times within its first hour, the one you had is put back by itself.
- How each update ended is written in `operator/update.log`, and Claude reads it.
- Claude can also restart the app (`desk_restart`).

## New: Keep Neue running

Settings › Claude at your desk › **Keep Neue running** (off until you turn it on). It starts the app when you sign in, and
again within ten minutes if it has closed, so Claude and running work come back after a crash with nobody there. It is a
task of your own user (Task Scheduler on Windows, a LaunchAgent on a Mac) and needs no administrator. Turning it off removes it.

## Changed: a crash no longer waits for a click

After a crash, the app opens straight away and says what went wrong in a note, with **Copy trace**. The trace is kept in
`last-crash.txt` and the crash journal. The tablet's and phone's crash screen is unchanged.

Stored preferences: `operator.keepRunning` (absent → off).
