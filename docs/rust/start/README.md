# The day of the switch

**Begin here on the day the Rust app becomes the app.** The rest of this folder is what stands behind the day:

| Page | What |
| --- | --- |
| [CLAUDE.md](../../../CLAUDE.md), [areas/](../../areas/) | How the app is changed from then on. They take the place of the old `CLAUDE.md` in step 9 |
| [switch.md](switch.md) | What goes, what stays and why, on that day and on the day the way back closes |
| [workflows.md](workflows.md) | What each of GitHub's workflows guarded, and what does afterwards |
| [proof.md](proof.md) | How these pages were tried, and what was missing |
| [by-itself.md](by-itself.md) | What the app does without being asked, and the test that holds each |

## The day, step by step

Walked by itself on a copy on 26 December 2026, but for what only GitHub and kai can do (marked ☁). A day's work, most of
it waiting. One machine of four cores and 16 GB does it: JDK 21, the packages `CLAUDE.md` names for Linux, 40 GB of disk, and no Android SDK. **Never a
Gradle run beside a cargo run**, or the machine runs out of memory.

**It begins when kai says "The week is done."** ([kai's page](../../release/kais-week.md), day 7). Nobody else can say it, and a day that went wrong is counted
again from day 1. Whoever kai says it to does the rest. kai's page says that 2.0.0 comes after those words; ask kai once more all the same just before step 6,
since a release cannot be taken back.

**First the release, then the tree.** 2.0.0 is built from what kai used for a week, and `switched.sh` changes the tests, so it comes after.

1. ☁ **Find the commit kai's week ran on**: the last run of `rust-release.yml` whose number kai had installed names it. `git diff --stat <it> origin/main -- rust app
   tools/mapper-train .github/workflows/rust-release.yml` says what has come since. **Only documents and tests may have.** A fault found in the
   week was mended in a newer 1.90, which kai installed, and the days it touches were walked again: that one's commit is the one meant.
2. **Everybody's open branches are joined, or told** that `main` changes under them: 24,000 lines go in step 9.
3. **The newest Kotlin release's stores**: `tools/release/kotlin-stores.sh <the newest neue-v1.* tag> <an empty folder>`. It has to end green.
4. **The words of 2.0.0**: `docs/releases/drafts/2.0.0.md` becomes `docs/releases/2.0.0.md`. The comment at its foot says what to put in and take out.
   On a `claude/**` branch, pushed.
5. ☁ **Green, all four on that one commit**: `rust.yml`, `rust-android.yml`, `rust-switch-trial.yml`, and `rust-release.yml` without `publish`; what did not start by itself is started by hand. A test that falls is a no for that commit for good:
   mend it and ask the four again on the new one. `python3 -I tools/release/passed.py <the whole commit id>` says whether they are enough, and the release asks it again itself. Then `git push origin <commit>:main`.
6. ☁ **Released**, with kai's yes: `gh workflow run rust-release.yml --ref main -f version=2.0.0 -f commit=<the whole commit id> -f publish=true` ([step by step](../../release/rust-release.md)). Where the new Android
   key is in, it waits for kai's Approve.
7. ☁ **Read back**: `neue-v2.0.0`, a pre-release with four files, and `v2.0.0`, the latest, with the APK. Tell kai: every device may update, and which day the
   30 begin to count from. **A bad 2.0.0 stops here**: the tree still builds and tests both apps, and [the way back](../R8.md#the-way-back) is a Kotlin 2.0.1.
8. **Kotlin's last whole games**, on a new `claude/**` branch from `main`: `tools/rewrite/whole-games.sh`, 25 to 35 minutes, silent once it says `:core:jvmTest`.
   `(cd app && ./gradlew --stop)`, and commit `fixtures/whole/`.
9. **`tools/rewrite/switched.sh --do-it`**, some seconds, and commit. The step in `rust.yml` that holds the ladder's players to Kotlin's stays: it goes with the referee's mends, in the commit after them. Then the checks its head lists, some two and a half hours on that machine: clippy 5 minutes, every test 2 hours, the
   kept answers 16. All of it was green on that copy but one test, which was red on the base before the switch as well: **so ask the same checks before
   step 8 too**, where GitHub has not run them, or a fault of the day before looks like the script's.
10. **`tools/rewrite/true-words.sh --do-it`**, 20 to 25 minutes. Look at every picture it wrote beside the old one, as its head says: 63 of them on that day.
    With each in one of two folders, `tools/compare.py <before> <after> <out> --sheet sheet.png` puts them side by side. Then commit. All 63 were looked
    at on `0357a9490`: no sentence is cut or lies over anything. **These differ in more than the words, and are right**:
    - `reader/at-term`, `at-checklist`: the small ¹ of a note is an empty box. Instrument Sans has none, and the tests draw with no other font; the
      app's windows take it from the system's (B307).
    - `duel/lounge`: the dialog stands in the middle of the window, 24 dp higher, and the bar over it is dimmed. In Kotlin it stood in the page.
    - `ai/course`, `course-phone`: Ai's face moves by itself, and is caught at another moment.
    - `ai/takeover-tall-light-43.8`, `-wide-dark-43.8`: where Kotlin's had grey patches, the two faces are drawn.
11. ☁ **Push the branch**, wait for the same two workflows, and push the commit to `main`. Nothing in it reaches a person, so it needs no release.
12. **The joined tree** goes on, from `rust-work/r710a-sync` ([how it was laid](../handoff/rust-work-r710a-sync.md)), on a branch of its own and after the switch. What was met in trying it:
    - **No row goes to `xtask/src/stores.txt`**: Kotlin's own test makes one of each store on it, and cannot make a new one. The app's list is `neue-store/tests/stores.txt`, and two tests
      say when a store has no row there: `neue-store --test homes` and `all_of_ais_folder_is_on_the_list_of_stores`.
    - **Count the tests after it**: `tools/rewrite/tests-lost.py <the commit before>` lists every test a picked commit brought that is gone, and who took it out. A join by hand loses
      one without a sound; four went so on 31 December. Whatever it calls LOST is put back, or told here with why.
    - What a piece changed under `docs/rust/start/areas/` and in its `CLAUDE.md` is laid at `docs/areas/` and `CLAUDE.md`, where step 9 moved them.
    - `rust.yml`'s step for the ladder's players goes in the commit after the referee's mends.
    - Memory: `(cd app && ./gradlew --stop)` before the first `cargo`, on a machine of 16 GB.
13. **The first new feature** is made by [the first page](../../../CLAUDE.md#how-a-change-is-made), under what [the way back](../../areas/storage.md#while-the-way-back-is-open)
    still forbids: no new field in settings, webs, Prep or decks until every device of kai's names 2.0.0 or later under Device sync, and
    in others' hands not before the way back is closed. Which one is kai's choice, from the list of [improvements](../../IMPROVEMENTS.md).

**Not for that day**: [what is left by hand](switch.md#what-the-script-leaves-to-be-done-by-hand), and `after-the-switch.sh`, which waits for the day kai closes the way back.
