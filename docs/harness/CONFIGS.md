# kai's configurations in CI

The harness's plan, item 2. **The problem** (A8): the studio held every page to 0 frames a second at rest, and passed,
while kai's PC drew 235 frames a second with the window visible and 63 minimised on 1.2.20 (DECISIONS.md, 2026-12-08).
The studio measured states kai's PC is never in: Ai's panel showing a sample conversation, the window focused, no work
in hand, no display rate. The Windows soak ran a fresh install with no deck, Ai's face and no panel.

## The list

`tools/configs/kai.json` is one list of the states kai's PC is really in. Each entry says:

- the state in words, and where it was seen (`seen`);
- its studio form: the flags added to the list's base (kai's look: Builder, Ink, groups Fitted, a card selected, Chessy
  docked with an empty chat);
- its budget, inline, with the reason for each number (`budgetWhy`);
- its soak form: the window (`normal`, `unfocused`, `minimized`) and the soak's own budget (private bytes' growth, frames
  a minute at rest, and the faces and page the app's minute line must name, so a soak in the wrong state fails).

`observed` is kai's desk as last read, with its source. `check` fails when the list stops shooting what kai's desk shows
(persona, theme, arrangement, the panel), and warns when the reading is over 14 days old. A session with the operator
refreshes it: save `desk_status`'s text and `desk_prefs`' JSON to files, then `tools/configs/kai.py observe --status F
--prefs F` and commit.
Only the fields the list keeps are written (os, renderer, page, display rate, theme, arrangement, persona, panel);
the reading files stay out of the repository, which is public (DECISIONS.md 2026-12-08).

## What runs it

| Where | When | What |
|---|---|---|
| build-app.yml, job *kai's configurations* | every push that builds | the list's tests and check; each ready entry shot by the studio with `--measure`, held by `tools/budgets.py` to its own budget |
| build-app.yml dispatched with `soak` = `kai` | by hand (Windows minutes bill double) | each ready soak form on `windows-latest`: a first start makes the database, the deck and preferences are seeded (`kai.py seed`), the window is put in its state (`tools/configs/windows.ps1`), sampled, and held to its budget (`kai.py soak-verdict`) |

## Waiting, and starting by itself

An entry that needs what the studio or the soak cannot do yet names the need (`needs` in the list: what, who, and a
pattern over the studio's sources that shows it met). It does not run, and the job's summary says what it waits on and
who would build it. When a commit makes the pattern match (perf's `--rest=away` reaching `main`, say), the entry runs on
the next push with no edit to the list. `hz` does not block: until the studio paces frames at a display's rate, an entry
runs at the studio's own pace and the summary says so.

`check` fails:

- an entry with no budget, a budget key `tools/budgets.py` does not hold, or frames at rest allowed without a reason;
- a soak form with no budget;
- a flag the studio does not read and no waiting need names (`shoot.sh` passes unknown flags on and the studio ignores
  them: a pass with nothing tested);
- a list that no longer matches kai's desk as last read.

`tools/configs/test_kai.py` holds each of those failures, the seeding and the soak's verdict.

## Adding a state

Add an entry with its `seen` and its budget. If the studio cannot put the app in that state, add a need with the pattern
that will show it met, and say who would build it. Change a budget only with a reason in the commit.
