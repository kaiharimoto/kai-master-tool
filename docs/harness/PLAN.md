# The harness: how the work on this app is run

kai, 2026-12-08: "start autonomous improvement on the harness side of things … really make our output and process
efficient and accurate". This is the harness Claude works in (instructions, CI, sessions, the operator), not Ai's
harness inside the app (`core/ai`), which is separate work on kai's word.

It runs under `docs/AUTONOMY.md`. A5 holds: nothing here widens a permission, a budget or a scope. A8 holds: every
change names the problem it fixes and where it was seen.

## Measures (A1, A2: not written by the loop, and paired)

Counted weekly from GitHub and kai's log, by a script, never by a session's word. Baseline: the week to 2026-12-08.

| Measure | Paired with | Source |
|---|---|---|
| Defects first seen on kai's PC, not in CI | Defects CI caught before a release | release notes, `desk_crashes`, this log |
| CI re-runs per green SHA | Flaky tests fixed (not retried) | Actions API |
| Decisions that reached a session late or not at all | Rework commits that undo a slice | session reports, git |
| Findings per independent review | Findings that were wrong | review reports |
| Minutes from push to a verdict a person can trust | Releases rolled back | Actions API, `operator/update.log` |

## Work, in order

1. **Decisions in force** (`DECISIONS.md`). Done 2026-12-08. Problem: twelve messages reached a session two and a
   half hours late and it built in the wrong order.
2. **kai's real configurations in CI.** Problem: rest was held to 0 "on every page" and never with Chessy, at 240 Hz
   or minimized, which is kai's desk (1.2.20, 2026-12-08). One list, `tools/configs/kai.json`, of the states kai's PC
   is really in, refreshed from what the operator reads there; the studio's budgets and soaks run each entry. The
   performance session owns the Chessy rest shots themselves; this owns the list and the mechanism that runs it.
3. **A real Windows machine in CI** (IMPROVEMENTS #36). Problem: the update scripts, the lock and the keeper are
   tested as text only; `timeout` needing a console shipped in 1.2.19 and rolled kai's update back.
4. **Pictures a reviewer can afford.** Problem: a studio shot takes four minutes, so a slice was accepted unseen.
   CI posts a contact sheet of changed shots against the last release for every `claude/**` push that touches a look.
5. **The measures' script** and a weekly line in `docs/harness/LOG.md`.
6. **`CLAUDE.md` in two** (after checkpoint 2 is on `main`). Problem: 1,500 lines, part rulebook, part history; every
   session reads all of it. Moves only, checked mechanically (every line of the old file exists in the new set). A
   rule held only by prose stays in the file that is loaded; history moves to `docs/`.
7. **A session that restarts loses nothing.** Problem: a container restart on 2026-12-08 dropped a running watcher.
   The orchestrator's state (sessions, SHAs, runs, what is owed) lives in a file a check-in rewrites.

## Not this work

Permissions, allowlists, hooks and the cloud environment's settings (#34) are kai's by hand.
