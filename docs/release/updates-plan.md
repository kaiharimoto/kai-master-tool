# The updates from 1.90.3 on, and back

For the lead, by `release-prep/installs`, 31 December 2026. Three steps: kai's 1.90.3 to 2.0.0, 2.0.0 to a build of the joined tree (`rust-work/r710a-sync`, read at `3903b9609f`), and back to 1.3.9.
How the release itself is made is [rust-release.md](rust-release.md), and the day is [its own page](../rust/start/README.md). This page says what each step does on each system, what holds it, and **what the lead starts**.

## What the lead starts, in order

| | When | Start | Takes | It must say |
| --- | --- | --- | --- | --- |
| 1 | kai has said "The week is done." | Nothing yet. A branch from **the week's commit itself** (the newest 1.90's that every device of kai's ran), with one commit more: `docs/releases/2.0.0.md`. **Not from the lead's line**: since that commit it has a changed walk, workflows and `must-pass.json`, and those are no documents. `passed.py` says no to it (asked at `700a83542a`) and would want all four runs again | Minutes | `python3 -I tools/release/passed.py <its id>`: yes by the runs of 31 December, since only documents changed. Then what is released is built from what kai ran |
| 1b | From 1.90.3's commit until 2.0.0 is out | **Nothing is pushed to `main`, the website neither.** `main` had moved on 31 December (`9d802c5e51`, the privacy page); 1.90.3's commit (`b670a5dabc`) has that in it, 1.90.2's has not. One push more, and 2.0.0's commit no longer goes on `main`; joined to it, `site/` would have changed, which is no document, and all four runs were to be made again | | `git merge-base --is-ancestor origin/main <2.0.0's id>` |
| 2 | kai's yes to the release | `git push origin <that id>:main` (`main` is behind it, so it goes forward), then `gh workflow run rust-release.yml --ref main -f version=2.0.0 -f commit=<that id> -f publish=true` | Some 3 h 30, the Intel Mac the longest | `neue-v2.0.0`, a pre-release with four files; `v2.0.0`, the latest, with the APK. **Its last three steps have never run** (10 to 12): both releases are drafts until all files are there and their sums agree, so a fall before 11 shows nobody anything. **Before the run or its last job is started again, its drafts are deleted**, or a second draft of the same name stands beside the first. If the desk's is out and the APK's is not: `gh release edit v2.0.0 --draft=false --latest`, and nothing else |
| 3 | At once after it, before kai is told | `update-by-itself.yml` with `from=1.3.9`, started on my branch and not on `main`, whose own copy of the walk presses without looking whose window it is | 30 min, an hour more if GitHub counts its asks | The released 1.3.9 finds 2.0.0, installs it by its own button and by `desk_update`, and the deck and the file are there: Windows and both Macs; on Linux the package. **This is the only try of the real download by the old app.** Red, and it is ours: nobody is told, and the way back is asked for (below) |
| 4 | The same day | The lead's line is joined to `main`'s history again | Minutes | `git log main` has it |
| 5a | Before the joined tree's last commit | `b94f936441` goes in, once Reviewer C has read it: the tree has the first start's quicker copy (`fd4ce3dd18`), and this is its lock. It goes in cleanly. Then `rust-soak.yml` with `first_start` on that tree | 25 min | How long that copy takes on a real Windows and Mac with 1,000, 6,000 and 20,000 files. With the old one it was 25 to 59 s and 4 s for 6,000. Whoever comes from 1.3.9 meets it |
| 5 | The joined tree has its readers' yes and its green runs | On its last commit, together: `rust.yml`, `rust-android.yml`, `rust-switch-trial.yml` with `version=2.1.0`, `rust-release.yml` with `version=2.1.0`, `rust-update-walk.yml` | A little over 4 h | The four, `passed.py`; the walk: one version over another on all five systems, with a download cut off, a broken installer, and the older one back |
| 6 | kai has seen what is new, and says yes | As 2, with 2.1.0 | 3 h 30 | As 2 |
| 7 | At once after it | `update-by-itself.yml` twice: `from=2.0.0`, then `from=1.3.9` | 30 min each | As 3. The walk was written for the Kotlin app's window; `from=2.0.0` is its first Rust one. If it stops at a word of the window and not at the update, that is the walk's fault: I mend it from its pictures |

Each version is above all that are published on both tracks, and is spent once it is out. 2.1.0 is a proposal: the joined tree is new features, no mend. 2.0.1 is kept free for the way back.

## 1.90.3 to 2.0.0 (kai's devices alone)

| System | What the person does | What happens | Held by |
| --- | --- | --- | --- |
| Windows | *Update*, *Install* | It closes, a script waits for it, installs, opens it again | The button: `rust-update-walk.yml` (52897765245, 52941358084). The app's own installer over an earlier one of itself: the switch trial's third version (52941352842) |
| Mac, both | The same | The app is replaced whole; the old one stands aside until the new one is there | The same walk |
| Linux | *Download*; the system's installer | The package goes over the old one | The same walk |
| Android | *Download*; Android asks once whether Neue may install apps | Closes, is replaced, opens | `update-on-android.py`, with the app's own APK, Android 14 and 16, phone and tablet |

- **Claude at the desk cannot do this one**: it wants the running version's own release as the way back, and 1.90.n was never published. It says so, and asks for the button. From 2.0.0 on it can.
- A backup, "Before 2.0.0 (from 1.90.3)", is made at the first start. The great copy of the folder is not made again, since no Kotlin app was there in between.
- If it fails on the PC: `neue-master-tool-1.90.3.msi` lies in `Neue week` until kai is told to delete it.

## 2.0.0 to a build of the joined tree (everybody)

**The installers are the same**: no file under `rust/packaging`, no name, id or key differs. **So are the library and the settings**: the schema stays 4, and settings, webs, Prep and decks gain no field (`neue-core/src/stored` and the kept answers `stored-*` are untouched).
What it stores anew:

| New | In 2.0.0, and in the old Neue |
| --- | --- |
| Files of their own under `ai/`: `goals`, `rules`, `questions`, `nights`, `remembered`, `better/skills` | Neither opens them. Both carry them in a sync and a backup, as they are. A deck deleted there leaves them behind |
| `ai/chapters/*`, `ai/better/device.json`: this device's own | **Neither knows that they are private**: see below |
| `ai/run/*`, `ai/swarm/*/day-stop.json`, `duel/net/current.json`, `lounge/rooms/*` | On the device alone. **An app older than it empties `ai/run/` of every name it does not know, as Ai first works in it**: after a way back and forward again, the goals set there have to be set again before a run takes them up, and the switch of *What is weak* is off. Nothing starts by itself through it. The duel of a table that was cut off cannot be gone on with there. The old Neue's backups take `duel/net/current.json` with them, as all of `duel/`: both hands of that duel are in it, in a backup of the person's own |
| A field more in a proposal (`beside`), a duel's record (`byHand`), a version of the search (`pairing`) and a guest of the Lounge (`at`, their last visit) | Read past. Lost where that app saves the file again; what rests on them is a note on a card, two counts and a date |

- **On Android there is no way back** from it either: only a higher number.
- Devices on 2.0.0 and on it may sync with each other. A phone still on 2.0.0 does not show what a newer desk asks for a yes or no on; that waits at the desk.
- **Its first start is quick**: from one Rust version to the next there is a backup and no copy of the folder.

## Back to 1.3.9

| System | From 1.90.n or 2.0.0 | From a build of the joined tree | Tried |
| --- | --- | --- | --- |
| Windows | Close Neue, run `neue-master-tool-1.3.9.msi` | The same | Every switch trial, there and back and there |
| Mac, both | Drag 1.3.9 over it | The same | The same |
| Linux | `sudo apt install --allow-downgrades ./neue-master-tool-1.3.9….deb` | The same | The same |
| Android | **No way.** The next number only: the Kotlin app as `v2.0.1` | The same, above whatever is out | The old APK over the new is refused, and nothing is lost (emulator) |

**First, always, on a device that syncs**: Device sync, *By itself*, *Off*, in the new app. Afterwards 1.3.9 offers the newest again on its bar: it is left.

**For everybody**, if 2.0.0 is bad: the lead starts `release-neue.yml` and `release.yml` on `main` with 2.0.1 (26 and 8 minutes on 30 December), after `build-app.yml` and `android-smoke.yml` are green on that commit (52 minutes and 17). **So two hours from the word to the old app offered to all**, by the
Rust app's own button. `app/` is the same on the joined tree as on the week's commit, so this holds until `after-the-switch.sh`. Then a Rust release has to be above 2.0.1.

**Tried here on 31 December, with made-up data**: 1.3.9's own code (`7997d5ae3`) wrote one of every store, the joined tree (`3903b9609f`) opened and changed each, and 1.3.9 read them all back, with nothing lost (`kotlin-stores.sh neue-v1.3.9`, run in the joined tree).
The week's app (`fc173d07f9`) and the joined tree opened what the other had left as well, in both orders, with a key in every document that no version knows, and without: no file, deck, setting or key of theirs was gone but the last visit above,
and every step that was not done already went through. Five steps of thirteen stop at a thing the other had done ("That is already remembered"), and what comes after it in that step was not asked. The new files of the joined tree's own were not in that folder.

**Walked on 1 January with a year's folder** (`tools/release/there-and-back.py`: one of every store as Kotlin writes it, and beside it 200 decks, 14,000 cards, 40 guides, 300 replays, 500 conversations; all made up): the released 1.3.9, the real 1.90.3
of run 53069356885, 2.0.0 (1.90.3's code) and 2.1.0 (the joined tree at `8a6c809e28`), then 2.0.0, 1.3.9 and 1.90.3 again. At each turn a deck, a web, a game, a play and a word of memory were made, and a goal where there are goals. **Nothing of it was
lost at any turn, nor anything made on the way**, and each was open in 0.6 to 3.2 s. The joined tree's own files under `ai/run/` go as said above. On Linux; the other systems have the same code for the folder, and their own walk of the installers. **To be asked again of the second tree before its release**: some two minutes, with its program in the place of 2.1.0.

**And again with the second tree as it stood that morning** (`cb48538a1f`, sixteen of its seventeen series, built as a release): 1.3.9, 1.90.3, 2.0.0, 2.1.0, 2.0.0, 1.3.9, 1.90.3, 2.1.0, and straight from 1.3.9 to 2.1.0 and back,
twice. Nothing lost at any of the twelve turns; the same three files of `ai/run` are swept by 2.0.0. 2.1.0 opened after 0.4 to 0.6 s. To be asked once more of the commit that is released.

**And with what only the newer one writes** (1 January, the joined tree at `27e7deb92b` with the mends of B1826, B1827 and B1852; `--since`): once 2.1.0 had had the year's folder, one of each of 23 kinds of file that no older app knows was put beside what was there, the
nine of this device's own among them by name. 1.3.9, 1.90.3, 2.0.0, 2.1.0, 2.0.0, 1.3.9, 1.90.3, 2.1.0, and 1.3.9 and 2.1.0 in turn twice. **Nothing lost at any of the twelve turns, `ai/run/` among it, and nothing of the newer one's kinds either.**
What a person is told by the older ones of such a file: nothing. They do not list it, send it or complain of it, and their log does not name it. Three things to know:

- *Forget everything* in 1.3.9 or 1.90.3 leaves `ai/questions`, `rules`, `goals`, `nights`, `better/skills` and `remembered`, which they do not know. In 2.1.0 it takes them.
- A swarm with an amount a day stands paused in them, with the reason, until the person presses *Go on* (B1827). Asked of the released 1.3.9 and the real 1.90.3 with a made-up campaign: without the mark 1.90.3 began a round of it by itself within seconds; with it neither touched it.
- A file they do know and 2.1.0 wrote is read by them, and no key of it that they do not know is dropped (the walk above).

## Two things that would have broken on the day of 2.0.0

1. **The switch trial took the newest release for the Kotlin app**, and `rust-android-day.yml` the latest APK: ours, from 2.0.0 on. Both take the newest version under 2 since 31 December, in the base of 1.90.3, whose runs are all made anew. So nothing is left to do on the day.
2. **1.3.9 and 2.0.0 would send two of the joined tree's private things to the cloud**, on a computer that was put back to them: `ai/chapters/` (a guide's chapters as they were before Ai wrote over them) and `ai/better/device.json` (one switch). They are the person's own, in the person's own cloud, and no
   device of the new kind takes them in; no key is among them. It cannot be mended in 1.3.9, which is out. In 2.0.0 it could, but that would no longer be the commit kai ran. **Decided on 31 December: the joined tree keeps both where every version holds them back**, before it is ever released: a guide's chapters under `ai/brain/<deck>/`, the switch under `ai/run/`, which the old app empties as it starts, and since 1 January under `ai/brain/this.device/`, which it leaves be (B1826).

## What nobody has tried yet

- The three publishing steps, and an update from GitHub's real 2.0.0: they need the release. Steps 2 and 3 above are their first time.
- The app's own packages, Rust over Rust, on a Mac and on Linux: the walk uses the preview's. On both the app is replaced whole, and the switch trial does that with the real ones from Kotlin's.

**`LOCAL_SINCE` in `neue-host/src/log.rs` is the number of the first version with B1573** (the log in the person's own time): 2.1.0 as planned here. No version without that commit may have that number or a higher one, or its log's hours are read wrong.

**The first version after 2.0.0 has the mend of B1531 and adds no setting.** 2.0.0 keeps nothing of what is changed in a document that holds a key it does not know. So a
setting, or a field in webs, Prep or decks, is added only once every device of the person's has the version with that mend; the 30 days of the way back are longer than that anyway.
