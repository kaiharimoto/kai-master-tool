# What goes at the switch, and what stays

> **A proposal.** Nothing here is done, and nothing may be deleted on its word. Read from the tree at `275df182c` on 24 December 2026, and its counts
> of the lanes again at `233f49192`.
> "The switch" is [R8](../R8.md): the Rust app out as 2.0.0. "Closed" is the day the way back to the Kotlin app closes, which R8 puts 30 days
> later and only kai decides.

## The order

1. **Before the switch**: what is under [What had to be built](#what-had-to-be-built), so that the app can be changed without Kotlin.
2. **Switched**, the day kai's week has ended well: `tools/rewrite/switched.sh`. What compares Rust with a Kotlin that runs is turned off: `rust.yml`'s
   Kotlin jobs, the pins, `cargo xtask stored` and `stores`. The lanes, the wrong ports, coverage and every kept answer guard as before, and
   `parity --write` writes them. `CLAUDE.md` and `docs/areas/` are the new pages. It leaves `fixtures/SWITCHED`, which tells Kotlin's own tests of
   those files to stand aside.
3. **While the way back is open, at least 30 days, `app/` stays and is touched by nobody**: a bad 2.0.0 is followed by a Kotlin release, and its
   two workflows build it from there. What may be stored meanwhile: [storage](areas/storage.md#while-the-way-back-is-open).
4. **Closed**, on kai's day: `tools/rewrite/after-the-switch.sh` does everything below that is marked so, once, on a branch of its own. The tag of the last
   Kotlin release keeps it all.

**Files outside `fixtures/` that Kotlin's tests read, and that stay as they are until `app/` goes**, or a Kotlin release made in need is red:
`docs/neue-ui/material/golden/`, `tools/budgets.json`, `docs/harness/variants/`, `tools/mapper-train/`, `tools/fonts/card_name_chars.txt`. And
`fixtures/exchange/store.json`, which both apps read whole: a new field stored there turns Kotlin's `RustExchangeTest` red, and
[the rules](areas/storage.md#while-the-way-back-is-open) say when one may be stored at all.

## The day, step by step

Walked by itself on a copy on 26 December 2026, but for what only GitHub and kai can do (marked ☁). A day's work, most of
it waiting. One machine of four cores and 16 GB does it: JDK 21, the packages `CLAUDE.md` names for Linux, 40 GB of disk, and no Android SDK. **Never a
Gradle run beside a cargo run**, or the machine runs out of memory.

**It begins when kai says "The week is done."** ([kai's page](../../release/kais-week.md), day 7). Nobody else can say it, and a day that went wrong is counted
again from day 1. Whoever kai says it to does the rest. kai's page says that 2.0.0 comes after those words; ask kai once more all the same just before step 6,
since a release cannot be taken back.

**First the release, then the tree.** 2.0.0 is built from what kai used for a week, and `switched.sh` changes the tests, so it comes after.

1. ☁ **Find the commit kai's week ran on**: the last run of `rust-release.yml` whose number kai had installed names it. `git diff --stat <it> origin/main -- rust app
   tools/mapper-train .github/workflows/rust-release.yml` says what has come since. Documents and tests may have. Anything else was not in the week: read each,
   and where it is more than a line anybody can judge, release from the week's own commit on a branch, or give kai a newer 1.90.
2. **Everybody's open branches are joined, or told** that `main` changes under them: 24,000 lines go in step 9.
3. **The newest Kotlin release's stores**: `tools/release/kotlin-stores.sh <the newest neue-v1.* tag> <an empty folder>`. It has to end green.
4. **The words of 2.0.0**: `docs/releases/drafts/2.0.0.md` becomes `docs/releases/2.0.0.md`. The comment at its foot says what to put in and take out.
   On a `claude/**` branch, pushed.
5. ☁ **Green**: `rust.yml` and `rust-android.yml` on that commit, and `rust-switch-trial.yml` started on it by hand. Then `git push origin <commit>:main`.
6. ☁ **Released**, with kai's yes: `gh workflow run rust-release.yml --ref main -f version=2.0.0 -f publish=true` ([step by step](../../release/rust-release.md)). Where the new Android
   key is in, it waits for kai's Approve.
7. ☁ **Read back**: `neue-v2.0.0`, a pre-release with four files, and `v2.0.0`, the latest, with the APK. Tell kai: every device may update, and which day the
   30 begin to count from. **A bad 2.0.0 stops here**: the tree still builds and tests both apps, and [the way back](../R8.md#the-way-back) is a Kotlin 2.0.1.
8. **Kotlin's last whole games**, on a new `claude/**` branch from `main`: `tools/rewrite/whole-games.sh`, 15 to 25 minutes, silent once it says `:core:jvmTest`.
   `(cd app && ./gradlew --stop)`, and commit `fixtures/whole/`.
9. **`tools/rewrite/switched.sh --do-it`**, some seconds, and commit. Then the checks its head lists, some two and a half hours on that machine: clippy 5 minutes, every test 2 hours, the
   kept answers 16. All of it was green on that copy but one test, which was red on the base before the switch as well: **so ask the same checks before
   step 8 too**, where GitHub has not run them, or a fault of the day before looks like the script's.
10. **`tools/rewrite/true-words.sh --do-it`**. 23 minutes. Look at every picture it wrote beside the old one, as its head says: 63 of them on that day. With each in one
    of two folders, `tools/compare.py <before> <after> <out> --sheet sheet.png` puts them side by side. Then commit.
11. ☁ **Push the branch**, wait for the same two workflows, and push the commit to `main`. Nothing in it reaches a person, so it needs no release.
12. **The first new feature** is made by [the first page](CLAUDE.md#how-a-change-is-made), under what [the way back](areas/storage.md#while-the-way-back-is-open)
    still forbids: no new field in settings, webs, Prep or decks until every device of kai's names 2.0.0 or later under Device sync, and
    in others' hands not before the way back is closed. Which one is kai's choice, from the list of [improvements](../../IMPROVEMENTS.md).

**Not for that day**: [what is left by hand](#what-the-script-leaves-to-be-done-by-hand), and `after-the-switch.sh`, which waits for the day kai closes the way back.

## What the Rust app still takes out of `app/`

Every one is read when the program is built, or by its packaging.

| What | Read by | Proposed place |
| --- | --- | --- |
| Fonts, `app/table/…/composeResources/font/` and `app/neue/…/font/` | `neue-kit/src/fonts.rs`, `neue-pages` (`present/paint/faces.rs`, `decklist_pdf.rs`, `pages/world/icons.rs`) | `rust/assets/fonts/` |
| The card's back, `app/table/…/drawable/card_back.png` | `neue-pages/src/card_back.rs` | `rust/assets/` |
| Chessy's pictures and moods, `app/neue/…/files/chessy/` | `neue-pages/src/chessy/pictures.rs`; made by `tools/chessy/` | `rust/assets/chessy/`, and the tool writes there |
| The guide's home, `app/neue/…/files/guide/` | `neue-pages/src/reader/home_page.rs`, a test in `neue-android` | `rust/assets/guide/` |
| The site's icons, `app/neue/…/files/site/` | `neue-pages/src/site.rs` | `rust/assets/site/` |
| The app's icons, `app/neue/icons/` | `neue-app/src/icon.rs`, all of `rust/packaging/app/` | `rust/assets/icons/` |
| The operator's icons, `app/neue/src/jvmMain/resources/operator/` | `neue-operator/src/icons.rs` | `rust/assets/operator/` |
| **The signing key and its properties**, `app/androidApp/keystore/`, `app/gradle.properties` | `neue-android/apk/build.gradle.kts` | Beside the APK's project. The key's future is [its own page](../../release/android-key.md) |
| The launcher's pictures, `app/androidApp/src/main/res` | the same | the same |
| The look's tokens, `fixtures/ui/tokens.json` | `neue-kit/src/tokens.rs` | `rust/assets/tokens.json`, written by hand from then on |

Not in `app/`, and just as needed: `tools/mapper-train/` is built into `neue-prior`.

## What holds the Rust app to Kotlin, and what becomes of it

| What | Still guards something once Kotlin is gone? | Proposed |
| --- | --- | --- |
| **The lanes**: 404 files, 68,070 questions (`fixtures/parity/`) | **Yes, most of the app.** They are what it does today, and any change shows | Stay. `cargo xtask parity --write` writes them from then on (built; it refuses until `fixtures/SWITCHED` is there) |
| **36 lanes that answer with a sum** where words belong, so a change cannot be read: `stored-docs` (1,380 of 1,425), `goldfish-run`, `duel-rules`, `ai-catalogue`, `swarm-journal`, `match-door`, `duel-view`, `ai-prompt` and others | A change, but not which. One new setting moves 928 answers of `stored-docs`, each from a sum to a sum | They stay sums. Rust's words are Kotlin's wherever the sum agrees, so `--words` keeps them beside the build before a change, and the change is told in words |
| Questions asked by place in a list (`desk-shortcuts`, `ai-catalogue`) | Yes, but one row put in the middle moves all after it | Ask by name. Until then new rows go at the end, which the pages say |
| `cargo xtask stored`, which writes `stored/generated.rs` from Kotlin's `stored-schema` | No: the Rust file is the truth then, and the command would undo it | Goes. `cargo xtask kept <tag>` holds the file to the last release's |
| `traced-art`, `kotlin-chars` and `cargo xtask traced`, `tables`: numbers written into the code from Kotlin's | No | The commands go. The lanes may stay |
| **The wrong ports**: 59,000 lines (`neue-lanes/src/mutants/`), 40 minutes on 12 machines | Yes: they show that a lane would notice. But every change to a line one names has to move it | Stay for the formats, sync, the duel's rules, hidden cards, tiers and evidence. For the rest, stop asking at each push; run weekly, and drop one when its line goes |
| `coverage.rs`: every public function asked by a lane | Yes, as "every rule is tested" | Stays as it is. A new file with a test of its own that asks all it offers stands in its list `OWN` |
| **The pins**: 36 files, 19,000 lines, each a line of Kotlin's | No | Go with `app/`, and `tools/rewrite/pins.py` with them. They fail on the day `app/` does |
| Random inputs from Kotlin (`--stirred`), the engine's trace, the ladder's and Mapper's gates, the exchange of databases | No: each compares with a Kotlin that runs | Go, but for one engine trace, one ladder book and one set of the Mapper's maps, kept in `fixtures/whole/`: they are the only whole ones there are |
| `fixtures/ui/`: Kotlin's pictures and the words on them, 241 MB | Yes, as what the app looks like. Any page that changes needs new ones | Stay, written by the test that holds them ([below](#what-had-to-be-built)) |
| `fixtures/tools/`, `scores/`, `study/`, `lab/`, `world/`, `seminars/` | Yes: whole conversations with their tools | Stay. `tools/` is written by its test |
| `fixtures/backups/`, `exchange/` | **Yes, for as long as anybody may restore an old backup** | Stay for good |
| `fixtures/old/documents.json`: `OldDataTest`'s documents | **Yes: every shape an older build stored** | Stay for good. Kotlin's own test goes with `app/` |
| `waits.rs`, `duel_words.rs`, `builder_words.rs`, `packaging.rs`: lists and names read from Kotlin's sources | The lists, yes; Kotlin's copy, no | `waits.rs` keeps its list, `packaging.rs` the permanent names, as constants. The two of words go: they only ask whether a sentence is Kotlin's |
| `neue-specimen`, `cargo xtask specimen`, `kit-page`, `builder-page` | The look, yes | One of them is enough: the page tests |
| `cargo xtask stores`, which finds Kotlin's files in its source | The list, yes | The command goes. The list is `neue-store/tests/stores.txt` from then on, where a new store is a row by hand. The old one stays beside it until `app/` goes: a test of Kotlin's reads it |

## Workflows

What each guarded, and what does afterwards: [workflows](workflows.md).

| Workflow | Switched | Closed |
| --- | --- | --- |
| `rust.yml` | Loses its Kotlin jobs, gains two of `build-app.yml`'s | Not touched |
| `guide-walk.yml` | Loses Kotlin's pages | Stays |
| `rust-window-walk.yml`, `rust-operator-walk.yml`, `rust-update-walk.yml`, `rust-power-cut.yml` | Stay | Stay, their tools in `tools/walk/`; the last loses Kotlin's folder |
| `rust-android.yml`, `rust-release.yml`, `rust-soak.yml`, `rust-android-day.yml`, `rust-lounge-evening.yml` | Stay | Stay |
| `rust-switch-trial.yml` | Stays: it proves the way back | **Stays**, for as long as anybody may have the Kotlin app |
| `release-neue.yml`, `release.yml`, `build-app.yml`, `android-smoke.yml` | Stay, for the way back alone | Go |
| `android-key-rehearsal.yml`, `android-release-rehearsal.yml` | Stay | Go: they build Kotlin's APK |
| `release-rust-preview.yml`, `rust-android-trial.yml` | Go: there is no preview beside the app. (Keep `release-rust-preview.yml` if kai wants a way to try before a release) | |
| `class-archive.yml`, `memory-soak.yml`, `shots.yml` | Stay | Go. The README's pictures are then drawn by the page tests |
| `windows-letters.yml` | Stays | Stays: Kotlin's last installer comes from GitHub, and the scripts from the core |
| `pages.yml` | Stays | Stays |

The script ends with a look for what would break: a line that runs, in the workflows, the tools or the packaging, and names the Kotlin app or a
file that went with it. It stops there and lists them, so a workflow added since says so. `switch-scripts.yml` runs both
scripts on a copy at every push that could break them (`tools/rewrite/try-the-switch.sh`, half a minute), and goes with them.

**Between the two comes `tools/rewrite/true-words.sh --do-it`**, once `switched.sh` is committed and green. Kotlin's sentences name places in Settings
that are not there, and its pictures say them, so the tests say them too (`places::as_the_studio`, B950). The script takes that away, has the app draw
again each picture that said one, and asks the same tests once more. `after-the-switch.sh` stops where it has not been run. The words that lanes hold
to Kotlin's are not its business: `AFTER_THE_SWITCH` in `neue-lanes/tests/settings_places.rs` counts them, `docs/rust/bugs/B950.md` says what each should be.

**A Kotlin release made in need, while the way back is open, adds no stored field and no store.** Nothing writes Kotlin's declarations into the Rust
app's any more, so nothing would notice one: `cargo xtask kept` compares what Rust declares, and `tools/release/kotlin-stores.sh` opens the stores
that are on the list.

**A run that stopped** is put back by the line each script gives, and is told by `fixtures/SWITCHED`: each writes its own line there as the last
thing it does, so a tree without the line is half done. After a machine that went off, git may first want its `index.lock` deleted, and says so.

## What the script leaves to be done by hand

- **Before `switched.sh`: `tools/rewrite/whole-games.sh`**, committed. It keeps the engine's trace, the ladder's games and the Mapper's maps as Kotlin's last run
  plays them (24.8 MB, 2 MB packed), and `switched.sh` stops without them.
- **Two patches are made anew on the last tree before the switch**, since neither goes on by itself any more (tried on `c93e80b3c`):
  `docs/rust/handoff/cover-between-turns.patch` (no. 112 of `docs/IMPROVEMENTS.md`, whole; three files of the duel's page have moved) and
  `docs/rust/handoff/review-history.patch` (the stored half of no. 80; one place in `coverage.rs`). Both were written on `rust-work/r67c` on 25
  December, as trials of these pages by somebody new to them, and the first lines of each say what it leaves out. Neither is needed for the switch. A third, `shootout-looks-best.patch` (no. 118, its first half), is for after `switched.sh` and goes on as it is.
- What is owed in [workflows](workflows.md).
- `cargo xtask traced`, `tables` and `exchange` still build and have nothing to compare with.
- `tools/chessy/ears.py` and `tools/avatar/gen.py` write Kotlin files: they have to write the Rust ones.
- `tools/harness/state.py` and `measures.py` ask GitHub for `build-app.yml`, `android-smoke.yml` and Kotlin's two releases: they would report on
  nothing.
- Comments that say `app/…`, and the pages of `docs/` that do. `NEUE.md` stays as history.

## Tools, documents and the rest

| What | Proposed |
| --- | --- |
| `tools/rewrite/`, `tools/rust/`, `tools/shoot.sh`, `tools/budgets.*`, `tools/perf/`, `tools/configs/`, `tools/mistakes/` | Go with `app/`, but for `ffmpeg-linux.sh`, `gradle-again.sh`, `maven.sh` with its list, `slow.sh` and `switch-*`, which move to `tools/release/`, what walks the app and `webdav-servers.sh`, which move to `tools/walk/`, and `tools/mistakes`, which needs no Kotlin |
| `tools/release/kotlin-stores.sh` | Stays through the way back, for a Kotlin release made in need, and goes with `app/` |
| `cargo xtask older <tag>` | Stays, for a Kotlin release too, since a device may be on one: what it puts into that release's tests moves to `rust/crates/xtask/kotlin/` |
| `tools/guide/`, `tools/soak/` | Stay |
| `tools/sync-clocks/` | Goes with `app/`: it plays the two apps' sync against each other |
| `tools/lounge/` | Stays: `page.sh`, `walk-rust.*`, `link/`. `smoke.sh` and `walk.js` were Kotlin's |
| `tools/chessy/`, `avatar/`, `sounds/`, `fonts/`, `foil/`, `mapper-train/`, `release/`, `android/` | Stay, but for `android/walk.sh`, which walks Kotlin's APK: they make what the app carries. Their paths into `app/` move with the first table |
| `docs/rust/`, `docs/perf/`, `docs/harness/` | Stay as history. `BUGS.md` and `LATER.md` go on as the lists they are, under `docs/` |
| `docs/NEUE.md` | History of each feature. True of behaviour, not of files |
| `docs/formats/`, `SYNC.md`, `LOUNGE.md`, `neue-ui/`, `guide/`, `release/`, `SECURITY.md` | Stay. Each has a line or more that names a Kotlin file: worth one reading |
| `README.md`, from "How it is built" to the licence, and its badge; `CONTRIBUTING.md` | Written again: `tools/rewrite/after/` has both, and the script puts them in place |
| `legacy/`, `docs/classic/` | As they are |
| The names `neue_core::kotlin`, `kotlinx`, `Lane::kotlin`, "Kotlin's" in a thousand comments | Leave them. Renaming touches every file and helps nobody |

## What had to be built

| What | How |
| --- | --- |
| A writer for the lanes | `cargo xtask parity --write --lane <names>` |
| The words behind the lanes' sums | `cargo xtask parity --words --lane <names>` keeps them beside the build, where Rust's sum is the kept one |
| A writer for `fixtures/tools/` | `NEUE_ANSWERS_WRITE=1` with `neue-pages --test tools`. Each run of the test holds it: what it would write is what is kept, byte for byte |
| A writer for the pages' pictures and their words | `NEUE_ANSWERS_WRITE=1` with the picture's own test. It writes only what differs. Kotlin's own pictures cannot come out byte for byte, as its Skia is another; the app is held to a whole set of its own instead (`NEUE_ANSWERS_ALL=1`, `NEUE_ANSWERS_FROM`) |
| A writer for the pages' and the builder's steps, `fixtures/pages/` and `fixtures/builder/` | `NEUE_ANSWERS_WRITE=1` with the page's `_asked` test (`neue-pages/tests/common/scripts.rs`). It writes only the lines that are answered otherwise. Tried on 741 lines damaged on purpose: each came back |
| `OldDataTest`'s documents | `fixtures/old/documents.json`, written by Kotlin's own test as it runs |
| What moves out of `app/`, and what goes | `tools/rewrite/after-the-switch.sh` |

**Still without a writer**: the sheets of Ai's marks and of Chessy (`fixtures/ui/ai/marks-*`, `chessy-*`, `takeover-*`), which are kai's approved
drawings; the kit's page and the type specimen, which the pages' pictures hold as well; the builder's gesture logs
(`fixtures/ui/builder/gestures/*.log`); and the played conversations of `fixtures/study`, `lab`, `seminars`, `scores` and
`fixtures/world/desk.json`, which change only when a prompt or a step of theirs does.
