# Release notes fragment — the crash journal, K.1b (`claude/operator-k1b`)

*Desktop and APK (the APK's crash handler keeps the journal too). `docs/phases/K.md` §3½, `NEUE.md` §4Ω.*

## New: every crash is kept

- Whenever the app crashes, it now keeps a record in `crashes/` in the app's data folder, besides the trace it shows on the
  next launch. The record holds the trace, the version, the page you were on, what was running (crews, Ai, a duel), and
  the app log's last 200 lines.
- If the app was ended without closing (the system closed it, or it crashed inside native code), the next launch on a
  computer writes that down too.
- If the Java runtime itself crashes, its report is moved into `crashes/` at the next launch, with its environment
  variables taken out.
- The newest 200 records are kept. They stay on this device: never synced, never in a backup. They do go in Settings ›
  Diagnostics' file.
- Claude at your desk can read them (`desk_crashes`). It groups the same bug across versions, and says whether a release
  fixed it or it came back.

## For releases from now on
A release that fixes a crash says so in its notes as `Fixes crash <id>`, with the id `desk_crashes` shows. That is how the
app knows a crash is fixed.

## Stored data
- New folder `<data>/crashes/`, holding `<yyyyMMdd-HHmmss>.json` and `hs_err_pid*.log`. It is this device's own.
- New file `<data>/updates/notes.json`, holding the notes of the releases the updater has read. It is this device's own.
- Preferences, the schema and the deck file are unchanged.
