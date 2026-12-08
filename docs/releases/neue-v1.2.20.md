# Release notes — neue-v1.2.20 (desktop only)

*After neue-v1.2.19.* One fix, for Windows: **Claude at your desk can update the app again.** No APK: nothing here
reaches a phone or tablet.

## Fixed: an update by Claude put the old version straight back (Windows)

On 2026-12-07 Claude installed 1.2.19 on kai's PC and 1.2.18 was back ten seconds later, saying the new build "did not
say it was alive within 120 s". It had not been given 120 seconds, or any. The update's script waits with Windows's
`timeout` command, which ends at once when it runs without a console, as this script does. So the check looked for the
new build's sign of life 24 times in a row with no wait between, found none, and went back.

- The script now waits in a way that works without a console. A test refuses `timeout` in every Windows script.
- The update log gains a line, `installed <version>, starting it`, between "installing" and the outcome, so the next
  failure says how far it got.

**Updating from 1.2.18 or 1.2.19 to this version needs your own click on Update in the app once**: the script that runs
an update by Claude is the old version's own, and theirs has this fault. From 1.2.20 on, Claude can update it for you.

Nothing was lost: 1.2.18 went back whole and its data was not touched.

## Also

The New 3DS port is retired (kai, 2026-12-07): its code, builds and tests are removed from the repository. The published
3DS releases stay.

## Stored data

Unchanged. `operator/update.log` gains the line above; older builds ignore it.
