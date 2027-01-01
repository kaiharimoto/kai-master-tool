# Tools for the Rust rewrite

For the sessions that port, review and merge ([the fleet](../../docs/harness/FLEET.md)). Run them from a clean commit.

- **`maven.sh`**: Kotlin's packages from Google's mirror of Maven Central, each held to the SHA-256 of Maven Central's own
  file (`maven-files.tsv`) before Gradle sees it. Maven Central limits how much one address may ask, and many sessions share
  one. Half a minute, once a machine. `--off` takes it away. kai allowed this mirror, and no other, on 23 December 2026.
- **`backup.sh`**: a backup made by the Rust app, restored by Kotlin's own `BackupCenter` and held to what went in. No Android SDK.
- **`power-cut.sh <empty folder> [plain | hot | wal | a folder stores.sh --home wrote]`**: every disk a power cut could leave in the move of a person's
  data and the way back, and a disk that fills, each started again. Linux, root, `strace`. Ten seconds; two minutes on Kotlin's folder. Kotlin
  reads the same disks with `NEUE_CUT_KOTLIN=<folder>/first:<folder>/back neue-tests.sh '*PowerCutTest'`.
- **`neue-tests.sh`**: Kotlin's own tests of `:neue` on the desktop, one class or `--all`, with no Android SDK. It refuses where
  one would be picked up: its licence is kai's to accept, so only CI builds and lints for Android.
- **`../rust/page_shots.py <page> --out <folder>`**: a page's reference pictures, drawn by Kotlin's studio with made-up cards,
  no network and no Android SDK.
- **`operator-walk.sh`**: Claude at your desk, walked as a client walks it in both apps as they really run, and their answers side by
  side: every tool, the door through a pretend tunnel, a turn with Ai, a crew and a restart. A minute and a half once both are built. Run it after a change to the operator, to a tool of Ai's or to what a page can press.
  On Windows and the Macs it is `rust-operator-walk.yml`, the Rust app alone, which nothing starts but a dispatch.
- **`pair-duel.py`**: the two apps at one table for two, each in a program of its own, over a real socket with the pair code: a duel
  with everything in it (the roll, a chain, a phase asked for, a take-back, the line cut, words nobody knows), then random ones, with
  each app as the host. After every step both show one table and one log, and nothing hidden from the guest is in what is sent.
  `--kotlin DIR` is a tree of Kotlin's (`git worktree add <dir> neue-v1.3.6`), `--before DIR` an older commit of the Rust app's, and
  `--newer looks look deck` the words either is too old to know; with neither both ends are the Rust app. First a match of three (`--only -1`): siding, a deck nobody brought, the line cut, an
  end taken back, a side that leaves; with an end of before (`--newer next played side match game` for 1.3.9 and for the week's commit) the next game as an app of
  before has it. `--wrong leak` (`number`, `life`, `words`, `drop`, `siding`) spoils what the host sends, and every duel must then be
  at fault. Twelve minutes for ten duels each way, once both are built. No Android SDK.
- **`long-ago.py <empty folder>`**: replays, combos, rulings, results, puzzles and a duel left in play as seven releases since 1.0.76
  wrote them, each by its own code, opened by this tree's Kotlin and Rust and compared at every step; the page then opens them all from
  its folder. What the release itself made of them is told beside it. An hour of a small computer, no Android SDK, `maven.sh` first.
- **`there-and-back.py <empty folder> --week <an older commit's folder>`**: the duels, replays, combos, rulings, results and puzzles of Kotlin's
  1.3.9 gone on with by the older Rust app, this one, the older again, Kotlin and this one, each in turn opening all that the last left,
  playing every duel on, working on every replay and adding to every list; after each, all three read everything and are compared at every
  step. Two hours for forty duels on a small computer, no Android SDK, `maven.sh` first.
- **`window-duel.py`**: a whole duel by mouse in the real window on Linux, the program held to half of two cores, and what each press
  took to be seen; the same duel by finger on an emulator is `rust/crates/neue-android/duel.py` (`--here` tries it on this computer).
  Two minutes once both are built. `rust-phone-duel.yml` plays both, as these files change or by hand.
- **`operator-night.py`**: twelve hours of Claude at your desk in twelve minutes, the Rust app's clock and waits hurried
  (`walk_clock.c`): crews and a Heavy Swarm campaign on a pretend model, clients that stop answering, a tunnel that ends, a restart
  and an end by force, and what the app held every half hour. Under `xvfb-run`, as `operator-walk.sh` calls the walk.
- **`week-boxes.ps1`**: the grey boxes of kai's page (`docs/release/kais-week.md`), taken out of it as they stand and run on Windows by
  somebody with a space and an accent in their name, on made-up data and a trial's files. `rust-week-boxes.yml`, which nothing starts but a
  dispatch. A box that is new or changed says there what it is to print.
- **`webdav-servers.sh [<a command>]`**: four real WebDAV servers on this computer alone (wsgidav, rclone, Apache's mod_dav, SabreDAV, which
  Nextcloud and ownCloud answer with), at pinned versions, for whoever changes the sync's store. With
  `cargo test --manifest-path rust/Cargo.toml -p neue-net --test webdav_servers -- --ignored` as its command, Rust's store is tried on each. Linux
  and root; its head says what to install.
- **`year.py <home> <out>`**: a made-up data folder the size of a year's use, from what `stores.sh --home` wrote.
- **`hands.py`**: either app started and used through its window on one slow core, and how long each step took
  ([the numbers](../../docs/release/SLOW.md)). `made-up-model.py` is what Ai talks to there.
- **`gate.sh`**: every check at the commit checked out here, Kotlin's answers included. Forty to sixty minutes.
- **`ulp.sh [lanes]`**: the parity lanes on another system's maths library. A lane that differs holds the last digit of `ln`,
  `exp`, `pow` or their kind, which is each system's own. Five minutes for all, seconds for one.
- **`beside.sh <ref> <kotlin dir> <rust dir> <Name:name>...`**: a Kotlin file and its port, without comments, to read together.
- **`unnamed.py`**: every function, member and value of the Kotlin app that no Rust file names, but those
  [the list](../../docs/rust/start/unnamed.txt) says the reason of. It fails for one the list lacks, and for a line whose name Rust
  has by now. `--count` says how many, `--all <part>` prints them with their reasons.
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
cd rust && cargo build -p neue-host --example seeded && cargo build -p neue-app --bin neue-preview && cd ..
/usr/bin/python3 tools/rewrite/window-walk.py --out /tmp/walk [--only by-keys,zen]
```

`window-walk.ps1` is part of the same on Windows. `.github/workflows/rust-window-walk.yml` runs both on CI.
**Not there:** a Mac and a second monitor; and the scale changed while the window is open, which was tried through the desktop's
settings (`xsettingsd`) and never reached the window under Xvfb. The Windows walk has not been run yet: there was no Windows here.

`ten-minutes.py` holds the same window over an account with something in it (14,000 made-up cards with their pictures, 300 decks, a
guide, a playbook, a duel played), does what a person does in ten minutes, and says how long each press took until the frame that
answers it was handed to the window: by page, the middle, the one 19 in 20 are under and the worst, then the twenty slowest with where
the time went (*done* the press, *laid* the page, *painted* it). `NEUE_PREVIEW_TIMES=<file>` is what writes them, a line a press; how
long a press waited for the window before it is not in them. Both programs are started with no network at all.

```
cd rust && cargo build --release -p neue-host --example seeded && cargo build --release -p neue-app --bin neue-preview && cd ..
PROFILE=release /usr/bin/python3 tools/rewrite/ten-minutes.py --out /tmp/ten [--screen 3840x2160] [--rounds 3]
```

`long-use.py` does the same thing two hundred times in that window (a page, a dialog, a pane, another deck, zen, a whole book), with a
new start for each, and says what every ten rounds left behind: memory, threads and open files.
