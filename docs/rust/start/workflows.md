# The workflows, the day after

> What `.github/workflows/` is once the Kotlin app is out of the tree. `tools/rewrite/after-the-switch.sh` puts all of it in place, and this page
> says why. On the joined tree `switched.sh` has run and this has not: `rust.yml` stands as below, and what *goes* is still there. Linted with actionlint, and read; **nothing was dispatched**.

## What goes, and what has to guard its part afterwards

The third column is the one to read. "Owed" is not there yet. Tried on 25 December on a copy, by both scripts one after the other: every file that a
workflow left names is there. **None of these workflows was run in that state.**

| Goes | What it guarded | Held afterwards by |
| --- | --- | --- |
| `build-app.yml`, core tests | Every rule of the core | `rust.yml`: `neue-core`'s tests, every kept answer, the wrong ports |
| …, browser | The Lounge played by friends in Chromium | `rust.yml`, `lounge` |
| | The guide's page in a real browser: its labels, its art on a phone, its bookmark after a reload (`tools/harness/guide.cjs`) | `guide-walk.yml`: pages the Rust app writes, in Chromium, Firefox and WebKit. A push that touches the reader or the report starts it |
| …, Android | The debug APK builds | `rust-android.yml` |
| …, Neue | The pages' tests, the Linux package | `rust.yml`; `rust-switch-trial.yml` at a change of the packaging |
| | A minimised window draws nothing, on a real screen | `rust-window-walk.yml`, step `left-alone`: a real window minimised with the frame meter on, which asks for every frame, and a whole minute of the app's log with none; and none with nobody there. Tried on Linux; **its Windows half has not run yet**. `rust.yml` holds the rule with no window (`neue-host --test rest`) |
| …, Mapper trainer | The trainer's Python, and one whole round | **`rust.yml`, `mapper-trainer`, added by the script.** `neue-prior --test whole` passes by not running where no Python is named, and no Rust workflow names one today |
| …, Studio shots | A page moved, seen before it ships | The picture tests, which fail, and the new pictures in the commit, which are looked at |
| | A page's cost in time and memory (`tools/budgets.json`) | `rust/budgets.json` with `slow.sh`, which `rust.yml` runs at every push: a slow computer, and a frame of kai's own window (`kaisMs`) |
| …, Windows scripts | An update's scripts, run on a real Windows with no console | **`rust.yml`, `windows-scripts`, added by the script**, from `cargo xtask update-scripts`. They are the Kotlin app's, letter for letter (compared on 24 December) |
| …, kai's configurations | The app as kai leaves it, held to a budget | `rust.yml`: `neue-host --test as_left` puts the app in each state of `docs/harness/CONFIGS.md` (left idle, the pointer on a card or gone from one, behind another window, minimised, overnight, each with Ai at work too) and asks for no frame. Memory over hours is `rust-soak.yml`'s. What a frame costs at kai's size is `slow.sh`'s (`kaisMs`), at every push |
| `android-smoke.yml` | A crash only Android has | `rust-android.yml`'s walk. It runs on `claude/**` alone: work reaches `main` from there |
| `memory-soak.yml` | Memory over hours on Windows | `rust-soak.yml`: a night of five hours, which is started by hand. **Somebody has to**, before a release that changes drawing. `rust-android-day.yml` is a phone's long day, `rust-lounge-evening.yml` the Lounge's, both by hand too |
| `class-archive.yml` | Java's start | Nothing: there is no Java |
| `shots.yml` | The README's pictures | `rust.yml` draws all six at every push, of made-up cards alone, and fails on an empty page or one the README does not show (`neue-pages --test readme_shots`). [Writing them](#the-readmes-pictures) is by hand |
| `release-neue.yml`, `release.yml` | The version rises, the names, the certificate, both tracks | `rust-release.yml`, and more: it starts each package on another machine |
| `android-key-rehearsal.yml`, `android-release-rehearsal.yml` | The signing key's change, tried with a key made for it | What Android does with a changed key was tried and does not turn on whose APK it is ([what it showed](../../release/android-key.md#what-the-rehearsal-showed)); the signing and the rehearsal's scripts stay in `tools/android/`. **If the key has not changed by then**: `rust-release.yml` signs with the old key alone, and [its patch](../../release/rust-release-sign.patch) waits for the new one's print. `rust-android-sign-rehearsal.yml` tries that patch's script and goes once the patch is in |
| `switch-scripts.yml` | The two scripts that make this change, tried on a copy | Nothing: they have been run |
| `rust-week-boxes.yml` | The boxes of the page kai follows in the week of the switch, run on Windows as they stand there | Nothing: that week is over. It stays until then, for the way back is in the page |
| `rust.yml`'s Kotlin jobs | The port is Kotlin at this commit; databases read both ways; whole ladders and maps | Nothing to compare with. Old data is held by `fixtures/old`, `fixtures/backups` and the trial below. The engine's trace and the ladder's games are kept in `fixtures/whole/`, and `rust.yml`'s `rust` plays the trace again on every system (`trace-gate`); the ladder's are kept and played no more, since the referee's mends: Kotlin's last run writes them (`tools/rewrite/whole-games.sh`), and `switched.sh` stops until they are there. The Mapper's whole maps, 500 hands a deck, are kept beside them and mapped again by a job of their own (`mapper`, `mapper-gate`), some ten minutes |
| …, random inputs | The readers of other people's words, on words nobody thought of | `neue-lanes --test hurt`, on the lanes' own kept inputs. A few of every lane with the other tests, a new lane from the day it is one: no panic, and a time and a size for each. Every reader that also writes reads its own words again as the same thing, and keeps the unknown fields it kept (`hurt/again.rs`; a new one fails until it has a line there). The script puts the long share in `rust.yml`: `NEUE_HURT_SEED=${{ github.run_number }} NEUE_HURT_CASES=10000 cargo test --release -p neue-lanes --test hurt -- --ignored for_long --nocapture` (some four minutes once built). What it finds it says with the seed that finds it again |

### The README's pictures

In `rust/`, on Linux, since the pictures' text is Linux's:

```
NEUE_SHOTS_OUT="$PWD/../docs/shots" cargo test -p neue-pages --test readme_shots
```

It writes the six of `docs/shots/`, 1,600 by 900, in the states `shots.yml` drew them in. Any session can run it in its container and commit the result
on its branch, and so can kai on a Linux machine; look at them first. They are of the tests' made-up cards, so they show flat patterns where the ones
of today show card art. **The six there now are still Kotlin's**, of real cards: they are replaced when kai says so.

## What stays

| Workflow | Changed how |
| --- | --- |
| `rust.yml` | Below |
| `rust-android.yml`, `pages.yml`, `android-key-check.yml` | Not |
| `rust-release.yml` | Its check of what is stored |
| **`rust-switch-trial.yml`** | **It stays as long as anybody may still have the Kotlin app.** Nothing else puts the newest app over an installed one. It takes the last `1.x` release from GitHub, and the scripts from the core. One Rust release put over the one before is `rust-update-walk.yml`'s |
| `guide-walk.yml`, `rust-soak.yml`, `rust-android-day.yml`, `rust-lounge-evening.yml`, `rust-window-walk.yml`, `rust-operator-walk.yml`, `rust-update-walk.yml` | Only `guide-walk.yml`, which loses Kotlin's pages; the walks' tools move to `tools/walk/` |
| `rust-day-six.yml` | It goes with the week: it walks the page of day 6, which nobody has after it. What it proves of the switch is `rust-switch-trial.yml`'s |
| `update-by-itself.yml` | Not. A released app updates itself to the newest by its own updater, on each system. By hand after every release, with the one before it |
| `windows-letters.yml` | It takes the Kotlin app's last installer from GitHub, and the update's scripts from the core |
| `rust-power-cut.yml` | On the folder Kotlin wrote last, which is kept (`fixtures/whole/home.tar.gz`), and without Kotlin's reading of the disks. The cut inside a batch is the Rust app's alone |
| `rust-ear.yml` (the program read by Orca, NVDA and VoiceOver), `rust-phone-duel.yml` (a whole duel by finger on emulators, and by mouse) | The three `ref` lines of the first go, as its head says. By hand, and as their own files change |

## `rust.yml`

Without the jobs `kotlin`, `exchange` and `specimen`, and without the fresh copy the others waited for, so Linux, Windows and both Macs begin at
once. `mapper` stays, on the maps that are kept. `app/**` leaves its paths. The wrong ports still run, at every push.

**Whole games**, on Linux at every push: the kept ones played again (`trace-gate`, `mapper-gate`; `ladder-gate` is asked no more since the referee's mends changed how the players play), and 400 duels between the app's own
players with 1,000 tables played by hand (`duel-gate --to 400`, `duel-gate --hands`), each held to its print and the duels to the game's rules. Those two
are the job `duels`, which stays as it is: the prints are kept in `fixtures/duel-evening/`, and no Kotlin runs for them.
The other 600 are asked by hand before a release that changes the engine: `duel-gate` with nothing after it.

**What `cargo xtask parity` proves then**: that the app answers as it did when the answers were last written on purpose, on every system, optimised
and not, and that the comparison notices a changed answer. It no longer proves that an answer is right: that was Kotlin's to say. So whoever writes
an answer anew has to have read it.

**What is stored** was held by `cargo xtask stored --against`, whose file Kotlin wrote. `cargo xtask kept <tag>` takes its place, there and in
the release:
it reads the declarations at the last release's tag and here, and refuses a field, a class or a choice that is gone, another type, another
default, and a new field without one. Tried on `neue-v1.3.5` and `v1.5.11`.

## The two roads a release takes

One run of `rust-release.yml` makes both, under one number ([how](../../release/rust-release.md)).

| | For a desk | For Android |
| --- | --- | --- |
| Tag | `neue-v<version>` | `v<version>` |
| Kind | **Always a pre-release** | **Never one**, and marked the latest |
| Files | One `.msi`, `-arm64.dmg`, `-x64.dmg`, one `.deb` | One `.apk`, and no other |
| How an app finds it | It reads the newest 30 releases of the repository and takes the highest `neue-v` | It asks `/releases/latest`, and gives up on a pre-release or one with no `.apk` |

**The Kotlin app is still out there and cannot be changed.** Every version it was ever released in reads the above, so:

- `/releases/latest` is an APK's, always. A desk release marked latest stops every phone and tablet from updating.
- A tag of another shape never carries a number an old app could read as its own.
- A file is found by its ending. A second `.apk`, `.msi` or `.deb` in a release may be the one an old app takes.
- GitHub's own sum of each file is what it is checked by.
- The desk's newest stays among the repository's newest 30.
- **No later version may ask more of a device than 2.0.0 does**: macOS 11, 64-bit, Android 8. The last Kotlin app holds back from a Mac or an Android
  that is less, and from nothing else. Held by `cargo test -p xtask`.
- The last `1.x` release of each track is never deleted. The way back, and this trial, fetch it by its tag.
- The upgrade code, the bundle's id, the package's name, the APK's id and its key stay ([the
  table](../../areas/release.md)).

`rust-release.yml` holds the tags, the kinds, the five files by name, the certificate and the sums, and reads both back as an app does.

## `CLAUDE.md`

[The start page](../../../CLAUDE.md) takes its place whole. These are its sentences that stop being true, for whoever still has the old one in mind.

| It says | From then on |
| --- | --- |
| The Kotlin tree remains the reference for compatibility and the shipping app | The Rust app is the app. What is compatible is what the kept answers, `fixtures/old` and `fixtures/backups` say |
| Kotlin Multiplatform + Compose Multiplatform; `app/core`, `app/table`, `app/builder`, `app/neue`, `app/androidApp`, `app/studio` | Rust and Skia; the crates of `rust/` |
| All logic goes in `:core` with commonTest tests | In `neue-core`, with a test there |
| Everything else needs Google Maven and an Android SDK | Only the APK does |
| A change to a table or a stored document moves the fixtures, written with `NEUE_PARITY_WRITE=1 ./gradlew …` | `cargo xtask parity --write --lane …` |
| Seeing Neue without a window: `tools/shoot.sh` | The picture tests and `NEUE_SHOTS_OUT` |
| Wait for `build-app.yml` to go green on every job; read the `studio` job's summary; `android-smoke.yml` must be green | `rust.yml` and `rust-android.yml` |
| Two tracks, and a change ships on whichever it reaches: `release-neue.yml`, `release.yml` | One run, `rust-release.yml`, both tracks, one number |
| `versionCode` is derived in `release.yml` | In the APK's `build.gradle.kts`, by the same rule |
| SQLDelight derives the schema's version from the `.sqm` files; `MigrationTest` | `neue-store/src/schema.rs`; its tests |
| The committed key is `androidApp/keystore/kai-master-tool.jks` | `rust/crates/neue-android/apk/keystore/` |
| `windows.upgradeUuid` in `app/neue/build.gradle.kts` | `rust/packaging/app/windows/neue.wxs` |
| `NeueUiLawTest`, `AiToolsTest`, `SyncTest`, `OldDataTest`, `ArchitectureLawTest` and the other laws by name | The table of laws on the start page |
| Android's regex is ICU; a scope is `Background.scope`; never `return@` out of an inline lambda | Not true of Rust. A thread is `work::Work` |
| Ask with `--page=…` flags; `:neue:run` | `cargo run -p neue-app` |

### What would be lost with it

The start page says how to work here, not what each feature is. So these go out of sight on that day:

1. **What kai decided, that no test holds.** Written out now, in [decisions](../../areas/decisions.md), so that it is not lost.
2. **How each feature came to be and what it does in detail**, a page of `CLAUDE.md` each. All of it is in `docs/NEUE.md`, `docs/HISTORY.md` and
   `docs/phases/`, which stay.
3. **Where a holder's code lives** in Kotlin. The area pages say it of Rust.
4. **The measures for speed** ("Keeping it fast"): Compose's and the JVM's, but for two that the laws hold: at rest nothing is drawn, and motion
rests.

`switched.sh` keeps today's file as `docs/classic/CLAUDE-kotlin.md` all the same: it is the only place where all of it stands together.
