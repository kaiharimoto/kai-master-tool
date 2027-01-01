# A night's work: goals, questions, rules, the report

Paths are under `rust/crates/`. How they began: `docs/IMPROVEMENTS.md` 122 and 123, and `docs/improve/`.
The numbers in brackets below are the ones they were planned by; 124 to 133 have no entry there.

**What it does.** Ai works on a deck while nobody is there. It works towards goals that the app judges, asks in a tray where it is unsure, is held to
rules made of its own mistakes, and leaves a report of what came of it. The app then plays the deck with what it knew before and with what it knows
now. All of it is the Rust app's own: there is no Kotlin answer to any of it, and its own tests are what hold it.

**One thought runs through every part: a file shows, and sets nothing going.** Whoever can write where a person's devices sync can write any
of these files. So what a yes does, what may be undone from a report and which goal a run takes up are asked of a second file that never leaves the
device, in `ai/run/`.

## The files that matter

| Part | Its rules | On the page | Kept in `<data>/ai/` |
| --- | --- | --- | --- |
| **Goals** (127): what is worked towards, and whether it moved | `neue-core/src/ai/goal/` | `neue-pages/src/goals.rs`, `tools/goals.rs` | `goals/<deck>.json`; set here: `run/goals.json` |
| **The tray**, *Your yes or no* (126) | `neue-core/src/ai/questions/` | `neue-pages/src/tray/` | `questions/<deck>.json`; done here: `run/questions.json` |
| **What is kept by itself** (126): only what the app would have written letter for letter | `neue-core/src/ai/crew/proven_alone.rs`, `playbook/own_line.rs` | `neue-pages/src/tray/writes.rs` | the crew's review |
| **Rules** (132): a mistake that code refuses the next time | `neue-core/src/ai/lint/` | `neue-pages/src/lint.rs`, `lint/`; `ai/again.rs` (*Never again*), `ai/memory/ruled.rs` (the list) | `rules/<deck>.json`, `rules/every-deck.json` |
| **The morning report** (129) | `neue-core/src/ai/report/night/` | made by `neue-ai/src/nights.rs`; shown by `neue-pages/src/nights/` | `nights/<deck>/<id>.json`; made here: `run/nights.json` |
| **Did the night help** (131): the search plays both sets of lines on the same hands | `neue-core/src/duel/matches/series/nights.rs`, `night_rest.rs` | `neue-pages/src/ai/nights.rs` | `brain/<deck>/nights.json`, never synced |
| **What is weak** (133): what was lost, counted | `neue-core/src/ai/better/weak.rs` | `neue-pages/src/ai/weak/`; off until turned on in Settings | nothing: counted as it is asked |
| **A skill's versions** (133) | `neue-core/src/ai/better/skill_versions.rs` | `neue-pages/src/ai/skill_files.rs`, **the one way a skill is written**; `ai/memory/versions.rs` | `better/skills/<name>/<id>.json` |
| **The computer kept awake** (123) and the seat beside the panel (127) | `neue-core/src/ai/crew/crew_awake.rs` | `neue-runs/src/awake.rs`; `neue-pages/src/ai/apart.rs` | `run/awake.json` |

A run on goals begins in [a crew's start dialog](crews.md). `goal/manager.rs` is its supervisor: after each answer of the orchestrator's it looks at
what is proven, writes what came of it and says what is next.

## Have Ai ask before something of yours is changed

1. A row in `KINDS`, `neue-pages/src/tray/deeds.rs`: its stored name, what it says, does and undoes, and what a no does if the change stands until
   the person has spoken. `tray/ruling.rs` is a short one to copy: `ROW`, and `asks`, which files the question by `super::hold`.
2. **What it says is worked out by code** from the change itself, as a `Reading`: the app's words are `&'static str`, and everything else goes in by
   `quotes`. The compiler refuses a model's words as the app's.
3. **What stands is compared first.** The deck may have moved since the question was asked: then nothing is done, and it says so.
4. The key in the change's `Deed` is what makes two questions one. A no holds for that key in any words, for good.
5. `cargo test -p neue-pages --lib tray && cargo test -p neue-pages --test tray`, and a test of your own like `--test siding_questions`.

## Hold one more of Ai's doors to the rules

A tool through which Ai writes about a deck asks `lint::of(app, deck)`, tells it what the person said in this conversation (`hears`), makes a `Claim` of
what it is about to write, and asks `asks(app, &claim)` **last**, once every other check let it through: so what a rule refuses, it alone refused, and
it can be given back when the rule is turned off. `keep` writes that down. Its name joins `DOORS` in `neue-pages/src/lint.rs`. `tools/memory.rs` is the shortest
example.

A rule has one of five forms (`lint/rule.rs`, `FORMS`). A narrower meaning for one is a new form with a new name: an older version would go on refusing
by the old one. **In doubt a form refuses nothing.**

## Tell something more in the report

`report/night/taking.rs` reads it out of the record it is in, with the record's place; `telling.rs` has the words. A new part joins `PARTS` in
`report.rs`: a version that does not know it says that there is something newer, and counts it. A number a record does not have is not in the
report. A new kind of record has a line in `Place::file`, so that the report can say where it is from.

A line that was taken back says whose hand it was where its record does (`Line::by`, `why`), and `playbook_search` tells the person's own Ai the same (`nights::taken_back`). What Claude undoes is
never read as the person's own no.

## What breaks when done wrong

- **Something in one of these files believed.** A question with a yes in it, a goal marked done, a report with an Undo: each may have come from
  elsewhere. Ask the file in `ai/run/`.
- **A goal moved by what Ai says of its work**, a ticked plan or a count of entries. Only what the app compared or ran is proven (`goal/needs.rs`).
- **Something answered, kept or turned off by anything but the person's own controls.** `neue-pages --test tray`
  (`only_the_persons_own_controls_answer`) and `--test lint` (`no_tool_and_no_action_sets_a_rules_hand`) read the sources for it.
- **What does not read taken for nothing**: no goal is judged by it, no rule is held to be gone, and the report says so.
- **One of a night's records told twice or never.** How far each was told is written before the report is, by the record's number and never by the
  clock.
- **A list of allowed words for what goes in by itself.** Words that are each allowed can still say something false together. The app writes its own
  sentence, and Ai's goes in where it is that one.
- **A night's games counted as anybody's own.** They stay in their one file, and are no duel's record.
- **A new store left out**: each of these goes with its deck and by Forget everything (`neue-core/src/ai/deck_learning.rs`), is joined line by line where
  two devices write it, and is a row of the stores' list. [Add a file](storage.md#add-a-file) has every step.

Its tests: in `neue-core/tests/` `goal`, `questions`, `proven_alone`, `own_line`, `lint`, `nights`, `night_series`, `night_rest`, `weak`,
`skill_versions`; in `neue-ai/tests/` `nights`; in `neue-pages/tests/` `tray`, `siding_questions`, `lint`, `nights`, `ai_nights`, `ai_weak`,
`ai_skills`; and in `neue-runs`, by `cargo test -p neue-runs`, whole nights with a model that lies and ticks every box (`goals_tests`,
`whole_night_tests`, `proving_tests`, `beside_tests`).
