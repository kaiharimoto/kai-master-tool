# Tools for the Rust rewrite

For the sessions that port, review and merge ([the fleet](../../docs/harness/FLEET.md)). Run them from a clean commit.

- **`maven.sh`**: Kotlin's packages from Google's mirror of Maven Central, each held to the SHA-256 of Maven Central's own
  file (`maven-files.tsv`) before Gradle sees it. Maven Central limits how much one address may ask, and many sessions share
  one. Half a minute, once a machine. `--off` takes it away. kai allowed this mirror, and no other, on 23 December 2026.
- **`backup.sh`**: a backup made by the Rust app, restored by Kotlin's own `BackupCenter` and held to what went in. No Android SDK.
- **`neue-tests.sh`**: Kotlin's own tests of `:neue` on the desktop, one class or `--all`, with no Android SDK. It refuses where
  one would be picked up: its licence is kai's to accept, so only CI builds and lints for Android.
- **`../rust/page_shots.py <page> --out <folder>`**: a page's reference pictures, drawn by Kotlin's studio with made-up cards,
  no network and no Android SDK.
- **`gate.sh`**: every check at the commit checked out here, Kotlin's answers included. Forty to sixty minutes.
- **`ulp.sh [lanes]`**: the parity lanes on another system's maths library. A lane that differs holds the last digit of `ln`,
  `exp`, `pow` or their kind, which is each system's own. Five minutes for all, seconds for one.
- **`beside.sh <ref> <kotlin dir> <rust dir> <Name:name>...`**: a Kotlin file and its port, without comments, to read together.
- **`manifest-union.py`**: `fixtures/parity/manifest.json` in conflict during a merge: the lanes of both sides. Then Kotlin
  writes the answers again.

A merge that touches `app/` or `fixtures/parity` ends with Kotlin writing its answers:

```
cd app && NEUE_PARITY_WRITE=1 ./gradlew -Pmastertool.android=false :core:jvmTest --tests '*ParityFixturesTest' --rerun
```

It takes about ten minutes. After it, each new lane's floor in `rust/crates/neue-lanes/src/lib.rs` is set to the number of
cases the manifest gives.

## The real program through its real window

`window-walk.py` holds the built preview in a window of its own on Linux (Xvfb, openbox), presses real buttons and keys at it and reads
it as a screen reader does: first start, a deck by mouse and by keys, dragged, undone, saved, exported through the system's dialog, a
`.ydk` let fall on it, the clipboard, a Russian keyboard, a dead key, the focus lost in a drag, the whole screen, zen, a duel, Settings,
other sizes, closed and opened again, and Korean by an input method. A failing step leaves a picture and what the window showed.

```
cd rust && cargo build -p neue-app -p neue-host --bin neue-preview --example seeded && cd ..
/usr/bin/python3 tools/rewrite/window-walk.py --out /tmp/walk [--only by-keys,zen]
```

`window-walk.ps1` is part of the same on Windows. `window-walk.yml` runs both on CI once it is moved to `.github/workflows/`.
**Not there:** a Mac and a second monitor; and the scale changed while the window is open, which was tried through the desktop's
settings (`xsettingsd`) and never reached the window under Xvfb. The Windows walk has not been run yet: there was no Windows here.

`ten-minutes.py` holds the same window over an account with something in it (14,000 made-up cards with their pictures, 300 decks, a
guide, a playbook, a duel played), does what a person does in ten minutes, and says how long each press took until the frame that
answers it was handed to the window: by page, the middle, the one 19 in 20 are under and the worst, then the twenty slowest with where
the time went (*done* the press, *laid* the page, *painted* it). `NEUE_PREVIEW_TIMES=<file>` is what writes them, a line a press; how
long a press waited for the window before it is not in them. Both programs are started with no network at all.

```
cd rust && cargo build --release -p neue-app -p neue-host --bin neue-preview --example seeded && cd ..
PROFILE=release /usr/bin/python3 tools/rewrite/ten-minutes.py --out /tmp/ten [--screen 3840x2160] [--rounds 3]
```

`long-use.py` does the same thing two hundred times in that window (a page, a dialog, a pane, another deck, zen, a whole book), with a
new start for each, and says what every ten rounds left behind: memory, threads and open files.
