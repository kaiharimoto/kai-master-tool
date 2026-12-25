# What goes at the switch, and what stays

> **A proposal.** Nothing here is done, and nothing may be deleted on its word. Read from the tree at `275df182c` on 24 December 2026.
> "The switch" is [R8](../R8.md): the Rust app out as 2.0.0. "Closed" is the day the way back to the Kotlin app closes, which R8 puts 30 days
> later and only kai decides.

## The order

1. **Before the switch**: what the Rust app takes out of `app/` moves (first table). Until then deleting `app/` breaks the build.
2. **At the switch**: `docs/rust/start/CLAUDE.md` takes the place of `CLAUDE.md`, the areas become `docs/areas/`, `rust.yml` loses its Kotlin
   jobs, and the lanes become the app's own answers.
3. **While the way back is open, `app/` stays and is not touched**: a bad 2.0.0 is followed by a Kotlin release, and its two workflows build
   it from there.
4. **Closed**: `app/` goes, with everything in the second table marked so. The tag of the last Kotlin release keeps it all.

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
| **The lanes**: 403 files, 64,149 questions (`fixtures/parity/`) | **Yes, most of the app.** They are what it does today, and any change shows | Stay. `cargo xtask parity --write` writes them from then on (built; it refuses while Kotlin's exporter is there) |
| **32 lanes that answer with a sum** where words belong, so a change cannot be read: `stored-docs` (1,380 of 1,425), `goldfish-run`, `duel-rules`, `ai-catalogue`, `swarm-journal`, `match-door`, `duel-view`, `ai-prompt` and others | A change, but not which. One new setting moves 928 answers of `stored-docs`, each from a sum to a sum | **Before the exporter goes**, have Kotlin write the words where they are made up. Where a sum hides a printed card's name, it stays a sum |
| Questions asked by place in a list (`desk-shortcuts`, `ai-catalogue`) | Yes, but one row put in the middle moves all after it | Ask by name. Until then new rows go at the end, which the pages say |
| `stored-schema`, and `cargo xtask stored`, which writes `stored/generated.rs` from it | No: the Rust file is the truth then | Go. The file is renamed `documents_kept.rs` or so, and its first lines say it is written by hand |
| `traced-art`, `kotlin-chars` and `cargo xtask traced`, `tables`: numbers written into the code from Kotlin's | No | The commands go. The lanes may stay |
| **The wrong ports**: 59,000 lines (`neue-lanes/src/mutants/`), 40 minutes on 12 machines | Yes: they show that a lane would notice. But every change to a line one names has to move it | Stay for the formats, sync, the duel's rules, hidden cards, tiers and evidence. For the rest, stop asking at each push; run weekly, and drop one when its line goes |
| `coverage.rs`: every public function asked by a lane | Yes, as "every rule is tested" | Stays, and takes a unit test as an answer |
| **The pins**: 36 files, 19,000 lines, each a line of Kotlin's | No | Go with `app/`, and `tools/rewrite/pins.py` with them. They fail on the day `app/` does |
| Random inputs from Kotlin (`--stirred`), the engine's trace, the ladder's and Mapper's gates, the exchange of databases | No: each compares with a Kotlin that runs | Go. **First** keep one engine trace and one ladder book as committed answers: they are the only whole games there are |
| `fixtures/ui/`: Kotlin's pictures and the words on them, 241 MB | Yes, as what the app looks like. But **nothing can write them** once Kotlin is gone, and any page that changes needs it | A writer has to be built before the switch ([below](#what-has-to-be-built-before-the-switch)) |
| `fixtures/tools/`, `scores/`, `study/`, `lab/`, `world/`, `seminars/` | Yes: whole conversations with their tools | Stay, and need the same writer |
| `fixtures/backups/`, `exchange/` | **Yes, for as long as anybody may restore an old backup** | Stay for good |
| `OldDataTest`, read out of the Kotlin test as text by `neue-store/tests/old_data/` | **Yes: every shape an older build stored** | Its documents move into files under `fixtures/old/`. It is the one test that must not be lost with `app/` |
| `waits.rs`, `duel_words.rs`, `builder_words.rs`, `packaging.rs`: lists and names read from Kotlin's sources | The lists, yes; Kotlin's copy, no | Each keeps its list, written out. `packaging.rs` keeps the permanent names as constants |
| `neue-specimen`, `cargo xtask specimen`, `kit-page`, `builder-page` | The look, yes | One of them is enough: the page tests |
| `cargo xtask stores`, which finds Kotlin's files in its source | The list, yes | It reads the Rust sources in place of Kotlin's |

## Workflows

| Workflow | At the switch | Closed |
| --- | --- | --- |
| `rust.yml` | Loses the jobs `kotlin`, `exchange`, `specimen` and `mapper` and their steps in `rust`. Its paths lose `app/**`. `mutants` weekly | Is `check.yml` |
| `rust-android.yml`, `rust-release.yml` | Stay | Stay |
| `rust-switch-trial.yml` | Stays: it proves the way back | Goes. **Its step that installs the last release under the new one stays**, as a trial of every update |
| `release-neue.yml`, `release.yml`, `build-app.yml`, `android-smoke.yml` | Stay, for the way back alone | Go |
| `android-key-*.yml`, `android-release-rehearsal.yml` | As the key is decided | |
| `release-rust-preview.yml`, `rust-android-trial.yml` | Go: there is no preview beside the app. (Keep `release-rust-preview.yml` if kai wants a way to try before a release) | |
| `class-archive.yml`, `memory-soak.yml`, `shots.yml` | Stay | Go. The README's pictures are then drawn by the page tests |
| `pages.yml` | Stays | Stays |

## Tools, documents and the rest

| What | Proposed |
| --- | --- |
| `tools/rewrite/`, `tools/rust/`, `tools/shoot.sh`, `tools/budgets.*`, `tools/perf/`, `tools/configs/`, `tools/mistakes/` | Go with `app/`, but for `ffmpeg-linux.sh`, `slow.sh`, `backup.sh`'s idea, and `tools/mistakes`, which needs no Kotlin |
| `tools/lounge/` | Stays: `page.sh`, `walk-rust.*`, `link/`. `smoke.sh` and `walk.js` were Kotlin's |
| `tools/chessy/`, `avatar/`, `sounds/`, `fonts/`, `foil/`, `mapper-train/`, `release/`, `android/` | Stay: they make what the app carries. Their paths into `app/` move with the first table |
| `docs/rust/`, `docs/perf/`, `docs/harness/` | Stay as history. `BUGS.md` and `LATER.md` go on as the lists they are, under `docs/` |
| `docs/NEUE.md` | History of each feature. True of behaviour, not of files |
| `docs/formats/`, `SYNC.md`, `LOUNGE.md`, `neue-ui/`, `guide/`, `release/`, `SECURITY.md` | Stay. Each has a line or more that names a Kotlin file: worth one reading |
| `README.md`, from "Building" on | Written again |
| `legacy/`, `docs/classic/` | As they are |
| The names `neue_core::kotlin`, `kotlinx`, `Lane::kotlin`, "Kotlin's" in a thousand comments | Leave them. Renaming touches every file and helps nobody |

## What has to be built before the switch

Without the first two, somebody new is stuck on the first day ([how that was found](proof.md)); without the last two, `app/` can never go.

1. **A writer for the pictures.** One new setting moves the Navigation picture, one new key the palette's. The page tests draw already
   (`NEUE_SHOTS_OUT`). Missing are the words beside each picture (`<name>.semantics.jsonl`) and a switch that puts both in `fixtures/ui/`.
   With it goes each allowance `neue-pages/tests/common/compare.rs` makes for where Kotlin's own differs (its crosses, the World's ground, what
   is ours alone): against our own pictures they are wrong, and some would fail.
2. **A writer for `fixtures/tools/`.** One new tool or setting moves four conversations. `neue-pages/tests/tools.rs` makes the whole line of
   each call already, in the fixture's own shape; missing is putting it back in the file. Smaller than the first.
3. **The first table's moves.**
4. **`OldDataTest`'s documents as files.**
