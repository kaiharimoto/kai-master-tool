# The day of the switch

**Begin here on the day the Rust app becomes the app.** The rest of this folder is what stands behind the day:

| Page | What |
| --- | --- |
| [CLAUDE.md](CLAUDE.md), [areas/](areas/) | How the app is changed from then on. They take the place of the old `CLAUDE.md` in step 9 |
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

**Not for that day**: [what is left by hand](switch.md#what-the-script-leaves-to-be-done-by-hand), and `after-the-switch.sh`, which waits for the day kai closes the way back.
