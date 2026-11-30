# Phase W: the deck's workspace, Ai's brain for a deck

**kai's words (2026-11-30):** "Create a logical system that would work best for an AI to learn a deck and organize its
information best, as well as to create new insights. An AI should also be able to run tools and create its own scripts,
agents, and code to compartmentalize and execute game logic for problem solving, unique to each deck. I want it to be a
true workspace/brain, not just a markdown. Also a REM-sleep-like function where we do sweeps on the workspace to make it
more compact but not degraded — redundancies and unimportant info, etc."

**Status: design, red-teamed, waiting for kai's go-ahead.** Nothing here is built. It builds on wave 1 (branch
`claude/lucid-franklin-yc4auk`, §14) and starts only once that has landed on `main`.

**Why now.** The app already holds every part a brain needs, but as separate stores that do not know each other:
- the guide (prose) and the playbook (typed entries);
- the evidence ledger (numbers with proofs);
- the exam, the course notes, the session reports, the duel records, Shootout's trials and the misplay reviews;
- Ai World (code in a sandbox, and the instruments);
- the effects engine with its goldfish, Mapper, puzzles and search.

The red team of 2026-11-30 found the gap between them: **nothing Ai learns is checked against the game.** A playbook line
is never run on the engine, "verified" is whatever the model types, and the search never reads what Ai learned. Research
is plain on this: without an outside signal, a model correcting itself does not get better (`AI-INTELLIGENCE.md` §2,
Huang et al.). So Phase W joins the stores into one workspace for each deck, where:
- every item says where it came from;
- an item is raised only by a check the app runs;
- code Ai writes is tested before it is kept;
- the sweep that tidies the workspace proves it lost nothing.

**What is not changing.**
- The guide stays the plan and the playbook stays the detail.
- The engine plays only the scripts the person asked for (Phase D's decision). An unwritten card is inert, and an item
  that needs one is *uncheckable*, said so, never guessed.
- Hidden is hidden. A workspace never holds a held-out exam replay, and the table reads it through the seat's own view.
- Code computes; the model proposes (ROADMAP §2, rule 1).

---

## 1. What "done" means

| kai's words | Exactly |
|---|---|
| "learn a deck and organize its information best" | Each deck has one **workspace**, in four layers: sources, episodes, knowledge and code (§3). Every item has a stable id, says where it came from (provenance), links to the items it uses, refines, contradicts or replaces, and has a verification state. The guide, the playbook, the ledger and the deck's episodes are its layers, not copies beside it. |
| "create new insights" | **Hypotheses** are mined by code from patterns across episodes and worded by Ai. Each is registered with its test fixed *before* it runs (the instrument or engine run, the metric, the threshold and the seeds), and corrected for many tests at once (Holm). An insight enters the knowledge layer only when its own experiment supports it, and it is kept with that run and its seed (§6). |
| "run tools and create its own scripts, agents, and code … unique to each deck" | Each deck has a **code library**: JavaScript packages with tests, run in Ai World's sandbox and mounted into any world scoped to that deck. A package enters the library only once the app has run its tests (deterministic, and with mutants killed) and a critic has passed it, as in Voyager. Code produces typed data (an end-board target, a hand classifier, an opponent prior), which the app checks before any engine reads it. **Agents** are recipes: a prompt, a subset of the look-only tools, and the library code they may call (§5). |
| "a true workspace/brain, not just a markdown" | The knowledge is typed data with ids, links and states, read by code: the table's retrieval, the search's move ordering, the checks and the sweep. The markdown is a view drawn from it. |
| "REM-sleep … compact but not degraded" | **Sleep** (§8) is a sweep run on demand or when suggested. It: re-checks what a deck change made stale; finds near-duplicates by code and merges them; cools the unimportant; archives what is contradicted or replaced; and moves detail out of the guide. It proves "not degraded" by invariants code holds (no verified fact, source or proof lost) and by **probes fixed before it begins**, which must score no worse after. It runs in resumable parts within a budget. Every change is in a changeset, and the person can keep or undo each one. |

---

## 2. What it stands on, and what is missing

**Built** (surveyed 2026-11-30):
- **The playbook** (`core/ai/playbook`):
  - kinds LINE, DECISION, CARD, MATCHUP, PRINCIPLE and RULING, with sources;
  - `PlaybookEdits` (refusals, a merge that keeps every field, ids never reused);
  - `PlaybookSearch.relevant` (fit by card names);
  - stored as `ai/playbooks/<deck>.json`.
- **The guide**: `MemoryKind.GUIDE` with labels, `MemoryBudget.pick` and `GuideRewrite`.
- **The evidence ledger** (`Ledger`, `Proof` with the deck print and the effects library, STALE/CONTRADICTED,
  `recheckGuide`).
- **Episodes**:
  - exams (`ai/exams/<deck>.json`);
  - courses (`ai/courses/<id>/`: notes, pages, replays);
  - session reports (`ai/reports/<deck>.json`);
  - duel records (`duel/records/`);
  - misplay reviews (`duel/coach/`);
  - Shootout logs (`shootout/<deck>/`);
  - predictions.
- **Ai World**:
  - Rhino 1.7.15, shut in (`ClassShutter` refuses every class, safe standard objects, instruction, time and heap
    limits);
  - Python on the desk only, off until the person allows it;
  - `WorldApi`, the `ygo.*` prelude, `ygo.use(path)` for a world's `lib/`;
  - `WorldMount`, which shares `<data>/effects/` into every world at `lib/effects/`;
  - the instruments and their standard (`Instruments.GUIDE`).
- **The engine**:
  - `GoldfishPlan` plays a combo given by card names over dealt hands and checks an `EndBoard` target (`BoardCond`);
  - `MapReplay` replays a Mapper line;
  - `MapPuzzles.of` turns any shown game, a replay step included, into a puzzle;
  - `PuzzleSolve` / `TurnSolve` / `Regret` / `Review.judge`;
  - `MapSearch` takes a `MovePrior` that may only reorder;
  - `FxTrust.library`, a fingerprint of the trusted scripts;
  - `DeckCoverage`, which says which cards play.
- **Measurement**:
  - `VersionCompare` and `Paired` (Newcombe intervals, exact McNemar);
  - `MatchSeries` (paired best-of-three);
  - the ladder (`LadderGate`, the bench decks only);
  - `EvalSet`s graded by code;
  - Brier scores for predictions.
- **The harness**:
  - `AgentLoop`;
  - `delegate` and `FactCheck` (look-only helper loops, traced);
  - `AiModes`, `ToolTiers`, `Untrusted.wrap`, `tracedFor` and `Background.scope`.

**Missing, and where each is built:**

| Gap | Built in |
|---|---|
| No one list of what a deck's learning is. Deleting a deck leaves `ai/exams/<deck>*.json` and its courses. The Library's `deckPaths` omits the playbook. `forgetEverything` omits exams, courses and proposals. | W.1: `DeckLearning`, one list read by delete, copy, the Library, forget and the workspace. |
| Guide entries have no ids. The ledger keys proofs by the entry's exact text, so any rewording (Refactor, a merge, a sweep) drops the proof. | W.1: `ItemId`s for guide entries (a sidecar), and the ledger read by id with the text as a fallback. |
| The review is only Undo all or Keep (`ReviewDialog`). `MemoryReview.revert` can undo entry by entry, but nothing in the interface offers it. | W.1: a per-change review, which the sweep needs too. |
| **The playbook syncs newer-wins** (`Sync.rule` falls to `NEWER` for `ai/playbooks/*.json`). A study on the desk and a duel note on the tablet: one side's entries are lost. | W.1: `ConflictRule.PLAYBOOK`, which merges by entry id and revision, as `PREDICTIONS` does. |
| "Verified" is typed by the model. | W.1 reads it from check records (absorbing wave 1's effective confidence); W.2 adds the checks that can raise it. |
| Playbook lines never run on the engine, and the search never reads the playbook. | W.2: line checks through `GoldfishPlan`; W.5: verified lines as a move ordering for the search. |
| Worlds are not per deck (`scope` is a free tag). Scripts have no tests. The only lasting script store is a world's `lib/`. | W.4: the deck's code library, its test harness and admission. |
| Nothing mines episodes for patterns, and nothing runs a fixed-in-advance test of an idea. | W.5: hypotheses and experiments. |
| Consolidate, Refactor guide and `Compaction` tidy, but by hand, unmeasured and partly irreversible. | W.3: Sleep. |
| Nothing measures whether what Ai learned makes it play better. The exam grades agreement with the author only, and has no empty-playbook baseline. | W.1 baseline (wave 1's exam fixes) and W.6. |

**The ceiling, said everywhere.** An engine check is as good as the scripts. A deck with 18 of 30 cards written can check
only the lines those 18 play. Every state in the workspace says what share of the deck could be checked
(`DeckCoverage`). "Uncheckable: needs Ash Blossom, not written" is a true and useful answer.

---

## 3. The workspace

### 3.1 The four layers

| Layer | What it holds | Where it lives | Who writes |
|---|---|---|---|
| **Sources** | What was read or said: course pages and notes, replays (raw), videos' transcripts, web pages, the person's words in Fine Tuning. | Where they are today (`ai/courses/…`, `replays/…`, sessions). The workspace holds **references**, never copies. | The study, the person. |
| **Episodes** | What happened: duels (records), Ai vs Ai and series, exam sittings, goldfish and Mapper runs, Shootout sessions, misplay reviews, session reports, experiments. | Where they are today. The workspace keeps an **index** (`episodes.jsonl`): id, kind, time, deck print, the cards it touched and a pointer. | The app, never Ai. |
| **Knowledge** | What Ai believes: the guide (the plan), the playbook (lines, decisions, cards, matchups, principles, rulings), the deck's insights (supported hypotheses), and the links between them. | `guides/<deck>.md` and `playbooks/<deck>.json` as today. New: `brain/<deck>/items.json` (ids for guide entries, plus the state, links and use counts of every item) and `brain/<deck>/hypotheses.json`. | Ai through tools (refused if too thin), the person, and Sleep. |
| **Code** | What Ai can run: packages of JavaScript with tests, kinds `instrument`, `evaluator`, `classifier`, `prior`, `target` and `agent`. | `brain/<deck>/code/<name>/v<n>.json`, immutable, one file a version (§5). Mounted read-only at `lib/deck/` in a world scoped to the deck. | Ai proposes; the app admits. |

**Why references, not copies.** The stores outside are synced, backed up and deleted with the deck today, and older
builds read them. A workspace that copied them would double the data and drift from it. The workspace is the index, the
states and the links over stores that stay where they are.

### 3.2 An item

Every piece of knowledge is an **item**, a view over one entry in the store that owns it:

```
Item(
  id,           // "p:line-12" (playbook), "g:7f3a…" (guide entry), "h:4" (hypothesis), "c:openers@3" (code)
  layer, kind,
  cards,        // canonical card ids, resolved on write (wave 1's resolution, by CardIdentity)
  provenance,   // List<Source>: course § / replay game-turn / the person / first principles / experiment id / episode id
  links,        // List<Link(to: id, rel)>, rel ∈ uses, refines, contradicts, supersedes, example-of, from-episode
  checks,       // ids of Check records (§4); the state is computed from these, never stored as a word
  use,          // Use(shown, followed, lastShown) counted by retrieval (§7)
  pinned,       // the person's mark: never cooled, never archived by Sleep
  rev,          // rises on every change; sync and Sleep compare it
  tier,         // HOT | WARM | COLD | ARCHIVED (§8)
)
```

- The playbook keeps its own JSON and fields. The item's extra fields live in `brain/<deck>/items.json`, keyed by the
  playbook's id. **No field or enum value is added to `Play`**: `Kind` has no default, so an older build would fail on a
  new kind and read the whole playbook as nothing.
- A guide entry's id is `g:` plus a hash of its text when it was first seen. When a tool or Sleep rewords an entry, the
  edit carries the id over (`replaces: g:…`), so its proofs, links and use counts survive the new wording. The ledger
  reads by id first, then by text, which is how older builds still read it.

### 3.3 On disk

```
<data>/ai/brain/<deck>/
  manifest.json        version, deck print, effects library print, counts by layer and state, last sleep, schema
  items.json           { version, items: { id → ItemMeta } }                    synced, merged by id and rev
  checks.json          { version, checks: [Check] }                             synced, merged by id (append-only)
  hypotheses.json      { version, hypotheses: [Hypothesis] }                    synced, merged by id and rev
  episodes.jsonl       one line an episode (a pointer, never the episode)       synced, merged as a union
  code/<name>/v<n>.json  one immutable package version                          synced (new files only, never edited)
  sleep/<n>.json       a sweep: its probes, parts, changeset, scores            synced
  archive.json         what Sleep archived, whole, with where it came from      synced, merged as a union
  runs/                long outputs of checks and experiments (re-runnable)     device-only, pruned
```

Each document is an object with a `version` (rule F3), never a bare array, and is read forgivingly. Each new shape enters
`OldDataTest` in the release that writes it.

---

## 4. Verification: only the game raises an item

### 4.1 States, computed and never typed

An item's state is read from its `Check` records when it is read. A check the app ran is the only thing that can raise
an item; Ai's own words can only lower one.

| State | Meaning | Raised by |
|---|---|---|
| `SAID` | Someone said it: the author, the person or Ai. | Writing it, with a source. |
| `SHOWN` | A replay or duel record shows it happening. | A pointer to the episode and turn, checked by code to exist and to touch the item's cards. |
| `CHECKED` | An app-owned check passed on this deck print and effects library. | §4.2 only. |
| `MEASURED` | It is about a rate, and the rate was computed with its interval. | Goldfish, the Mapper, `VersionCompare`, the ledger, series. |
| `CONTRADICTED` | A check failed, or a measured number lies outside what it claims. | §4.2. Kept and shown, never retrieved for play. |
| `STALE` | Was checked or measured, but the deck print or the library has moved since. | Code, on every read. |
| `UNCHECKABLE` | No check exists for it, or it needs unwritten cards (named). | Code, saying why. |

- The playbook's `confidence` is written as the nearest old word for older builds to read: `CHECKED`/`MEASURED` →
  `verified`, `SHOWN` → `shown`, otherwise `stated`. It is never *read* as evidence again; wave 1's effective confidence
  becomes this computed state.
- A check stores: kind, item id and rev, the input, the seed, the deck print (`Ledger.fingerprint`), the library print
  (`FxTrust.library`), the result, a short excerpt, `at`, and a pointer into `runs/`. A check whose item rev, deck print
  or library print no longer matches makes the item STALE, and it is re-run by code (§8, part 1).

### 4.2 The checks, kind by kind

| Kind | The check | Passes when |
|---|---|---|
| LINE | **Run it on the engine.** The line's `steps` become a `Combo` (card names, the command line's words). `GoldfishPlan` plays it over seeded hands that hold its `needs` (dealt by `GoldfishHands`, the needs set aside first). The target is built **by code** from the line's `endBoard`: the resolved cards it names become `BoardCond.Controls`, and its interruptions count where it gives one. Ai never writes the target. Second, independent: the Mapper's `BoardLibrary` holds a board whose cards contain the target's. | The plan reaches the target on at least one hand that holds the needs, with no step unplayable, and the step's results match. The reach rate across hands is kept as MEASURED where the line claims one. A step that needs an inert card makes the line UNCHECKABLE, naming the card. |
| DECISION | **As a puzzle**, when the decision cites a position (an episode and turn, a replay step or a duel record). `MapPuzzles.of` folds the log to that moment, and `Regret.decide` (the search in use, from the seat's view) ranks the choices. | The decision's choice is within an inaccuracy (`Mark`) of the search's best. If it is worse by a mistake or more, the item is CONTRADICTED, with the search's way shown. With no position cited, it is UNCHECKABLE until Sleep or an experiment finds one (§6). |
| MATCHUP | **Measured** from the ledger (`MatchupLedger`: the person's games first, other sources beside them) and series where run. A claim that "their X stops us at Y" is checked by `StressSearch.through` with X in their hand. | The rate is computed with its interval, and a claim agrees with it. A claim the interval excludes is CONTRADICTED. Too few games is said ("4 games"), not raised. |
| CARD | Facts about the card against its text and data (`card_info`, `Legality`, `CardIdentity`), and numbers through `Evidence.judge`. | The facts it states are found. A role ("our best starter") is MEASURED by `StarterTable` or Shootout's calls. |
| RULING | Sourced only: `YgoOrg` (with the OCG caveat) or Yugipedia. Where the engine's physics encodes it, a scripted position exercises it. | SHOWN with the source. CHECKED only by an engine position. |
| PRINCIPLE | A principle is a hypothesis until an experiment supports it (§6). | MEASURED by its experiment. Otherwise SAID. |
| Code | Its own tests, then admission (§5.3). | Admitted. A package's *outputs* never raise a knowledge item by themselves (§5.5). |

**Who runs a check.** The app does, from a tool call (`brain_check`), when an item is written (cheap checks only),
during Sleep, or from the person's button. Checks run off the frame thread on `Background.scope("deck checks")`, with
budgets: line checks at most 200 hands and FAST search, and puzzles at the table's search budget. Every check is
deterministic from its seed, so a check can be repeated, and repeating one gives the same answer.

**Why Ai cannot game them.** Ai cannot write a target, a seed after seeing a result, or a check record. It can write a
line with fewer `needs` than it really has, but then the line runs on hands without the missing card and fails. An
endBoard that names nothing checkable is refused on write (`PlaybookEdits` already refuses a LINE without an endBoard;
W.2 requires at least one card that resolves).

---

## 5. Ai's own code

### 5.1 What a package is

```
CodePackage(
  name, version, kind,      // instrument | evaluator | classifier | prior | target | agent
  summary,                  // what it answers, in one sentence (retrieved by meaning of words, as Voyager's skills)
  args,                     // a schema, as an instrument's Spec
  main,                     // JavaScript: function (args, ygo) → { lines, answer, claims? }
  tests,                    // JavaScript: ygo.test.case(name, fn) … with fixtures and seeds
  outputs,                  // for classifier/prior/target: the typed shape its answer must decode to
  deckPrint, library,       // what it was admitted on
  admitted: Admission?,     // §5.3; null = a draft, never mounted
  parent, why, by, at,
)
```

- **JavaScript only for the library.** It runs on both the desk and Android, inside Rhino's shut sandbox with no network
  and no files outside the world. Python stays a workbench tool on the desk: its results can be an experiment's evidence,
  marked desk-only, but a Python package never enters the library. Python reaches the network, so it is OUTWARD, and the
  person turns it on.
- **One immutable file per version.** Sync is newer-wins for files, so a package split into `main.js` and `test.js` could
  arrive torn (one file from each device). One file per version cannot tear. A new version is a new file, and the
  manifest names the one in use.

### 5.2 The workbench and the library

- Ai writes and runs code in a world scoped to the deck (`world_new scope deck:<id>`; W.4 makes the scope binding: the
  deck's library mounts only there). It uses the existing tools `world_write` and `world_run`.
- `ygo.test` joins the prelude: `case`, `eq`, `near(x, y, tol)`, `throws`, and `seeded(seed, fn)`. A run of tests
  returns a typed report the app reads, never Ai's summary of it.
- `code_propose(path, name, kind, summary, args)` asks the app to admit a workbench file and its tests (§5.3). Once
  admitted, it is mounted read-only at `lib/deck/<name>.js` in the deck's worlds, and is callable as
  `ygo.deck.<name>(args)` and by `code_run(name, args)` outside a world (as `run_instrument` is).

### 5.3 Admission: the critic

A package is admitted only when every gate passes, in this order. The cheap gates by code come first:
1. **Its tests pass**, in the sandbox, twice, with the same output. Non-determinism refuses it.
2. **Its tests catch mutants.** The app makes about 20 mutants of `main` (flips comparisons, moves a bound by one, swaps
   `&&` and `||`, replaces a constant, drops a branch) by a small rewriter of its own (no library) and runs the tests on
   each. Tests that kill fewer than half are too weak, and the package is refused, naming the mutants that lived. This is
   the outside signal for "is it tested".
3. **The independent check** (the instruments' rule 5): a package that answers a number has a test that computes it a
   second way, exact against simulated, or against an app instrument.
4. **Typed outputs decode.** A `classifier`, `prior` or `target` answer must decode to its typed shape (§5.4), within
   bounds.
5. **The critic**: a look-only helper loop (`FactCheck`'s shape: its own prompt, no write tools, effort low, traced as
   `code-critic`, on a different connection if the person has set one for checks) reads the summary, the code and the
   tests and answers the questions below. It can refuse a package, never admit one alone. Gates 1–4 are the admission;
   the critic is a veto.
   - Does it do what the summary says?
   - Do the tests test that, or only the code?
   - Does it hard-code a result?
   - Does it read anything it should not?

`Admission` keeps each gate's result, the mutants killed, and the critic's words. A package admitted on one deck print is
re-tested by Sleep when the print changes. If it fails, it is unmounted (not deleted) until a new version passes.

### 5.4 Where code meets the game: code makes data, data meets the engine

Ai's code never runs inside the engine or the search. That would make it slow, and the sandbox cannot hold an inner loop
anyway. It makes typed data, which the app checks and the engine reads. This is the effects engine's own pattern (`.js`
builds the `.json`).

| Kind | Its answer | Read by |
|---|---|---|
| `target` | An `EndBoard` (`BoardCond` list). | The goldfish and the Mapper's presets, as a person's target is, marked `by: ai`. |
| `classifier` | Hands → classes (starter, extender, brick, garnet …) as `Map<handKey, class>` over a fixed seeded set. | Shootout's patterns and the Prep odds, beside the groups' own. Never Shootout's ratings. |
| `prior` | `Prior.Interaction(chance)` for a matchup: the chance each card is held. | `Worlds.deal` for that opponent, through the search in use. It must be a valid distribution, and it is gated like a search version (§9). |
| `evaluator` / `instrument` | `{lines, answer, claims}`. | Ai and the person. |
| `agent` | A recipe (§5.6). | `agent_run`. |

### 5.5 What a package's numbers prove

- A number from an admitted package is kept as a proof of tool `code:<name>@v<n>`, a new class, **Ai's own code**,
  shown as "computed by Ai's code".
- It satisfies `Evidence.judge` for the guide only when the person has turned on "Trust Ai's admitted code for numbers"
  (off by default, synced, `AiSettings`).
- It never raises an item to CHECKED or MEASURED. Only app-owned checks do.
- The reason: admission proves the code is tested, not that its model of the game is right, and a hard-coded constant
  survives every test.

### 5.6 Agents

An agent is a package of kind `agent`:
- a role and instructions;
- the tools it may use, a subset of `AiTools.readOnly` plus `code_run`, its tools pinned at admission;
- the library packages it may call;
- a step limit of at most 30.

`agent_run(name, task)` runs it as `delegate` does: API connections, tiers applied, traced as `agent:<name>`. Its report
comes back to the conversation inside `Untrusted.wrap("agent:<name>")`, because its words may carry text it read. An
agent cannot write knowledge, code or checks. Its findings are proposals the calling conversation writes, through the
same refusals. Examples:
- "the opener reader" reads a hand and names the lines it starts, using `classifier` and `target` packages;
- "the matchup scout" reads the ledger and the field for one opponent.

---

## 6. New insights

### 6.1 Mining by code

**Miners** are functions in `core/ai/brain/Miners.kt`, pure and tested. Each yields **candidates**: a pattern with its
counts and the episodes behind it.

| Miner | Reads | Yields, for example |
|---|---|---|
| Losses by card | Duel records and the ledger (the person's games, then Ai's) | "Games where we opened Fallen of Albaz and lost: 7 of 9" |
| Misplays | `duel/coach/` marks by card, phase and matchup | "Mistakes cluster in the Battle Phase against Snake-Eye (5)" |
| Exam misses | Exam answers' `missed` by card and turn | "Missed the author's Called by the Grave on turn 2 in 4 of 6" |
| Dead ends | Goldfish `noLine` hands, Mapper starters | "Hands of two non-engine cards and S:P Little Knight reach no board" |
| Shootout | `ShootoutPatterns` lifts with Holm calls | "With both Branded Fusion and Aluber, rated a step higher" |
| Disagreements | Items CONTRADICTED, items that contradict each other | "Line 4 and decision 9 disagree on which to search" |

### 6.2 From a candidate to an insight

1. **Ai words it** as a hypothesis: a statement, and what would show it. `brain_hypothesis` takes the candidate's id; a
   hypothesis with no candidate and no source is SAID, never tested blind.
2. **The test is fixed before it runs** (pre-registration, as `LadderGate` never adds deals after a verdict): the
   instrument, engine run or comparison, the metric, the threshold, the seeds, n, and the experiment's budget. Kept in
   `hypotheses.json` before the run starts. Changing any of it is a new hypothesis.
3. **The app runs it**: an `Instruments` run, `VersionCompare` on paired hands, `GoldfishPlan`, a puzzle set,
   `StressSearch`, or a package (whose result is then marked Ai's code, §5.5). Off the frame thread, in parts, and
   resumable.
4. **The verdict is code's.** Supported, refuted or inconclusive. When a run tests several hypotheses, Holm at 95 %
   across them. The run and its seed are kept as a `Check`.
5. **Supported → knowledge.** It becomes a PRINCIPLE (or links into the LINE or DECISION it changes), MEASURED, with a
   source of `experiment:<id>`. Refuted ones are kept too: "we tested this and it is false" is knowledge, and it stops
   the same idea being tested again.

This is ExpeL's loop (experience → insight) with the one thing ExpeL lacks here: the insight is accepted by a test of
the game, not by the model's agreement with itself.

---

## 7. Retrieval

**Three readers, one index.** The workspace keeps an index in memory for the open deck: items by card id, kind, state,
matchup (wave 1's opponent deck id) and label. It is built when the deck opens and updated on each write, and it is
O(items) to rank.

| Reader | Budget (as today) | What it gets |
|---|---|---|
| **The table** | 16,000 characters of guide a duel; 6,000 of playbook a cue (`DuelGuide`) | `PlaybookSearch.relevant`'s fit, keyed by **card ids**, not names (nicknames no longer miss). **Times the state**: CHECKED/MEASURED ×1.5, SHOWN ×1.1, SAID ×1, STALE ×0.7, UNCHECKABLE ×1. CONTRADICTED and ARCHIVED are never shown. COLD only when nothing warmer fits the position. Matchup items by the opponent's deck id first. Each item shown carries its state in four letters (`[chk]`, `[msr]`, `[said]`), so Ai at the table knows what is proven. |
| **Chat** | `MemoryBudget` (the guide's share of the window) | The guide's block as today. A **core block** of about 1,500 characters, always in the prompt, drawn by code: the deck's plan, its checked lines by name, and its open questions (MemGPT's always-in-prompt core). `brain_search` and `brain_read` for the rest, paged, filtered by layer, kind, state, card and matchup. |
| **Studies** | Their step's room (`StudyChunks`) | `playbook_search` as today, plus the items an earlier study left UNCHECKABLE or CONTRADICTED for the chapter's cards: what is worth reading for. |

**Use is counted** (`Use.shown`, `Use.followed`, the latter when Ai's next move at the table plays a card the item
names). These counts feed Sleep's importance (§8), never the state. No embeddings: card ids, labels and idf carry the
deck's vocabulary. Embeddings by a remote model would send the workspace out, an OUTWARD tier, and are left for later.

---

## 8. Sleep: the REM sweep

### 8.1 What it does, in parts

Sleep is a run of `AiSession.MODE_SLEEP` for one deck. It starts on demand (the workspace's **Sleep** button, or
`/sleep`) or is **suggested**, never started alone, when the deck print changes, after about 30 new items, or a week
after the last sleep with new episodes. Each part is saved as it ends; a stopped part is taken again from its start
(`StudyChunks`' rule). Parts 0–2 and 4 are code only and cost nothing.

| Part | Who | What |
|---|---|---|
| 0. **Freeze** | Code | Snapshot every item (id, rev, text, state, sources). Draw the **probes** (§8.3) and score them: this is *before*. |
| 1. **Re-check** | Code | Every STALE check is re-run on the current deck print and library, cheapest first. Packages re-tested. Raises and lowers states, by checks only. |
| 2. **Find** | Code | Clusters of near-duplicates: same kind, card-set Jaccard ≥ 0.8 and title tokens ≥ 0.6, or guide entries over the same cards and label. Cooling candidates (§8.2). Archive candidates: CONTRADICTED with a checked replacement; items another item `supersedes`; SAID items whose every source is gone; STALE items still uncheckable after two sleeps. |
| 3. **Merge** | Ai, a cluster at a time | Ai writes the merged item for each cluster (`PlaybookEdits.merge` keeps every field), or says "keep apart" with why. |
| 4. **Hold** | Code | The invariants (§8.4) on every proposed change, refusing any change that breaks one. |
| 5. **Distil** | Ai, a label at a time | The guide keeps the plan. Detail that a CHECKED item already holds becomes a pointer ("see line 12"), carrying ids. Bounded by `GuideRewrite`'s refusals (never under a tenth, entry limits). |
| 6. **Score** | Code, then Ai if Deep | The probes again: this is *after*. The gate (§8.3). |
| 7. **Review** | The person | The changeset (§8.5). |

**Budgets.** Light (parts 0–2, 4 and 6's code probes: no model), Standard (+ merge and distil, effort medium, about the
cost of a Standard Fine Tuning run) and Deep (+ the answer probes, effort high). The person picks. What it spent is kept
in the sleep's record. A limit or the network is waited out (`StudyRetry`).

### 8.2 Unimportant, by code

`importance = state weight + use (shown, followed; decayed by half each 30 days) + links in + recency + pinned`. A low
score **cools** an item (COLD: out of the table and the core block, still searched and read). It never deletes it.
Floors:
- a pinned item is never cooled;
- a CHECKED or MEASURED item never falls below WARM;
- **the last item covering a card, a matchup or a kind is never cooled**, so a rare opponent's only note survives the
  months it is never shown;
- a cooled item comes back to WARM the moment retrieval would have shown it in a position.

Rich-get-richer (shown, so used, so shown) is held by the floors and by counting `followed`, not `shown` alone.

### 8.3 "Compact but not degraded": the probes

The probes are drawn and scored in part 0, **before the model sees anything**. They are frozen in `sleep/<n>.json`, and
the sweep's model is never shown them: a sweep that could see its test would tidy towards it.

| Probe | Built from | Graded by | Gate |
|---|---|---|---|
| **Recall at the table** | Every CHECKED/MEASURED/SHOWN item that names a card: a position from an episode where its cards were in play (or a dealt hand holding its `needs`). | Code: the item, or the item that now holds it (by the forwarding map), is in the cue's playbook block at the same budget. | Recall must not drop. Any item lost is named, and its change refused. |
| **Recall in chat** | Each item's cards and label as a query to `brain_search`. | Code: top-5 by the forwarding map. | Must not drop. |
| **Facts kept** | Every number with a proof, every source ref, every check. | Code: present after, on the same or the merged item. | 100 %, by the invariants. |
| **Answers** (Deep only) | 20–40 questions with code-graded answers, drawn from items (a line's needs, a matchup's rate, a ruling's source, which card a decision chooses). | Code. The same model, effort and seed before and after, each answering from the core block and `brain_search` alone. | Not worse by more than the paired noise (exact McNemar, p < 0.05 counts as worse). Worse → the merge and distil parts are offered as Undo. |
| **Size** | Characters in the guide, items HOT/WARM, the core block. | Code. | Reported: this is "compact". |

The exam is **not** a Sleep probe: its replays are held out from every write, Sleep included. The exam measures the
brain across sleeps (§9).

### 8.4 Invariants code holds

1. No CHECKED, MEASURED or SHOWN item leaves without a successor that holds its checks (re-pointed), its sources (a
   superset) and its numbers.
2. No source ref leaves the workspace. It lives on an item or in `archive.json`.
3. No proof leaves the ledger. It is re-keyed by id.
4. Ids are never reused. Every merged or archived id forwards (`supersedes`), so an old link, a duel log's note or a
   review still resolves.
5. A pinned item is untouched without the person's say.
6. A change applies only if the item's `rev` is the one frozen in part 0. An edit made meanwhile (another device, a
   study) wins, and the change is dropped and said.

### 8.5 The changeset and its review

Every change is an op: `merge(ids → id)`, `cool(id)`, `archive(id)`, `reword(id)`, `restate(id, from, to)` (checks
only) and `link(a, b, rel)`. Each carries before and after. Ops apply as each part ends, so the workspace is usable
during sleep. The review shows them grouped by part, **with keep or undo for each op** (the per-change review W.1
builds), plus Undo all. Undoing a merge restores the originals by id and their revs; undoing an archive brings it back
whole. A sleep's ops stay undoable until the next sleep, then are folded in (the archive keeps the content for good).

---

## 9. Measurement: does the brain make Ai play better?

"Ground truth before intelligence": each release lands with the measure that can tell whether it helped.

| Measure | How | Cost |
|---|---|---|
| **The exam** (wave 1's fixes: the hand shown, an empty-playbook baseline) | Each sitting is kept with the workspace's counts by state. Compared: empty, brain before W, brain after each release, before and after a sleep. Exact McNemar on paired positions. | A model, ~40 positions |
| **Checked share** | The share of items CHECKED/MEASURED, and the share UNCHECKABLE for unwritten cards. Watched per release and per deck. | Free |
| **Contradicted found** | Items the checks contradicted that Ai had typed "verified" before W: the red team's finding, counted. | Free |
| **The search with the playbook** (W.5) | `MatchSeries` on paired seeds with the search seat in use, with the verified lines as its move ordering against without, on the person's real decks against the web's field. Coverage said. Also the bench decks through `LadderGate`, so a move ordering that hurts the search is never kept. | Code only |
| **Ai at the table** | `AgentPlayer` seats with the brain against with the empty playbook, through Ai vs Ai on paired seeds. Rare and expensive, run when the person asks. | A model, many cues |
| **Predictions** | Ai's chances stated at the table, scored by Brier from the records, split by whether the cue held CHECKED items. | Free |
| **Report self-scores** | The session report's understanding/playing scores beside the exam and records (wave 1 labels them). Their correlation is reported. | Free |

A version of the move ordering or an opponent prior is kept only when its gate passes. A gate is never re-run with more
seeds after a verdict.

---

## 10. Constraints, release by release

- **Stored data outlives versions.**
  - Every new file is a versioned object, read forgivingly, with `OldDataTest` cases for each shape in the release that
    writes it.
  - No field or enum value is added to `Play`. Its `confidence` is written from the computed state, for older builds.
  - A guide stays markdown that older builds read whole.
  - `brain/` is unknown to older builds, which ignore it. A forwarded id (§8.4) never breaks a link an older build wrote.
  - No new `NeuePreferences`/`AiPrefs` fields without a place in `SyncedPrefs` and `AiSettings`. The new ones are
    `ai.sleepSuggest` (synced), `ai.trustOwnCode` (synced) and `brainChecksBudget` (device).
- **Sync.**
  - `brain/<deck>/*.json` merged by id and rev: new `ConflictRule.ITEMS` (items, hypotheses), `CHECKS` (an append-only
    union) and `PLAYBOOK` (entries by id and `updatedAt`; this is a fix for today's newer-wins loss).
  - `episodes.jsonl` and `archive.json` as unions. `code/` is new files only. `runs/` is device-only
    (`InboundPath.aiPrivate` grows `brain/*/runs/`). A sleep on two devices at once is safe by `rev`.
- **Backups.** `ai/` is already in `.nmtbackup` minus the private folders, so `brain/` rides along and `runs/` is left
  out.
- **One list for a deck's learning** (`DeckLearning.paths`): delete, copy (`carryLearning`), the Library, Forget
  everything and the workspace all read it. W.1 adds exams and the deck's courses, which are left behind today.
- **Android and the desk.**
  - Rhino runs packages on both. Python experiments are the desk's alone, and said so.
  - Sleep runs on both. On Android a long sleep holds `AiWorkService`, as a study does.
  - The engine checks run on both within their budgets (the engine is the same `:core`).
  - The workspace's screens work at 360 dp.
- **The law tests.**
  - New tools are answered in one new group, `AiBrainTools`, one line of `AiHost.handlers` (`ArchitectureLawTest`).
  - `MODE_SLEEP` and `MODE_CODE` get `AiModes` rows; Sleep may not change the deck or open others.
  - Each tool has its tier (`ToolTiersTest`): `brain_*` reads are READ; writes, `code_propose`, `brain_hypothesis`,
    `brain_check` and Sleep's apply are WRITE; emptying the archive is DESTRUCTIVE; a Python experiment is OUTWARD, as
    `world_run` .py is.
  - Every skill's tool names are real (`RulesTextTest`).
  - Colour only where allowed (the workspace draws in ink; states are words and marks, not colours).
  - Every scope through `Background.scope` and every raw thread through `Background.thread`.
- **Every Ai run traced.** Sleep's parts, the critic, agents and experiments' model steps go through `tracedFor`
  (`sleep`, `code-critic`, `agent:<name>`, `hypothesis`).
- **Outside text.**
  - Anything a package, an agent or a check excerpt carries back into a model's context goes through `Untrusted.wrap`.
    Its strings may have come from a course page or a replay's chat.
  - Sleep's merge sees items' text wrapped, since items hold quoted authors' words.
- **Licences.** Nothing new is linked. The mutant rewriter, the miners and the merge rules are ours (MIT). No GPL or AGPL
  engine or script is touched.
- **Tiers and the person.**
  - What only the person does stays theirs: pinning, accepting a sleep's changeset, turning on trust in Ai's code,
    turning on Python, and the effects asks (`FxAsks`).
  - Ai may *suggest* writing an effect a check needed ("line 7 is uncheckable: write Ash Blossom?"), through `fx_request`,
    which only offers.
- **Speed.**
  - The index is built off the frame thread when the deck opens, and retrieval is in-memory.
  - Nothing new requests frames.
  - Checks and sleeps run on `Dispatchers.Default` in parts with Stop.
  - `runs/` is pruned to the newest 200 runs a deck.

---

## 11. The red team

Five lenses, each finding folded into the sections above. The list is kept here so a later change can see why each rule
exists.

### Learning integrity
| # | Finding | Folded in |
|---|---|---|
| L1 | The model would write the target its own line is checked against, and write it weak. | The target is built by code from the line's endBoard (§4.2). |
| L2 | A seed chosen after seeing a result makes any check pass eventually. | Seeds fixed before; a re-run uses the same seed; a new seed is a new check, all kept (§4.1, §6.2). |
| L3 | Sleep could tidy towards its own probes. | Probes frozen in part 0 and never shown to the sweep (§8.3). |
| L4 | Using retrieval counts for importance buries correct rare knowledge (the rare matchup). | Coverage floors, `followed` over `shown`, and cooling, never deleting (§8.2). |
| L5 | The exam leaking into the workspace through Sleep or a miner turns the exam into training. | Miners and Sleep never read held-out replays or exam answers; `ReplayExam.heldFor` gates every reader (§6.1, §8.3). |
| L6 | Many hypotheses tested at once: one passes by chance. | Holm across a run; a refuted one is kept (§6.2). |
| L7 | A merge by the model drops a field, a source or a number. | Invariants by code; `PlaybookEdits.merge` keeps every field (§8.4). |
| L8 | An insight from the person's games against Ai's games: Ai's own play would teach Ai. | Miners read the person's games first and say the source; Ai's logged games never score its own insights (as `TestGame.by` today). |
| L9 | "Uncheckable" could hide a wrong line for ever. | It is shown, counted, and the cards it needs are offered to be written (only the person asks). |

### The harness
| # | Finding | Folded in |
|---|---|---|
| H1 | The ledger keyed by text loses proofs on any rewording. | Ids for guide entries, `replaces` carried (§3.2). |
| H2 | The review undoes all or nothing. | Keep or undo per op (§8.5), built in W.1. |
| H3 | Playbook sync newer-wins loses a device's entries. | `ConflictRule.PLAYBOOK` (§10). |
| H4 | Deck deletion leaves exams and courses; the Library omits the playbook. | `DeckLearning.paths`, one list (§10). |
| H5 | A long sleep stopped mid-merge leaves a half-merged playbook. | Ops apply per part, each atomic (`AiFiles` writes whole), a stopped part re-run from its start (§8.1). |
| H6 | Sleep and a study on the same deck at once. | One learning job a deck at a time (the study's rule: "a study and an exam never run together" grows to sleep). |

### Security of Ai-written code
| # | Finding | Folded in |
|---|---|---|
| S1 | Code reaching Java or the network. | Rhino's shutter refuses every class; no network or files. Packages are JavaScript only; Python is never in the library (§5.1). |
| S2 | A package that hard-codes a number to launder a claim into "computed". | Its numbers are a weaker class, never raising a state; trust in them is the person's switch (§5.5); the critic asks about hard-coding. |
| S3 | Prompt injection carried from a course page into a code string, then into a model's context. | Outputs wrapped (§10); an agent's report wrapped. |
| S4 | A package that runs for ever, or eats memory. | JsRuntime's instruction, time and heap limits per run; admission runs within 30 s. |
| S5 | A synced package from another device that this device never admitted. | Admission is re-run on this device before it mounts (cheap: tests and mutants); the critic's verdict travels. |
| S6 | An agent widening its own tools. | Tools pinned at admission, intersected with `readOnly` and the tiers at run time. |
| S7 | Typed outputs that crash or slow the engine (a prior over 13,000 cards, a target of 500 conditions). | Bounds on decode (§5.3 gate 4); a prior is gated like a search version. |

### Data that outlives versions
| # | Finding | Folded in |
|---|---|---|
| D1 | A new `Play.Kind` makes an older build read the whole playbook as nothing. | No new kinds or fields on `Play`; the brain's extra lives beside it (§3.2). |
| D2 | A bare array would be written over by an older device that reads it as nothing. | Objects with `version` (§3.3). |
| D3 | `confidence: verified` from older files would read as proof. | Never read as evidence; the computed state comes from checks only. Old VERIFIED shows as SAID until checked (§4.1). |
| D4 | A forwarded id unknown to an older build. | Older builds never read `brain/`; the playbook's own ids are never reused. |

### Performance
| # | Finding | Folded in |
|---|---|---|
| P1 | Retrieval over thousands of items every cue. | An in-memory index by card id; ranking O(items) is well under a millisecond at 5,000 items. |
| P2 | Line checks over every line at every deck edit. | Cheap checks on write; STALE recomputed lazily; Sleep's part 1 in budget; `runs/` pruned. |
| P3 | Mutation testing cost. | ~20 mutants a package, each within the run limit, once at admission. |
| P4 | Engine checks cold (the JIT) on a phone. | Budgets per check; `EngineWarmup` on the desk; the phone runs smaller budgets and says so. |

---

## 12. The releases

Each is one release on each track (desktop `neue-v*` and APK `v*`, since the workspace lives in `sharedMain` and
`:core`), each with its measure.

| Release | Builds | Measured by |
|---|---|---|
| **W.1 The spine** | `core/ai/brain`: `Item`, ids for guide entries, `items.json`, `checks.json`, `episodes.jsonl` (the index of today's stores), the computed state (absorbing wave 1's effective confidence), `DeckLearning.paths` (and the deletion gaps fixed), `ConflictRule.PLAYBOOK`, the ledger read by id, the per-change review. The **Brain** panel in the deck's Ai view: counts by layer and state, coverage. `brain_state`, `brain_search`, `brain_read`. The exam baseline recorded on the current brain. | The baseline: exam, checked share (0), contradicted (unknown until W.2). |
| **W.2 The checks** | Line checks (`GoldfishPlan`, the target from the endBoard, Mapper corroboration), decisions as puzzles, matchups measured, cards' facts. `brain_check`. The table's retrieval by card id and state. Absorbs wave 1's "playbook lines run on the effects engine, outcomes written back". | Checked share, contradicted found, the exam (with the state-weighted table block against without). |
| **W.3 Sleep** | `MODE_SLEEP`, parts 0–7, the probes, the invariants, the changeset and its review, budgets, suggestions. | The probes' gate on every sleep; the exam before and after a sleep. |
| **W.4 Ai's code** | The deck's code library: packages, `ygo.test`, the mutant rewriter, admission and the critic, the mount at `lib/deck/`, typed outputs into targets, classifiers and priors, and agents. `code_propose`, `code_run`, `agent_run`. | Packages admitted and refused with why; a prior gated on the bench and in series. |
| **W.5 Insights, and the search reads the brain** | Miners, `brain_hypothesis`, experiments fixed in advance, Holm, supported → MEASURED principles. The search in use takes CHECKED lines as a move ordering: `TurnSearch` gets the `MovePrior` seam the Mapper already has, reordering only, so a complete search's answer is unchanged. | Series with against without the ordering on paired seeds, and `LadderGate` on the bench. Hypotheses supported, refuted and inconclusive. |
| **W.6 The brain measured** | The ablations together: exam, Ai vs Ai with against without the brain, predictions split by state, the report's self-scores beside them. Test scores' last section. `brain_measure`. | The answer to "does the brain make Ai play better", with ranges. |

W.1 and W.2 carry the most value: after them nothing Ai says about a line is "verified" unless the game said so. W.3 is
kai's sleep. It is safe only once ids and checks exist, which is why it comes third, not first.

---

## 13. Open questions for kai

1. **Sleep: suggested or scheduled?** The design only *suggests* (a note when a deck changes or a week passes) and
   never starts a paid run unasked. A free Light sleep (code only) could run alone when the app is idle on the desk.
   Yes or no?
2. **Trust Ai's own code for numbers in the guide** (§5.5): off by default. Agreed?
3. **Ai at the table against itself** (§9): the convincing measure is expensive (two seats, many cues). Run it only on
   your word, per deck?
4. **Unwritten cards**: when a check needs a card's effect, should the workspace list "write these N cards to check M
   lines" as one ask you can click? It never writes unasked (Phase D).

---

## 14. Wave 1, absorbed

Wave 1 (another session, before the regional; `core/ai/playbook/*`, `DeckSkills`, `LearnTools`, `DuelPosition`,
`core/ai/report/*`, `AiLearn`, `TuneLauncher`, `AiTuning`, `DuelAi`) is not duplicated. Phase W begins after it lands on
`main` and builds on it:

| Wave 1 | In Phase W |
|---|---|
| A matchup study as a Fine Tuning target | Its MATCHUP entries are items measured by the ledger (W.2). |
| Matchup entries keyed by the opponent deck's id, reaching the table | The index's matchup key (§7). |
| Card names resolved on playbook write | Items' `cards` are those ids, and the table's retrieval keys by them (§7). |
| "Verified" read only from tool runs (an effective confidence computed when read) | Becomes the computed state from `Check` records (§4.1). W.1 reads wave 1's records into checks, never re-deciding them. |
| Self-scores labelled beside measured numbers | §9's report line. |
| The exam fixes (the hand shown, an empty-playbook baseline) | §9's exam measure; W.1 records the baseline. |
| The engine bridge (lines on the engine, search reading the playbook, outcomes written back) | If it lands first, W.2 wraps it as the LINE check and W.5 measures its move ordering. If not, W.2 and W.5 build it here as specified. |

Files wave 1 is changing are not edited in this phase until its work is on `main`.
