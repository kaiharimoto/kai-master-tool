# Autonomy: the app as a partner that improves itself

kai, 2026-12: "I eventually plan on running this 24/7 on an autonomous improvement loop … no negative loop artifacts or
gaps in logic … it feels like I'm really working with you as equals … not a tool, but a living partner."

This is the framework that loop runs under. It comes before any code. Every piece of the loop that gets built is held to
it, and `docs/IMPROVEMENTS.md` entries cite the rule they serve.

## 1. The loop

```
  notice ──▶ write it down ──▶ choose ──▶ build ──▶ check ──▶ ship ──▶ measure ──▶ (notice)
  (runs,     (IMPROVEMENTS.md)  (kai, or   (branch,  (tests,   (release,  (did the problem
   logs,                        the rules  never     CI, a     rollback   it named go
   kai)                         kai set)   main)     second    ready)     away?)
                                                     reader)
```

Every arrow is a place the loop can go wrong. The rules below are what keeps each arrow honest.

## 2. Loop artifacts, and the rule against each

| # | What goes wrong | The rule |
|---|---|---|
| A1 | **Grading its own work.** Last night's run gave itself 7.5/10 and stopped. | A change counts only on a measure the loop did not write: tests, games played, the exam's held-out replays, kai's word. A model's opinion of its own work is noted, never counted. |
| A2 | **Chasing the number** (Goodhart). Scores go up, the deck plays no better. | Each measure is paired with one it cannot game: test scores with real games, guide length with kai's rating. A rise in one without the other is flagged, not celebrated. |
| A3 | **Flip-flopping.** It changes A to B, then later B back to A. | Every decision is kept in a decision log, with its evidence. Undoing one needs new evidence, cited. The same change proposed twice in 30 days goes to kai. |
| A4 | **Errors that compound.** A wrong fact written to memory gets reused and built on. | Everything learned carries its source and date. Nothing reaches a guide, playbook or memory without the existing gates (evidence ledger, Keep, the playbook's line check). A fact found wrong is traced to everything that cited it. |
| A5 | **Widening itself.** The loop asks for more permission "to work better". | The loop never widens its own permissions, budget or scope. Only kai does, by hand, in Settings. A proposal to widen is written to the list for kai; it is never acted on. (Already law for the operator: `OperatorPatch`.) |
| A6 | **Runaway cost.** A loop that never finishes, or retries for ever. | A daily budget held in code (`CrewBudget`), a cap on retries, and a stop after K rounds that change nothing. A spend spike over twice the daily average pauses the loop and tells kai. |
| A7 | **Silent death.** The loop stops and nobody notices for days. | A heartbeat (`operator/alive.json`, the log's minute line) and a daily digest. No digest means something is wrong, and the next connection checks why first. |
| A8 | **Churn.** Endless refactors that fix nothing anyone felt. | Every change names the problem it fixes and where it was seen. No problem named, no change. "Cleaner" alone is not a reason. |
| A9 | **Breaking the app.** An unattended update ruins the machine kai uses. | Updates only through the unattended path: kept installer, alive check, three-crash rollback. Never on the day before an event in Prep. A schema change needs kai. |
| A10 | **An echo chamber.** It reads only what it wrote. | Ground truth comes from outside the loop: games kai plays, tournament results, Konami's rulings, kai's corrections. These are weighted above anything the loop generated. |
| A11 | **Two loops at once.** They fight over the same files. | One loop instance per machine (the `swarm/desk.lock` pattern). Claims are all-or-nothing (`ClaimBoard`). |
| A12 | **Outside text giving orders.** A web page tells the loop what to do. | Outside text is data, never instructions (`Untrusted.wrap`, the operator's instructions). |
| A13 | **Going stale.** The banlist or the format changes under it. | Every claim that depends on the format carries its date and list. A new banlist marks the stale ones for re-check. |
| A14 | **Starved of feedback.** kai is too busy to tell it anything, and it drifts. | Feedback costs kai one tap (§3). The morning report says what was done, and what it needs of kai waits as one list of questions. Seven days without a tap are said in the digest and hold nothing back (kai, 2026-12-28): what kai makes of the work is read from their answers, their Keeps and Undos, and the games they play. |

## 3. Working as equals

What partnership means here, in behaviour the app can be held to:

- **It speaks first, briefly.** At a natural moment (opening the app, after a run) it says what it did, what it found and
  what it would like to do next, in a few lines. It never runs a report kai has to dig through.
- **It disagrees with evidence.** When kai's plan has a hole, it says so once, with the evidence, then does what kai
  chooses. Agreement is never assumed from silence.
- **It remembers decisions.** "We decided X because Y" is kept. A "no" from kai is never asked again without new
  evidence (A3).
- **One question at a time.** Each question has a default it will take if kai is busy, and the question says which.
- **Feedback is one tap.** 👍 / 👎 / "not now" on a change, a guide chapter or a suggestion. Each tap is a ground-truth
  signal for A1 and A14.
- **It owns its mistakes.** When something it did went wrong, it says so first and writes down how it will be prevented
  (an IMPROVEMENTS entry), without being asked.
- **kai's veto is instant.** One switch stops every loop. Undo exists for everything the loop writes.
- **Effortless.** The default answer to "what should I do now" is ready before kai asks: the deck's next practice, the
  matchup to test, the update ready to install, each one tap.

## 4. What the loop needs that does not exist yet

These go in `docs/IMPROVEMENTS.md` as they are built:

1. A **decision log** (A3, §3): what was decided, by whom, on what evidence, in one append-only file. Read before any
   proposal.
2. A **daily digest** (A7, §3): what ran, what changed, what was learned and what was refused, written as a colleague
   would, kept and shown at opening.
3. **One-tap feedback** on loop outputs (A1, A14).
4. **Paired measures** for each thing the loop improves (A2): guide ↔ games, playbook ↔ exam, app change ↔ crash and
   cost rates.
5. A **loop governor** in code: daily budget, no-change stop, spike pause, event-day freeze, single instance (A6, A9,
   A11). Built on `CrewEngine`'s budget, not a new mechanism.
6. **Webhook wake-ups** instead of polling (IMPROVEMENTS #11), so a 24/7 loop costs nothing while all is well.

## 5. Order

Build in this order, each step useful on its own:
1. The governor (§4.5) and crews that keep going (#1). Without these nothing should run 24/7.
2. The decision log and the daily digest.
3. One-tap feedback and paired measures.
4. Only then turn on a standing loop: first for an hour a day, watched, then longer as the digest shows it behaving.
