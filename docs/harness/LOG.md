# The harness's log: the measures, week by week

Counted by `tools/harness/measures.py` from GitHub's Actions API, its releases and git (docs/harness/PLAN.md,
*Measures*), never by a session's word (AUTONOMY A1). Each week's section lists everything it counted, so a number can
be checked. Run it each week and commit the section:

    tools/harness/measures.py --end <the week's last day> --write docs/harness/LOG.md

Add `--update-log <file>` with kai's `operator/update.log` (a desk_read, saved outside the repository) to count the
releases put back on kai's PC. What a script cannot count yet says so: decisions that reached a session late, and a
review's findings, live in session reports that are not in the repository.

How to read the patterns: "defects first seen on kai's PC" are a release's *Fixed* sections that name kai's machine,
and crash fingerprints a release fixed; "caught by CI" are jobs that failed on a `claude/**` branch and never passed on
that commit; a re-run is an attempt past the first or the same workflow run again on the same branch and commit; a
verdict a person can trust is every run of build-app and android-smoke on a pushed commit, finished and green.
"Flaky tests fixed" reads commit words and is wide: read each one it lists.

## The week to 2026-12-08

2026-12-02T00:00:00Z to 2026-12-08T02:35:25Z, counted by `tools/harness/measures.py` at 5966c544: 391 workflow runs, 18 releases, 252 commits on origin's branches.

| Measure | This week | Paired with | This week |
|---|---|---|---|
| Defects first seen on kai's PC, not in CI | 2 | Defects CI caught before a release | 17 |
| CI re-runs per green commit | 18 / 99 = 0.18 | Flaky tests fixed, not retried | 1 |
| Decisions that reached a session late or not at all | not counted (session reports are not in the repository) | Rework commits that undo a slice | 0 |
| Findings per independent review | not counted (review reports are not in the repository) | Findings that were wrong | not counted |
| Minutes from push to a verdict a person can trust | median 25.0, 90th 46.4 (n 99; 20 red, 38 superseded) | Releases rolled back | not counted without kai's update.log; notes that say one was put back: 1 |

<details><summary>What was counted</summary>

Defects first seen on kai's PC (a release's *Fixed* section that names kai's machine, or a crash it fixes):
- Fixed: an update by Claude put the old version straight back (Windows) (neue-v1.2.20)
- crash c51fbdbd8f (neue-v1.2.19)

Defects CI caught (a job that failed on a claude/** branch; one per branch and job):
- claude/activity-leak: Android APK (run 46844038720)
- claude/activity-leak: Emulator smoke test (pixel_7) (run 46844038231)
- claude/activity-leak: Emulator smoke test (pixel_tablet) (run 46844038231)
- claude/deck-brain-design: Emulator smoke test (pixel_tablet) (run 46778289820)
- claude/deck-brain-finish: Browser (WebAssembly) (run 46952142978)
- claude/deck-brain-finish: Emulator smoke test (pixel_tablet) (run 46915723364)
- claude/heavy-swarm: Emulator smoke test (pixel_7) (run 47164707853)
- claude/heavy-swarm: Emulator smoke test (pixel_tablet) (run 47164707853)
- claude/neue-ui: Browser (WebAssembly) (run 47940191490)
- claude/neue-ui: Emulator smoke test (pixel_7) (run 47940191446)
- claude/neue-ui: Emulator smoke test (pixel_tablet) (run 47962131207)
- claude/operator-loop: Browser (WebAssembly) (run 47940852772)
- claude/operator-loop: Core tests (run 47917468647)
- claude/operator-loop: Neue Master Tool (run 47917468647)
- claude/perf: Neue Master Tool (run 47961027302)
- claude/perf: Studio shots and budgets (run 47917966886)
- claude/pool-stream-fix: Emulator smoke test (pixel_tablet) (run 46793815373)

Re-runs (an attempt past the first, or the same workflow again on the same commit by the same event):
- run 46830062754, build-app.yml on 6531d587: again after run 46830062261
- run 46830062884, android-smoke.yml on 6531d587: again after run 46830062190
- run 47001949423, build-app.yml on c2ee923a: attempt 2
- run 47160801574, build-app.yml on bdfb2dec: attempt 2
- run 47160801619, android-smoke.yml on bdfb2dec: attempt 2
- run 47205568452, build-app.yml on 1744f6df: attempt 2
- run 47261576042, android-smoke.yml on d755239d: attempt 2
- run 47381038045, build-app.yml on f35ca3dc: attempt 2
- run 47381372435, android-smoke.yml on 13e5121c: attempt 2
- run 47386856166, build-app.yml on 08654231: attempt 2
- run 47406160161, build-app.yml on 05c9acd9: attempt 2
- run 47909918869, build-app.yml on dbf48e2a: attempt 2
- run 47929246483, android-smoke.yml on 354a811e: attempt 2
- run 47939819451, android-smoke.yml on 6ba49d06: attempt 2
- run 47944720887, android-smoke.yml on c5ef8ad4: attempt 2
- run 47951417888, build-app.yml on ccef9775: attempt 2
- run 47957731611, android-smoke.yml on 257c24c5: attempt 2
- run 47965106335, build-app.yml on 581b3557: attempt 2

Flaky tests fixed (a commit touching tests whose words say so; read each, the pattern is wide):
- 4cac08af ChessyMeshLeakTest reads memory outside the Java heap

Rework (a commit that reverts or backs out):
- none

Push to verdict: build-app and android-smoke on each pushed commit; green commits' minutes: [11.8, 13.3, 14.8, 14.8, 14.9, 15.2, 15.7, 16.1, 16.3, 16.7, 17.0, 17.6, 18.7, 18.9, 19.2, 19.5, 19.6, 19.6, 19.9, 19.9, 19.9, 19.9, 20.2, 20.3, 20.4, 20.4, 20.5, 20.6, 20.6, 20.7, 20.8, 20.8, 20.8, 20.9, 21.0, 21.1, 21.1, 21.1, 21.8, 22.2, 22.9, 23.2, 24.3, 24.5, 24.5, 24.6, 24.7, 24.8, 24.9, 25.0, 25.1, 25.1, 25.1, 25.1, 25.2, 25.8, 25.8, 25.8, 26.0, 26.0, 26.3, 26.4, 26.9, 26.9, 27.0, 27.4, 28.1, 28.3, 28.4, 28.7, 28.8, 28.8, 28.9, 29.0, 29.1, 29.6, 29.8, 29.9, 30.2, 30.2, 30.7, 31.7, 32.1, 32.5, 33.3, 34.8, 37.1, 40.4, 41.7, 46.4, 49.8, 50.4, 50.6, 59.7, 60.7, 62.4, 68.6, 112.1, 988.5]

Red commits: 3dd8f95b, 069ae000, b6cc8145, 4314d994, 235ab3d1, 439a7b0f, e89dd4af, dbf48e2a, 6f0c3730, 618733cc, 3b24105d, 638f90d9, 09ea5f94, ad135a76, 3f12abae, ca773577, 6531d587, 5e033779, a1cfbd9d, b5878741. Superseded (every run cancelled): 38.

Release notes that say a version was put back: neue-v1.2.20.

</details>

## Lessons

### 2026-12-08: a check that lived on one branch never met the code it checks on another

**What happened.** The Windows scripts job (build-app.yml, *Windows scripts*) was written on `claude/harness` against
main's scripts, which have no hold, no ceiling and wait by pid alone; there it said "not in this build" for those
scenarios, which was true. The scripts that have them were on `claude/operator-loop` (25a0314 and after), whose CI never
had the job (`claude/operator-loop` never contained f9ab0e02). They first met on the orchestrator's checkpoint 2 merge:
run 47983668939, 5 of 9 wrong. The scripts were right; the job was wrong, because the operator's review of G2 had
changed the wait to pid and image together, and the job's stand-in old build was another program. Neither branch could
have seen it alone.

**Fixed in** 0fdf7e77: the stand-in has the scripts' image, and a reused pid is held to the rule.

**The rule this asks for.** A check that guards another session's code reaches that code before it is reviewed, by one
of these, in this order of preference:

1. **CI before code.** A new CI job reaches `main` as its own slice (CI, tools and tests only: no release), and every
   build branch merges main. The operator branch would have run the job on its next merge of main, against its own
   scripts, an hour before checkpoint 2.
2. **Dispatch against a ref.** Until it is on main, the job can be run on the guarded branch's code by dispatch: a
   `windows-scripts.yml` with a `ref` input that exports the scripts from that ref's `:core` and runs this branch's
   harness. The orchestrator dispatches it on the guarded branch's head at each review.
3. **A floor, once the code lands.** "Not in this build" is honest only before the feature reaches main. After it does,
   the job's floor lists it (the hold, the ceiling, the wait by image, the manual script), and a build without it reads
   **wrong**, not "not in this build".

### 2026-12-08: a file a test writes beside its reports does not come back from the build cache

**What happened.** Run 48001603745 (the budgets, HD art and `CLAUDE.md` slices) took `:core:jvmTest` from Gradle's
build cache: nothing in `:core` had changed. The cache brings back a task's declared outputs, the test reports, but not
`core/build/windows-scripts/`, which `WindowsScriptsExportTest` writes and Gradle does not know about. The upload found
nothing and failed *Core tests*, and *Windows scripts* was skipped. Every other job passed. The job had passed before
only because each earlier run had changed `:core`.

**Fixed in** the commit that adds this entry: when the scripts are missing after the tests, that one test runs again
with `--rerun`, and the step fails if they are still missing.

**The rule this asks for.** A CI step that reads a file a test writes on the side checks for it and has it written
again, or the file is declared as the test task's output (in `app/`'s build files, which are not this branch's).
