# The Rust app's release

What the workflow that publishes the Rust app has to do, and [the workflow itself, as a draft](rust-release.yml). The draft lies here
and not in `.github/`, so nothing can start it. The lead puts it there when R8 begins ([the switch](../rust/R8.md)). It has never run.

**One run makes both releases**: `neue-v<version>` with the four desktop packages, always a pre-release, and `v<version>` with the APK, which
is what `/releases/latest` names. Kotlin has a workflow for each. Here one version number stands on both tracks, and a desk and a tablet that
sync should not get theirs days apart.

## Step by step

| | Step | Why, and what stops it |
| --- | --- | --- |
| 1 | **The version** is three numbers, the last two under 100, above the newest tag on both tracks | The APK's code is worked out from it, and Windows takes nothing that is not higher. A number once published is spent |
| 2 | **To publish: from `main`, with `docs/releases/<version>.md`, and as the app** | It refuses while the program still calls itself the preview or looks for the preview's updates |
| 3 | **The Lounge's page** is built once, in WebAssembly, and handed to the four desktop builds | `NEUE_LOUNGE_PAGE` names its folder, and the page goes inside the program |
| 4 | **The program**, on each of four systems, with `NEUE_VERSION` and Google's registration | Without `NEUE_VERSION` it calls itself 0.0.0, and the old app's updater puts it back. The build stops if there is no registration |
| 5 | **FFmpeg's jar** for that system from Maven Central, held to its SHA-256; its program and libraries taken out, without the bridges to Java | It is asked for its licence, which has to be the LGPL |
| 6 | **The package**, by `rust/packaging/app/`'s scripts | One file, under the name the installed updaters look for |
| 7 | **The APK**, under the app's id, its code and certificate checked | Android refuses anything else over the installed app |
| 8 | **Each package started on a machine that did not build it** (`tools/release/start.sh`): Ubuntu 22.04 and 24.04, Windows, both Macs, an Android emulator | It has to stay open. On a desk it must also keep a library, and write this version in its log |
| 9 | **The five files by name, and their sums**, written on the run's page | |
| 10 | **Both releases as drafts**, which no app sees, and GitHub's own sum of each file held against the ones from step 9 | The updater checks a download by GitHub's `digest`, so no file of sums is needed beside it |
| 11 | **Published**: the desk's first, then the APK's | If the second fails, tablets are only not offered it yet |
| 12 | **Read back** as the installed apps read them | The latest is the APK's, and the desk's is a pre-release with four files |

Without `publish`, steps 3 to 9 run and nothing leaves the run: a dry run. Only the last job may write to the repository, and only the step that
builds the program is given Google's registration.

## What has to be joined first

Each of these is on another branch or not written. The draft marks the places with JOIN or R8.

- [ ] **The Lounge** (`tools/lounge/page.sh`, `neue-guest`; on `hunt/duel` today).
- [ ] **Google's registration read by the build**: `neue_net::sign_in::registration`, on `rust-work/r67b-apps`.
- [ ] **FFmpeg in the app** (R7.7d, `rust-work/r712`). With it, `rust/packaging/app/`'s three scripts have to take its folder and its notices as well:
      `ffmpeg\` beside the program on Windows, `Contents/Resources/ffmpeg/` on a Mac (sealed before the bundle is), and
      `/opt/neue-master-tool/bin/ffmpeg/` on Linux, where the app looks, with `libpulse0`, `libudev1` and `libxcb-shm0` asked for.
      Windows Installer wants a registry key for every component of a one-user package, so its files go in one component with one key.
- [ ] **R8's own changes**: the name in the window's title and the log, the update track (`Track::NEUE`), the data folder, the signed-in address
      (`neuemastertool`), and the APK's updater ([updates](UPDATES.md)).
- [ ] **The new Android key**, if kai takes it. The `sign` job of [release-yml.patch](release-yml.patch) then stands between building the APK and starting it,
      as it is there, with kai's Approve. The check in step 7 changes to that job's own.
- [ ] **Signing on the Mac**, if kai pays for it ([signing](SIGNING.md)): `release-neue.yml`'s three steps, before the package is made.
- [ ] **The licences** of what is inside. `THIRD-PARTY.txt` is in the packages now. `cargo xtask notices --check` has to pass on the joined tree.

`release-rust-preview.yml` needs one line now: `NEUE_VERSION="$VERSION"` before its `cargo build`, or the preview calls itself 0.0.0.

## What was tried, and what was not

- FFmpeg's step, here, with the Linux jar: its program runs and names the LGPL. The Linux, Windows and Apple silicon sums were taken from Maven Central on
  24 December and agree with the ones R7.7d wrote down. **The Intel Mac's is not checked against Maven Central**, which refused to give more files that hour.
- `start.sh linux`, here, with a real package: it passes, and refuses the same package under another version. Its Windows, Mac and Android halves have not run.
- Steps 4, 6 and 7 are the switch trial's own, which passed on all five systems on 24 December.
- Nothing else of the draft has run. **Make a dry run of it first.** It needs the file on `main`, since GitHub starts by hand only what is there.

## Going back

A release is never taken away once somebody may have it. A bad one is followed by the Kotlin app under the next number, on both tracks
([the way back](../rust/R8.md#the-way-back)). `release-neue.yml` and `release.yml` stay for that, and `release-neue.yml` shares this one's
place in the queue, so the two never run at once.
