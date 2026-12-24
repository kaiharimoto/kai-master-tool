# Updates in the Rust app

| What happens | What the app does | Held by |
| --- | --- | --- |
| A newer version is out | Asks GitHub as it opens, puts it on the bar, shows its notes | `neue-pages/tests/keeping.rs` |
| Several versions were missed | Offers the newest alone. Any version installs over any older one | `release_track`'s tests |
| No network | Says nothing at opening. Says why when the person asked | `keeping.rs` |
| The download is cut off | Keeps what came, and goes on from there the next time | `installers.rs`, and once against GitHub itself |
| The disk is full | "There is no room on the disk. The installer takes 42 MB" | `installers.rs` |
| What came is not what was published | Throws it away. It never gets an installer's name | `installers.rs` |
| The download is changed on the disk afterwards | Fetches it again | `installers.rs` |
| Going back | See below | [The switch](../rust/R8.md), its trial |

**Every installer is checked.** GitHub works out each file's SHA-256 when it is uploaded and gives it with the release. The
app fetches nothing it cannot check that way, and opens nothing that does not match. The Kotlin app checks only that the
server answered. This catches a file damaged or changed on its way. It does not help against somebody who can publish a
release here; only [signing](SIGNING.md) does.

**Only this repository's own preview releases can be fetched**, and only from the two hosts GitHub keeps files at. The
address is checked before each request (`neue-net/tests/law.rs`). In the switch's build (`--features switched`, `neue_core::edition`) the tags are `neue-v`, and `v` on Android.

The live check: `cargo test -p neue-net -- --ignored`. It passed on 23 December 2026 with `neue-rs-v0.3.0`.

## Still open

- **Putting the new version in place by itself.** Today the installer opens and the person goes on in it. Kotlin's way (the app
  closes, a script installs and starts the new one, and puts the old one back if it stays silent) comes with the port of
  its scripts in R6.8a. `installers::take` has the place for the old installer that is kept to go back with.
- **`alive.json`, the quit file and Keep Neue running** come with it. Without `alive.json` the old app's operator update
  puts the Rust app out again.
- **Android** installs its own updates in the switch's build alone (`v*` tags; `NeueActivity.install`): fetched and checked as on a desk, then
  handed to the system's installer. The first time, Android has to be told that the app may. **It has not run**: an emulator has to show it.
- **B108**: one release with a number too long to read stops the look for updates, in both apps.
