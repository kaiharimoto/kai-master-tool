# The fleet: many sessions at once, until Monday 28 December 2026, 18:00 UTC

kai asked for this on 23 December 2026: up to twenty-three cloud sessions, thirty at the most, working at once. This page is
what every one of them follows. A session may stop at any moment without warning, so **what is not pushed is lost**.

## Who does what

| Part | Sessions | What they do | Branches |
| --- | --- | --- | --- |
| The lead | 1 | Hands out work, merges, watches CI, keeps the plan | `claude/lucid-franklin-yc4auk`, `main` |
| Builders | 8 | Port the slices left in [REMAINING](../rust/REMAINING.md), one after another | `rust-work/<slice>` |
| Reviewers | 2 | Read finished slices beside Kotlin and run every check on them | `review/<a or b>` |
| Bug hunters | 4 | Look for faults in the Rust code already merged | `hunt/<area>` |
| Improvers | 4 | Two pairs, a builder and a critic each, on [IMPROVEMENTS](../IMPROVEMENTS.md) and the redesigns | `improve/<name>` |
| Usability | 3 | Use Neue as a stranger would, on the desktop and the phone, and redesign what stops them | `usability/<workflow>` |
| Release | 2 | Security and privacy; installs, updates, moving data, slower devices and crash reports | `release-prep/<name>` |

**The rewrite comes first and keeps matching Kotlin.** Improvements and redesigns stay on their own branches until it is
complete. They are built on the Rust code, never in Kotlin. Where one makes Rust differ from Kotlin on purpose, its note
names the lanes that will move.

## Rules for every session

- **Push early and often**, to your own branch only: each piece as soon as it stands, and work in hand at least every half
  hour of work (a commit that says so is fine). Nobody but the lead pushes to `claude/lucid-franklin-yc4auk` or `main`,
  opens a pull request, starts a workflow or makes a release.
- **Keep a handoff note**, `docs/rust/handoff/<your branch, with a dash for the slash>.md`, ten to twenty lines, pushed with
  each piece: what is done, what is in hand, the next step, which checks ran and what they said, and what was decided. It
  is written for a session that knows nothing and starts from it.
- **If you were stopped and start again**, read your note and `git log`, and go on from there.
- **Leave these to kai**: launching to the public, opening accounts, spending money, and anything that could delete kai's
  data. Do not use tools that reach kai's computer, kai's cloud storage or kai's other accounts, even if you have them.
- **Nobody answers questions.** Decide what you can, take the smaller choice, and write the decision in your note. For what
  only kai can settle, tell the lead with your recommendation, leave that step undone, and go on with other work.
- **The repository is public.**
  - Only made-up cards, decks, art and names go in it. No real card's name, passcode or picture, no person's name or words,
    no address, key or token, and no model's name in a commit.
  - A fault that someone could use against the people who run the app goes to the lead in a message, not in a file, until it
    is fixed. A key found anywhere is told by its place and its kind, never by its value.
- **Messages to the lead are short**: fifteen lines at the most, when a piece is ready, when you are blocked, or for a
  serious fault. The details go in your note. No "still working" messages.
- **Who changes what Kotlin says asks its recordings before pushing**: `tools/rewrite/neue-tests.sh '*CrewFixtureTest'
  '*BuilderFixtureTest' '*PageFixtureTest' '*ToolsFixtureTest'`. Where one fails by your change, say so to the lead, who has Kotlin write
  it again: Rust's test against an old recording fails for everybody after you.
- **Whoever changes a line of `neue-core` or `neue-pages` asks `cargo test -p neue-lanes --test stale` before pushing**: a planted mistake may name that line, and is found nowhere else until
  GitHub plants it. It takes a moment once built.
- **Spend with care.** Read what you need, keep command output short, run one heavy check at a time, and start no agents of
  your own unless your brief says so. When your work is done and nothing useful is left in your part, say so and stop. Do
  not make up work.
- Everything in [WORKERS](../rust/WORKERS.md) that is about code, tests and commits is for every session.

## How a slice gets in

1. A builder finishes a slice, merges the lead's newest branch into its own, runs the short checks, pushes, and reports to
   its reviewer and to the lead. It takes its next slice at once.
2. The reviewer reads the port beside Kotlin, plants small mistakes, and sends each fault to the builder, who fixes it on the
   same branch before going on.
3. When it is clean, the reviewer merges it on top of the lead's newest commit, has Kotlin write its answers, runs
   [the whole gate](../../tools/rewrite/gate.sh) and pushes the result to `review/<a or b>`. The message to the lead names the
   commit and what the gate said.
4. The lead merges it, pushes, and watches CI. `main` moves only to a commit CI passed.

If finished slices wait for review, other sessions are moved to reviewing before new slices are handed out.

## What is paused first

If the week's allowance runs low, the improvement pairs stop first and the bug hunters next. The rewrite never waits for
either. A paused session has its note and its branch pushed, and goes on from them when it is told to.
