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
| The person presses *Install* | On Windows and a Mac the app closes, a script puts the new one in place and opens it again. What an answer, a take or a crew would lose by it is said first, and the second press goes on. On Linux the system opens the installer, and the person goes on in it | `updates.rs` (`goes_over`), `rust-update-walk.yml` |
| Claude at your desk installs one | The same, unattended; the old one comes back if the new one stays silent for two minutes (`alive.json`) | `rust-operator-walk.yml` |
| Going back | See below | [The switch](../rust/R8.md), its trial |

**Every installer is checked.** GitHub works out each file's SHA-256 when it is uploaded and gives it with the release. The
app fetches nothing it cannot check that way, and opens nothing that does not match. The Kotlin app checks only that the
server answered. This catches a file damaged or changed on its way. It does not help against somebody who can publish a
release here; only [signing](SIGNING.md) does.

**Only this repository's own preview releases can be fetched**, and only from the two hosts GitHub keeps files at. The
address is checked before each request (`neue-net/tests/law.rs`). In the switch's build (`--features switched`, `neue_core::edition`) the tags are `neue-v`, and `v` on Android.

The live check: `cargo test -p neue-net -- --ignored`. It passed on 23 December 2026 with `neue-rs-v0.3.0`.

## Still open

- **Android** installs its own updates in the switch's build alone (`v*` tags; `NeueActivity.install`): fetched and checked as on a desk, then
  handed to the system's installer. The first time, Android has to be told that the app may. Whole on Android 14 and 16, on phone and tablet, with six mistakes
  made on purpose each found (`update-on-android.py`, run 52941358084). From GitHub's real release it has not run: the first is 2.0.0 ([the plan](updates-plan.md)).
