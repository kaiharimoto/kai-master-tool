# kai's configurations in CI

The harness's plan, item 2. **The problem** (A8): the studio held every page to 0 frames a second at rest, and passed,
while kai's PC drew 235 frames a second with the window visible and 63 minimised on 1.2.20 (DECISIONS.md, 2026-12-08).
The studio measured states kai's PC is never in: Ai's panel showing a sample conversation, the window focused, no work
in hand, no display rate. The Windows soak ran a fresh install with no deck, Ai's face and no panel.

## The list

`tools/configs/kai.json` is one list of the states kai's PC is really in. Each entry says:

- the state in words, and where it was seen (`seen`);
- where the pointer was last and how it left (`pointer`: `never`, `inside` at x, y, or `leftVia` x, y). A state is not
  only a page and a persona: 1.2.20 drew 235 frames a second because the pointer left the window while the cursor was
  snapping to a card (the performance session, 2026-12-08);
- its forms, at least one:
  - **studio**: flags added to the list's base, which is kai's window as read on the desk (the Builder maximised,
    interface scale 1.25, Ink, groups Fitted, a card selected, Chessy docked with an empty chat). Its size, 2560×1380 at
    125 %, is an inference, not a reading: desk_prefs gives the maximised window as 2048×1104 dp, which is the work area of
    a 2560×1440 display at 125 % above the taskbar. Frame budgets there are 570/600 ms and 120 MB, about twice the
    largest of three CI readings (runs 47973471452, 47976189113, 47986991246), since runners differ by about 1.7 times.
    `groups` stays on although desk_prefs reads `groupsPanel` false, on the 2026-12-07 screenshot's word;
  - **tests**: jvm tests by class name, held by the job that runs their module's tests. A display's rate (60, 144,
    240 Hz) is a test's, on a vsync grid: the studio's frames are bound by its software raster;
  - **soak**: the window (`normal`, `unfocused`, `minimized`), for a crew soak how many crews run (`crews`, perf's
    `SoakCrews` against a stand-in for DeepSeek on the runner), and the soak's own budget (private bytes' growth, frames a
    minute at rest by the median and, where set, at most in any minute, and the faces and page the app's minute line
    must name, so a soak in the wrong state fails);
- its budget, inline, with the reason for each number (`budgetWhy`). Its keys are whatever `tools/budgets.py` holds (read
  from its `CHECKS`, so a check perf adds, like `parkedRestFps`, is one an entry may use at once), and `awakeFps`, held
  by `kai.py` after it.

**Against the same run** (IMPROVEMENTS #51). On one runner image the entries read 153–170 ms medians in run
48001603745 and 440–457 ms in 48007393004 with nothing changed in the app between them: the runner. So the job also
shoots `reference`, the builder at kai's raster with the studio's defaults (no groups, no Ai panel, no selection, the
paper theme), first and last, and reads each entry's median as a multiple of the two shots' mean. That multiple is what
kai's configuration costs over the plain page, whatever the runner. p95 is not a ratio: of 30 frames it is the
second-worst, so one stray frame moves it by half (kai-desk-parked read 1.54 times the reference at p95 and 1.11 at the
median in run 48040632409); it is held only by the absolute 600 ms. The two shots' distance from each other says
whether the runner held its speed; past 1.25 times the summary says the ratios are less sure. The median's limit is
1.46: the largest of three runs' readings times 1.25 (kai-pointer-left-card, 1.167 in run 48040632409; the runs are
named in `ratio.from`, and each run's reading is `kai-ratios.json` in its *kai-configs* artifact). The three references
read 143.8 to 264.5 ms and the entries 0.97 to 1.17 times them. `check` refuses a limit set from fewer than three
readings. The absolute budgets above stay as a loose ceiling.

Where the pointer was maps to the studio as `--park=x,y` (inside, left still: Compose's synthetic moves are not input)
and `--leave=x,y` (out of the window there, two frames after arriving).

`observed` is kai's desk as last read, with its source. `check` fails when the list stops shooting what kai's desk shows
(persona, theme, arrangement, interface scale, the panel), and warns when the reading is over 14 days old. A session with the operator
refreshes it: save `desk_status`'s text and `desk_prefs`' JSON to files, then `tools/configs/kai.py observe --status F
--prefs F` and commit.
Only the fields the list keeps are written (os, renderer, page, display, theme, scale, foil, the slides' autoplay, arrangement, persona, panel);
the reading files stay out of the repository, which is public (DECISIONS.md 2026-12-08).

## What runs it

| Where | When | What |
|---|---|---|
| build-app.yml, job *kai's configurations* | every push that builds | the list's tests and check; the reference shot first and last, each ready studio form shot with `--measure` between them, held by `tools/budgets.py` to its own budget and by `kai.py` to its ratio to the reference |
| the job that runs a module's tests (*Neue Master Tool* for `:neue`, *Core tests* for `:core`) | every push that builds | each named test; `check` fails a name no test source declares, or one switched off with `@Ignore` |
| build-app.yml dispatched with `soak` = `kai` (or `kai:<id>,<id>` for those entries alone) | by hand (Windows minutes bill double) | each ready soak form on `windows-latest`: a first start makes the database, the deck and preferences are seeded (`kai.py seed`), the real cursor goes where the entry's pointer went and the window into its state (`tools/configs/windows.ps1`), it is sampled, and held to its budget and its claimed state (`kai.py soak-verdict`) |

## Waiting, and starting by itself

A form that needs what the studio, the soak or another branch cannot do yet names the need (`needs` in the list: what,
who, and what shows it met: a pattern in the studio's sources, or a pattern in (or, with `absent`, gone from) the files
of a glob). It does not run, and the job's summary says what it waits on and who would build it. When a commit makes
the need met (perf's `--rest=away` reaching `main`, `Ambient.held` removed, `CursorRestTest` written), the form runs on
the next push with no edit to the list. A glob that matches no file is never met, so a moved file never reads as a
removed line. A need with `blocks: false` does not hold a form back; its `adds` flags join once it is met (the foil off,
as kai has it), and until then the summary says the form runs without it.

`check` fails:

- an entry with no budget, a budget key `tools/budgets.py` does not hold, or frames at rest allowed without a reason;
- an entry that does not say where the pointer was;
- a named test no test source declares (unless a waiting need names it), or one switched off;
- a soak form with no budget;
- a flag the studio does not read and no waiting need names (`shoot.sh` passes unknown flags on and the studio ignores
  them: a pass with nothing tested);
- a list that no longer matches kai's desk as last read.

`tools/configs/test_kai.py` holds each of those failures, the seeding and the soak's verdict.

## Adding a state

Add an entry with its `seen` and its budget. If the studio cannot put the app in that state, add a need with the pattern
that will show it met, and say who would build it. Change a budget only with a reason in the commit.
