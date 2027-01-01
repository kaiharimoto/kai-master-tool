# The Rust app's release

What the workflow that publishes the Rust app has to do, and [the workflow itself](../../.github/workflows/rust-release.yml). It is
started by hand alone, and without `publish` it ends before anything is released. It has run once so, on 30 December, and published nothing
([what it showed](#what-was-tried-and-what-was-not)).

**One run makes both releases**: `neue-v<version>` with the four desktop packages, always a pre-release, and `v<version>` with the APK, which
is what `/releases/latest` names. Kotlin has a workflow for each. Here one version number stands on both tracks, and a desk and a tablet that
sync should not get theirs days apart.

## Step by step

| | Step | Why, and what stops it |
| --- | --- | --- |
| 1 | **The version** is three numbers, the last two under 100, above the newest tag on both tracks | The APK's code is worked out from it, and Windows takes nothing that is not higher. A number once published is spent |
| 2 | **To publish: from `main`, with `docs/releases/<version>.md`, and as the app** | It refuses while the program still calls itself the preview or looks for the preview's updates |
| 2b | **To publish: `commit` is named, `main` is it, and every test passed on it** (`tools/release/passed.py`): whole green runs of `rust.yml`, `rust-android.yml`, `rust-switch-trial.yml` and this workflow without `publish`. Asked first, and again before step 10 | A run of another commit unless only documents changed since, a stopped one, a job or a test skipped, and a test that failed once and was started again until it passed. A download that a package host refused is no such failure, where the log shows it. What has to have passed is `tools/release/must-pass.json` |
| 2a | **Before the run, by hand: the newest Kotlin release's stores**, `tools/release/kotlin-stores.sh <its tag> <an empty folder>`, on the commit that is to ship | That release writes one of every store, this app changes each, and it reads them back. It stops where something is lost, or where a key is stored that this app does not know and would not save over |
| 3 | **The Lounge's page** is built once, in WebAssembly, and handed to the four desktop builds | `NEUE_LOUNGE_PAGE` names its folder, and the page goes inside the program |
| 4 | **The program**, on each of four systems, with `NEUE_VERSION` and Google's registration | Without `NEUE_VERSION` it calls itself 0.0.0, and the old app's updater puts it back. The build stops if there is no registration |
| 5 | **FFmpeg** for that system (`rust/packaging/ffmpeg.sh`): its jar from Maven Central, held to its SHA-256, the programs and libraries taken out without the bridges to Java, and both programs run | Another sum, another version, or one built with GPL parts |
| 6 | **The package**, by `rust/packaging/app/`'s scripts | One file, under the name the installed updaters look for |
| 7 | **The APK**, under the app's id, its code and certificate checked | Android refuses anything else over the installed app |
| 8 | **Each package started on a machine that did not build it** (`tools/release/start.sh`): Ubuntu 22.04 and 24.04, Windows, both Macs, an Android emulator | It has to stay open. On a desk it must also keep a library, and write this version in its log. On Linux it is then opened in a network of its own (`tools/release/network-watch.py`), and may ask for nothing before a yes but [what people are told of](privacy.md#what-the-app-asks-for-by-itself) |
| 9 | **The five files by name, and their sums**, written on the run's page | |
| 10 | **Both releases as drafts**, which no app sees, each with its own words (`tools/release/notes.sh`: `docs/releases/<version>.md` first, how to install it last), and GitHub's own sum of each file held against the ones from step 9 | The updater checks a download by GitHub's `digest`, so no file of sums is needed beside it |
| 11 | **Published**: the desk's first, then the APK's | If the second fails, tablets are only not offered it yet |
| 12 | **Read back** as the installed apps read them | The latest is the APK's, and the desk's is a pre-release with four files |

**Without `publish`, which is off unless it is ticked, steps 3 to 9 run and it ends there.** Steps 10 to 12 are a job of their own, the only one that may write
to the repository, and it does not begin. A version tried so is not spent. Only the step that builds the program is given Google's registration.

## Trying it

    gh workflow run rust-release.yml --ref <branch> -f version=1.90.0

The version has to be above both tracks' newest. The
five files are the run's artifacts for thirty days, the APK among them signed as the app is: it goes over an installed Neue, so nobody should install it from
there but kai, on the days [the switch's week](kais-week.md) names.

## What stands before it

Joined by 24 December: the Lounge's page, Google's registration read by the build, R8's own changes behind the feature `switched`, and the
licences, which `rust.yml` holds. With `publish` the first job refuses where one of them is missing. What is left is kai's:

- [ ] **The new Android key**, once kai has [made it](android-key.md) and its print is here. [rust-release-sign.patch](rust-release-sign.patch) puts a job `sign`
      between the APK's build and its start. It is written and waits. **It goes in together with the Kotlin app's** ([release-yml.patch](release-yml.patch)), in one
      commit, whichever app is released first: `tools/android/take-new-key.sh <kai's print>`. A test (`packaging.rs`) fails where one is in and the other is not.

      On `main` the job waits for kai's Approve, after the desk's packages have started. It alone opens the key, runs only this repository's scripts and pinned
      actions, and may write nowhere. `publish` refuses an APK without both keys, and the first job refuses a print that is not filled in. A trial from
      another branch gets no key and starts the APK as built; such an APK does not go over one that has the new key. Rehearsed whole on
      25 December ([what it showed](android-key.md#what-the-rehearsal-showed)); the job in the workflow itself, with kai's Approve, runs for the first time with kai's key.
- [ ] **Signing on the Mac**, if kai pays for it ([signing](SIGNING.md)): `release-neue.yml`'s three steps, before the package is made.

## What was tried, and what was not

- `ffmpeg.sh`, here, for Linux: fetched, held to its sum, run. A jar with another sum is refused and leaves nothing. The Linux, Windows and Apple silicon sums
  were taken from Maven Central on 24 December and agree with the ones R7.7d wrote down. Maven Central gives out only a few such files in a quarter of an
  hour. A run whose four systems ask at once may meet that limit; the script waits and asks again five times.
- **The whole of it without `publish`**, on 30 December (run 52692013604, `66be837a5`, as 1.90.0). All five packages were made, and each opened on a machine that did not make it: Linux with
  the network watched, Windows, both Macs, and Android. FFmpeg's sum for the Intel Mac was right. It ended red all the same: on both Macs a test asked GitHub's slow machine to keep the pace of a camera. The test takes
  its measure again since (`7ac7f2580`), and the run was asked for again.
- **Whole and green on 31 December** (run 52941355315, `fc173d07f9`, as 1.90.2), step 9 with it: the five files and their sums. GitHub keeps them until 30 January 2027.
- **And again on 1 January** (run 53069356885, `b670a5dabc`, as 1.90.3): all thirteen jobs at the first try. **These are the files of kai's week.** GitHub keeps them until 31 January 2027.
- **With `publish` on, for a commit that had to be refused** (run 52971501588, the same day): it ended at its first job, which said that `main` is another commit and that not every test was over, and nothing was published. **Steps 10 to 12, which publish, have never run.** The *Start* jobs began all the same and fell for want of a package: a waste of machines, no danger, and to be mended with the workflow's next change.
- `start.sh linux`, here, with a real package: it passes, and refuses the same package under another version.
- `network-watch.py`, here: it passes on the Rust app and on Kotlin 1.3.7, and refuses Kotlin 1.3.6.
  `network-watch-try.py` puts one fault at a time into a made-up app, thirty-five of them, and each has to be refused for its own reason. Run it after a change of the watch.
  One thing can make it red by chance: a line opened and then dropped by a reset before anything was asked ("ConnectionResetError") is refused, since a program
  that distrusts the made-up certificate looks the same. The log names the host: if it is one of the four, run the step again.
- Steps 4 to 7 are the switch trial's own, FFmpeg in every desktop package with them. Run 51663019711 passed on all five systems on 24 December, at `b44d8b3ed`.

## Going back

A release is never taken away once somebody may have it. A bad one is followed by the Kotlin app under the next number, on both tracks
([the way back](../rust/R8.md#the-way-back)). `release-neue.yml` and `release.yml` stay for that, and `release-neue.yml` shares this one's
place in the queue, so the two never run at once.
