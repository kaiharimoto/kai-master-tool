# Release notes — neue-v1.2.12 (desktop) and v1.4.89 (APK)

*The patch after neue-v1.2.11 / v1.4.88, on its own.* From `claude/activity-leak`, which fast-forwards `main` from 638f90d9
once those are published. It changes Neue's shared code (`NeueHolders`, `NeueEffects`), so it ships on both tracks. The
desktop should behave exactly as before.

## Fixed
- **The app no longer keeps a closed screen in memory (Android).** Each time Android closed the app's screen while the app
  lived on, the whole screen stayed in memory with a complete set of the app's state, card pool included. On the CI emulators
  memory roughly doubled over six walks. It hit you when the screen was destroyed under a running app:
  - Back on Android 11 and earlier;
  - "Don't keep activities" in the developer options;
  - the system reclaiming the screen on its own.

  Android 12 and later handle rotation and the rest in place, so most devices met it rarely. What held the screens:
  - the crash reporter, installed again by every screen and chaining the last;
  - Ai's background work, which kept each screen's own set of state alive;
  - a double-tap waiting for its second tap.
- **The app now keeps one set of state for its whole life**, made when the first screen opens. Every screen after uses it,
  and what the app needs of a screen (file pickers, the share sheet, the installer) is asked of the one on screen now.
- **A screen made again carries on where you were**: the open deck and the page stay as you left them instead of reloading.
  A deck file opened from another app still opens.
- **The crash report still shows when the app cannot start.** The app's state is built only after the crash screen, so a crash
  in building it (a settings document that will not read, say) still shows its report on the next launch.

- **Ai's answer finishes properly after its screen closes.** An answer still running when the screen was closed (swiped from
  Recents, say) now stops its "Ai is working" notification and wake lock when it ends, and says "Ai answered".
- A file picker, permission request, photo or date picker still open when the screen closes now ends instead of waiting for
  ever; the card art's background download keeps one ticker however many screens come and go.

## Stored data
- Nothing stored changes: no new preference, file or payload key; SQLite schema still 4.

## Tests
- Every emulator walk asserts **at most one live screen** after it, on the phone and the tablet. A walk proves a second screen
  shares the app's state and still opens the deck file it was started with; another proves the crash screen stands without
  building anything. On the release's commit every walk ended with 0 or 1 screen alive.
- The walks' total memory (PSS) still climbs from walk to walk (about 280 MB to 450–490 MB). **That is the test, not the app**:
  the walks share one process, and each is given a cold start by dropping the app's state (`dropHoldersForTest`, never called by
  the app), whose own background scopes keep running. So the reading for the leak is the number of live screens, not PSS.
