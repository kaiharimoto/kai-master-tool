# Phase W: the deck's workspace, Ai's brain for a deck

**kai's words (2026-11-30):** "Create a logical system that would work best for an AI to learn a deck and organize its
information best, as well as to create new insights. An AI should also be able to run tools and create its own scripts,
agents, and code to compartmentalize and execute game logic for problem solving, unique to each deck. I want it to be a
true workspace/brain, not just a markdown. Also a REM-sleep-like function where we do sweeps on the workspace to make it
more compact but not degraded — redundancies and unimportant info, etc."

**Status: design, red-teamed, kai's first answers in (§13); runs on Phase O (`O.md`); waiting for the go-ahead.** Nothing here is built. It builds on wave 1 (branch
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
- **An item's content hash** is computed from what a check would test:
  - for a LINE: its spec (§4.3), its needs and its end board;
  - for a DECISION: its situation and its choice;
  - otherwise: its text and its numbers.

  It is computed on every read from the stores themselves, never stored, so an edit by an older build that never touches
  `brain/` still changes it. **A check binds to the content hash it tested, never to `rev`** (`rev` orders edits for sync
  and Sleep only).
- **A LINE's spec** lives beside it in `items.json` (§4.3): the line as command steps, and its end board as cards in
  places. The prose stays the playbook's.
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
| `SHOWN` | A replay or duel record shows it happening. | A pointer to the episode and turn, checked by code to exist and to touch the item's cards. **Never an episode where Ai made the move** (`DuelEntry.by`: Ai playing a line at the table does not show the line works), never a held-out replay or an exam sitting. |
| `CHECKED` | An app-owned check passed on this deck print and effects library. | §4.2 only. |
| `MEASURED` | It is about a rate, and the rate was computed with its interval. | Goldfish, the Mapper, `VersionCompare`, the ledger, series. |
| `CONTRADICTED` | A check failed, or a measured number lies outside what it claims. | §4.2. Kept and shown, never retrieved for play. |
| `STALE` | Was checked or measured, but the deck print or the library has moved since. | Code, on every read. |
| `UNCHECKABLE` | No check exists for it, or it needs unwritten cards (named). | Code, saying why. |

- The playbook's `confidence` is written as the nearest old word for older builds to read: `CHECKED`/`MEASURED` →
  `verified`, `SHOWN` → `shown`, otherwise `stated`. It is never *read* as evidence again; wave 1's effective confidence
  becomes this computed state.
- **A check's key**:
  - the item's content hash;
  - the deck print (`Ledger.fingerprint`);
  - the library print (`FxTrust.library`);
  - for a check that searches, the search version in use, the strength and the prior.

  It also stores the input, the seed, the result, a short excerpt, `at`, and a pointer into `runs/`. When any part of the
  key differs from now, the check counts as history and the item is STALE until a check is run under the new key (§8,
  part 1). A new search version therefore makes decisions STALE, never silently different.
- **The seed is the app's**: a hash of the item id, its content hash and the check kind. `brain_check` takes no seed.
  This matters because Ai World lets Ai try seeds first (`ygo.duelNew({seed})`).
- **Several checks under one key**: any failure means CONTRADICTED, and a pass needs every check of that key to pass.
  Ai cannot shop for a passing run.
- **A check counts only where it ran.**
  - A check that arrives by sync is *claimed*. Its inputs and seed travel, and this device runs it again before it
    raises anything (it is deterministic, and checks are bounded).
  - This is `fxcache`'s rule: anyone who can write to the sync folder, or a device with a bug, could otherwise plant a
    "verified" (`InboundPath`).
  - Until the re-run, the item shows the claimed state, marked as from another device.
- `checks.json` is compacted by Sleep. Checks under an old key are folded into one history line per key (result, `at`,
  seed), so the file never grows without end.
- **Proofs from Ai's own code are not computed.**
  - Today `world_run` (JavaScript or Python) and `world_tool` counts as computed proof (`Evidence.DECK_TOOLS`), so a
    script that prints a constant earns CHECKED in the ledger.
  - W.1 moves `world_run`, and `world_tool` when it runs a script of Ai's (`lib/` rather than `Instruments.ALL`), into
    the class *Ai's code* (§5.5).
  - Only app instruments, the engine's runs and the ledger count as computed.
  - Existing proofs from those tools read as Ai's code from then on. Their entries are not refused, and they show
    "computed by Ai's code". `OldDataTest` holds that shape.

### 4.2 The checks, kind by kind

| Kind | The check | Passes when |
|---|---|---|
| LINE | **Run its spec on the engine** (§4.3). The spec's command steps are a `Combo`. `GoldfishPlan` plays it over hands dealt by a new **forced-needs dealer** (the needs placed in hand, the rest seeded by `GoldfishHands`' riffle), checked against the spec's end board as `BoardCond`s by place. The target must not be trivial: not met at the start or after the first step, and it must name the line's last-summoned card. Second, independent: the Mapper's `BoardLibrary` holds a board that contains the end board. | The plan reaches the end board on the hands holding the needs, with no step unplayable. Its **reach rate** is kept, and a line that claims a rate is MEASURED by it. A line reaching on under half its hands, where it does not claim to be conditional, is CONTRADICTED. A step that needs an inert card makes the line UNCHECKABLE, naming the card. |
| DECISION | **By the misplay finder at real moments.** The decision's choice is a typed move (a `DuelCommand` line, checked to parse). Code finds the moments: episodes where the situation's cards stand as it says, in any phase, chains and responses included (`Decisions.of`), never ones Ai picks. `Review.judge` weighs the typed choice against the search's ways from the seat's own view. `MapPuzzles.of` is not used: it takes only an open Main Phase with no chain, and most decisions are responses. | Within an inaccuracy (`Mark`) at every moment found, for a decision that says "always", or at most of them, for one that says "usually". CONTRADICTED only where the search was complete at that moment or the gap is beyond the mark's margin. An incomplete search's lower bound is "not judged" there, never a contradiction. With fewer than three moments found, it is UNCHECKABLE ("2 moments seen"). |
| MATCHUP | **Measured** from the ledger (`MatchupLedger`: the person's games first, other sources beside them) and series where run. A claim that "their X stops us at Y" is checked by `StressSearch.through` with X in their hand. | The rate is computed with its interval, and a claim agrees with it. A claim the interval excludes is CONTRADICTED. Too few games is said ("4 games"), not raised. |
| CARD | Facts about the card against its text and data (`card_info`, `Legality`, `CardIdentity`), and numbers through `Evidence.judge`. | The facts it states are found. A role ("our best starter") is MEASURED by `StarterTable` or Shootout's calls. |
| RULING | Sourced only: `YgoOrg` (with the OCG caveat) or Yugipedia. Where the engine's physics encodes it, a scripted position exercises it. | SHOWN with the source. CHECKED only by an engine position. |
| PRINCIPLE | A principle is a hypothesis until an experiment supports it (§6). | MEASURED by its experiment. Otherwise SAID. |
| Code | Its own tests, then admission (§5.3). | Admitted. A package's *outputs* never raise a knowledge item by themselves (§5.5). |

**Who runs a check.**
- The app runs every check: from a tool call (`brain_check`), when an item is written (cheap checks only), during
  Sleep, or from the person's button.
- Checks run off the frame thread on `Background.scope("deck checks")`, within these budgets:
  - a line check: 40 hands, stopping at the first failure, and 200 hands only when the line claims a rate;
  - a decision check: the table's strength (FAST on a phone), at most 8 moments.
- Every check is deterministic from its seed, so repeating one gives the same answer.

**Why Ai cannot game them.**
- Ai cannot choose a seed, see a result before the seed is fixed, write a check record, or choose the moments a decision
  is judged at.
- It writes a line's spec, so it could write a spec simpler than its prose. §4.3 holds the two together.
- It could write fewer `needs` than the line really has, but then the line runs on hands without the missing card and
  fails.
- A trivial end board is refused, as above.

### 4.3 A line's spec: the line as the engine reads it

A playbook `Step` is prose (`card`, `action` "activate its first effect, sending Albaz…", `result`), and `endBoard` is
prose ("Mirrorjade on the field; Aluber in GY"). Code cannot reliably tell a field from a GY in prose, nor a conditional
board from a sure one. So a LINE carries a **spec** beside it in `items.json`:
- `steps`: command lines `DuelCommand` parses, one or more for each prose step, each tagged with the prose step it plays;
- `end`: cards in places (field monsters, S/T, GY, banished, hand), resolved to canonical ids.

**Who writes it, and how it is held to the prose:**
- **Recorded, the strongest form.** A line played on the table by the person (or opened from a Mapper line, `MapReplay`)
  becomes its spec through `ComboRecorder`. Ai writes only the prose around it.
- **Written by Ai.** The spec is written together with the prose in one `playbook_write`. Code refuses one that does not
  match the prose:
  - every prose step must have at least one command;
  - each command's acting card must be that step's card;
  - the cards in `end` must be the cards the prose names, in the places it names, judged by `CardMentions` and place
    words.
- **Shown together.** At the table and in the reader, a CHECKED line shows its spec's steps under the prose, so what was
  checked is what is read.
- A prose edit that leaves the spec behind changes the content hash, and the line goes STALE.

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
0. **The sandbox is made deterministic for packages.** `Math.random` and `Date` are replaced by seeded ones (as
   `ygo.rng`), so two equal runs mean something.
1. **Its tests pass**, twice, with the same output.
2. **Its tests are real.**
   - A test that only compares `main`'s output with a stored copy of it (a snapshot) is not counted.
   - At least one assertion must be against an app instrument, `ygo.stats`/`hypergeo`, the engine, or a value worked out
     in the test by another route.
   - A number that appears as a bare literal both in `main` and as its expected value is flagged to the critic.
3. **Its tests catch mutants.**
   - The app makes up to 20 mutants of `main` (flips comparisons, moves a bound by one, swaps `&&` and `||`, replaces a
     constant, drops a branch) with a small rewriter of its own (no library), and runs the tests on each.
   - A mutant that times out counts as *survived*.
   - The whole gate has one budget: 3 minutes on the desk and 1 minute on a phone, where it makes 10 mutants.
   - Tests that kill fewer than half the mutants refuse the package, naming the mutants that lived.
4. **The independent check** (the instruments' rule 5): a package that answers a number has a test that computes it a
   second way, exact against simulated, or against an app instrument.
5. **Typed outputs decode.** A `classifier`, `prior` or `target` answer must decode to its typed shape (§5.4), within
   bounds.
6. **The critic.**
   - It is a look-only helper loop in `FactCheck`'s shape: its own prompt, no write tools, effort low, traced as
     `code-critic`.
   - It reads the summary, the code and the tests and answers four questions:
     - Does it do what the summary says?
     - Do the tests test that, or only the code?
     - Does it hard-code a result?
     - Does it read anything it should not?
   - **It fails closed.** It runs as a `critic` task (`O.md`) on any connection, a plan's command-line app included,
     through a tool server of its own that serves only look-only tools. With no connection, a package stays a draft,
     said so.
   - Gates 0–5 admit and the critic may veto: it can refuse a package, never admit one alone.
   - Its route is the person's (`O.md` §7.3, the `critic` role). A different model from the author's is preferred.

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
| `agent` | A recipe (§5.6). | A role in Phase O (`agent_spawn`). |

### 5.5 What a package's numbers prove

- A number from an admitted package is kept as a proof of tool `code:<name>@v<n>`, a new class, **Ai's own code**,
  shown as "computed by Ai's code".
- It satisfies `Evidence.judge` for the guide while "Trust Ai's admitted code for numbers" is on: **on by default**
  (kai, §13), shown as Ai's code. The switch is synced, and it is listed in `AiSettings.INTERNAL`, so `set_setting` refuses it. A key
  merely *described* in `AiSettings` is one Ai can change.
- A workbench run that is not admitted (`world_run`, a world's `lib/`) is Ai's code too, and is never "computed" (§4.1).
- It never raises an item to CHECKED or MEASURED. Only app-owned checks do.
- The reason: admission proves the code is tested, not that its model of the game is right, and a hard-coded constant
  survives every test.

### 5.6 Agents

An agent is a package of kind `agent`:
- a role and instructions;
- the tools it may use, from an **allow-list for agents** (card and deck look-ups, `playbook_search`/`_read`,
  `brain_search`/`_read`, `run_instrument`, `code_run`, `calculate`, `hand_odds`), pinned at admission. It is never
  drawn from `AiTools.readOnly`, which holds outward tools (`web_fetch`, `watch_video`, which spends the person's Gemini
  key);
- the library packages it may call;
- a step limit of at most 30.

An admitted agent is a **role** in Phase O (`O.md` §4.1): `agent_spawn` starts it as a task on any connection, under the run's profile, traced as `agent:<name>`. Its report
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
| Dead ends | Goldfish `noLine` hands, Mapper starters | "Hands of two non-engine cards and S:P Little Knight reach no board" |
| Shootout | `ShootoutPatterns` lifts with Holm calls | "With both Branded Fusion and Aluber, rated a step higher" |
| Disagreements | Items CONTRADICTED, items that contradict each other | "Line 4 and decision 9 disagree on which to search" |

**The exam is never mined.**
- No miner, no Sleep part, `episodes.jsonl` and `brain_search` read exam sittings or held-out replays. A miner on the
  exam's misses would turn the exam into training.
- `ReplayExam.heldFor` covers only DuelingBook replays by course, so W.1 adds one gate, `HeldOut.refuses(ref)`, for every
  kind of held-out thing: exam sittings, held-out replays, and the Mapper's training gate set.
- Every reader of episodes and provenance passes through that gate. A law test holds it, as `ArchitectureLawTest` holds
  the tools.

### 6.2 From a candidate to an insight

1. **Ai words it** as a hypothesis: a statement, and what would show it. `brain_hypothesis` takes the candidate's id; a
   hypothesis with no candidate and no source is SAID, never tested blind.
2. **The test is fixed before it runs**, as `LadderGate` never adds deals after a verdict (pre-registration).
   - Ai chooses the **experiment** from a menu: a `VersionCompare` of two variants on paired hands, a goldfish reach, a
     `StressSearch` through a card, a Shootout lift, a ledger rate.
   - Each experiment brings its own metric and threshold. Ai does not set them.
   - The **app** fixes the seeds and n from the experiment's power (`Paired`'s sequential stop where it has one).
   - All of it is kept in `hypotheses.json` before the run starts. Changing any of it is a new hypothesis.
3. **The app runs it**, off the frame thread, in parts, and resumable. A package may compute a variant's input, but the
   experiment is always an app instrument, so the verdict never rests on Ai's code. Rehearsing in Ai World first gains
   nothing, because the seeds are the app's and unknown until registration.
4. **The verdict is code's.** Supported, refuted or inconclusive.
   - **The family is every hypothesis on the deck**, a running Holm over all of them with each one's α spent at
     registration. Registering one at a time therefore never escapes the correction.
   - The run and its seed are kept as a `Check`.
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
| **Answers** (Deep only) | 40 questions with code-graded answers, drawn from items: a line's needs, a matchup's rate, a ruling's source, which card a decision chooses. | Code. The same model and effort before and after, each answering from the core block and `brain_search` alone. No wire carries a seed, so each question is asked twice on each side. | **Non-inferiority**: the paired drop's 90 % upper bound must stay under 5 points. When too few questions disagree to say, the gate reads "underpowered", never "passed", and the merge and distil ops are left for the person's review. Worse → those ops are offered as Undo. |
| **Size** | Characters in the guide, items HOT/WARM, the core block. | Code. | Reported: this is "compact". |

The exam is **not** a Sleep probe: its replays are held out from every write, Sleep included. The exam measures the
brain across sleeps (§9).

### 8.4 Invariants code holds

1. No CHECKED, MEASURED or SHOWN item leaves without a successor that holds its sources (a superset) and its numbers.
   **Checks are never re-pointed.**
   - `PlaybookEdits.merge` keeps one set of steps and one end board, unions the `needs` and cuts the body at its cap, so
     a merged line is new content.
   - The successor is re-checked under its own content hash in the same part, and its originals' checks stay in the
     archive as history.
   - A merge that would turn a CHECKED line into a failing or UNCHECKABLE one is refused, and the originals are kept
     apart.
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
| **The search with the playbook** (W.5) | `MatchSeries` on paired seeds: the search seat in use, with the CHECKED lines as its move ordering against without, on the person's real deck against the web's field, coverage said. This is the only gate. The ladder cannot gate it, because its bench decks have no playbook. A per-matchup `prior` package is gated the same way, for that matchup. | Code only |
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
  - No new `NeuePreferences`/`AiPrefs` fields without a place in `SyncedPrefs` and in `AiSettings` (described or
    `INTERNAL`). The new ones:
    - `ai.sleepSuggest`: synced, described;
    - `ai.trustOwnCode`: synced, on by default, **`INTERNAL`**, the person's alone;
    - `brainChecksBudget`: device.
  - **The playbook tool stops taking a confidence.** `playbook_write`'s `confidence` parameter, the merge's "keep the
    strongest", and the table's printing of `confidence.word` give way to the computed state. These are wave 1's files,
    so W.1 does it on top of wave 1's change, or wave 1 has already done it.
- **Sync.**
  - `brain/<deck>/*.json` merged by id and rev: new `ConflictRule.ITEMS` (items, hypotheses), `CHECKS` (an append-only
    union, each arriving check *claimed* until run here, §4.1) and `PLAYBOOK` (entries by id and `updatedAt`; this is a
    fix for today's newer-wins loss).
  - **The evidence ledger** (`ai/evidence/<deck>.json`) syncs newer-wins too, so a sleep that re-keys proofs on one
    device and new proofs on another would lose one side. `ConflictRule.LEDGER` merges by entry id (the text for older
    records) and keeps the union of proofs. The file stays a bare array, as older builds read it.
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
  - Each tool has its tier (`ToolTiersTest`):
    - READ: `brain_state`, `brain_search`, `brain_read`.
    - WRITE: `code_propose`, `brain_hypothesis`, `brain_check`, Sleep's apply, and `code_run`.
      `code_run` is kept **out of `AiTools.readOnly`**: every helper loop is offered `readOnly`, and a
      helper runs only what its role names (`O.md` §4.1).
    - DESTRUCTIVE: emptying the archive.
    - OUTWARD: a Python experiment, as `world_run` .py is.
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
| L5 | The exam leaking into the workspace through Sleep or a miner turns the exam into training. | Miners and Sleep never read held-out replays or exam sittings; `HeldOut.refuses` gates every reader (§6.1, §8.3). |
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
| S4 | A package that runs for ever, or eats memory. | JsRuntime's instruction, time and heap limits per run. A mutant that times out counts as survived, inside one budget for the gate (§5.3). Rhino abandons a thread it cannot stop (a regex backtracking), so admission runs one mutant at a time and stops the gate after two abandoned threads. |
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

### Round two: an independent read against the code

A second reviewer, given the code and not the first round's reasoning, found these. Each was checked at the cited line
and folded in above.

| # | Finding | Folded in |
|---|---|---|
| R1 | `world_run` and `world_tool` are in `Evidence.DECK_TOOLS` today: a script printing a constant earns CHECKED in the ledger now. | Ai's code is its own, weaker class from W.1, workbench runs included (§4.1, §5.5). |
| R2 | `PlaybookEdits.merge` keeps one set of steps, unions `needs` and cuts the body, so re-pointing checks to a merged line certifies content that never ran. | Checks bind to a content hash and are never re-pointed; the successor is re-checked (§3.2, §8.4). |
| R3 | An older build edits the playbook without touching `brain/`, so a `rev`-keyed check stays CHECKED over new steps. | The content hash is computed from the stores on read (§3.2). |
| R4 | A synced `checks.json` lets a sync folder plant "verified", which is exactly why `fxcache/` is device-only. | Synced checks are claimed and re-run here before they raise (§4.1). |
| R5 | The "exam misses" miner turns the exam into training; `ReplayExam.heldFor` covers DuelingBook replays only. | The miner is gone; `HeldOut.refuses` covers every held-out kind, held by a law test (§6.1). |
| R6 | A playbook step is prose and `GoldfishPlan` takes command lines; the end board is prose; nothing deals the needs first. | A line's spec, recorded or held to the prose by code, and a forced-needs dealer (§4.3). |
| R7 | A trivial end board (a card already in hand) passes "reaches it once". | Not met at the start or after step one; it must name the last-summoned card; the reach rate is kept (§4.2). |
| R8 | Ai can try seeds in Ai World first, and nothing says how several checks combine. | The app's seed from the item; any failure is CONTRADICTED (§4.1). |
| R9 | `MapPuzzles.of` takes an open Main Phase with no chain only; decisions are mostly responses; the choice is prose; Ai would choose the moment. | `Review.judge` at moments code finds, the choice a typed move (§4.2). |
| R10 | A new search version or an incomplete search changes or invents a verdict. | The search's version, strength and prior are in the check's key; incomplete means "not judged" (§4.1, §4.2). |
| R11 | Reordering changes answers (Regret's ties, the budget), and the bench has no playbook to gate it. | Canonical ties first; the ordering is gated by series on the person's deck only (§9, §12). |
| R12 | Holm "across a run" is dodged by one hypothesis a run; Ai chooses the threshold. | A running Holm over the deck; metric and threshold from the experiment; the app's seeds (§6.2). |
| R13 | Snapshot tests kill mutants; `Math.random`/`Date` are unseeded; a looping mutant costs 30 s; "a connection for checks" does not exist; the critic would pass silently on a plan's command-line connection. | §5.3 gates 0–3 and 6 (fails closed); the separate connection is a later option. |
| R14 | `ai.trustOwnCode` described in `AiSettings` is a switch Ai can flip through `set_setting`. | `INTERNAL` (§5.5, §10). |
| R15 | `code_run` in `readOnly` would reach every helper loop; `readOnly` holds outward tools; SHOWN could come from Ai's own play; the ledger syncs newer-wins; the answers probe has no seed and little power; `checks.json` grows without end; `playbook_write` still takes a typed confidence. | Tiers and an agents' allow-list; SHOWN by `DuelEntry.by`; `ConflictRule.LEDGER`; non-inferiority and "underpowered"; compaction; the parameter dropped (§4.1, §5.6, §8.3, §10). |

---

## 12. The releases

Each is one release on each track (desktop `neue-v*` and APK `v*`, since the workspace lives in `sharedMain` and
`:core`), each with its measure.

| Release | Builds | Measured by |
|---|---|---|
| **W.1 The spine** | Everything in `core/ai/brain` that holds the rest:<br>• **Model**: `Item`; ids for guide entries; content hashes; `items.json`, `checks.json` and `episodes.jsonl` (the index of today's stores); the computed state, absorbing wave 1's effective confidence.<br>• **Trust**: Ai's code as its own class (R1); `HeldOut.refuses`.<br>• **Storage and sync**: `DeckLearning.paths`, with the deletion gaps fixed; `ConflictRule.PLAYBOOK` and `LEDGER`; the ledger read by id.<br>• **Interface**: the per-change review; the **Brain** panel in the deck's Ai view (counts by layer and state, coverage); `brain_state`, `brain_search`, `brain_read`.<br>• **Baseline**: the exam recorded on the current brain. | The baseline: exam, checked share (0), contradicted (unknown until W.2), and how many ledger proofs were Ai's code. |
| **W.2 The checks** | **Lines**: their specs (recorded or held to the prose), the forced-needs dealer, line checks through `GoldfishPlan` with non-trivial end boards, and Mapper corroboration.<br>**Other kinds**: decisions judged by `Review.judge` at moments code finds; matchups measured; cards' facts.<br>**Plumbing**: `brain_check` with the app's seeds, and checks re-run on arrival by sync. The table's retrieval by card id and state.<br>**From wave 1**: absorbs "playbook lines run on the effects engine, outcomes written back". | Checked share, contradicted found, and the exam (the state-weighted table block against without). |
| **W.3 Sleep** | `MODE_SLEEP`, parts 0–7, the probes, the invariants, the changeset and its review, budgets, suggestions. | The probes' gate on every sleep; the exam before and after a sleep. |
| **W.4 Ai's code** | The deck's code library: packages, `ygo.test`, the mutant rewriter, admission and the critic, the mount at `lib/deck/`, typed outputs into targets, classifiers and priors, and agents. `code_propose`, `code_run`; agents as Phase O roles. | Packages admitted and refused with why; a prior gated on the bench and in series. |
| **W.5 Insights, and the search reads the brain** | Miners, `brain_hypothesis`, experiments fixed in advance, Holm, supported → MEASURED principles. The search in use takes CHECKED lines as a move ordering: `TurnSearch` gets the `MovePrior` seam the Mapper already has, reordering only. **This does change answers**, by design: under a budget the ordering decides what is searched, and `Regret` breaks ties by the order ways are met. So, first: Regret's ties broken by a canonical key (a change of its own, gated on the ladder before the ordering); then the ordering, gated by series alone. | Series with against without the ordering on paired seeds on the person's deck. Hypotheses supported, refuted and inconclusive. |
| **W.6 The brain measured** | The ablations together: exam, Ai vs Ai with against without the brain, predictions split by state, the report's self-scores beside them. Test scores' last section. `brain_measure`. | The answer to "does the brain make Ai play better", with ranges. |

### 12.1 W.1a as built (2026-12-01)

- **One list** (`core/ai/DeckLearning`) is now what both deck deletions, `carryLearning`, `LibraryCatalog.deckPaths`
  and Forget everything read.
  - It adds what was left behind: the exam log and every unfinished sitting (the course's, the control's, the old file),
    and Ai's combos (`duel/combos/<deck>.json`).
  - Forget everything also empties `exams` and `crews`.
  - Courses stay when their deck is deleted (agreed in review). Showing them as orphaned with "Point at a deck" waits
    until after Dec 7, because it touches the Fine Tuning launcher.
  - `DeckLearningTest` holds every per-deck store to the list.
- **Sync merges by entry.**
  - `ConflictRule.PLAYBOOK` (`SyncMerges.playbook`): by id against the base. When only the check differs, the side whose
    check proves what it holds wins. Otherwise the newer `updatedAt` wins, and a tie goes to the larger encoding. `next`
    is the largest.
  - `ConflictRule.LEDGER`: by entry, with the union of proofs; it stays a bare array.
  - An unreadable side is never merged into.
- **No stored shape changes.**

### 12.2 W.1b as built (2026-12-01)

- **The brain, read** (`core/ai/brain/BrainItems`): every playbook and guide entry with its state — said, shown,
  checked, stale, contradicted or uncheckable — computed from the stores and never stored.
  - A playbook entry's state comes from wave 1's `Play.check`/`checked`/`trust`/`unchecked`.
  - A guide entry's state comes from the evidence ledger's status.
  - A line is uncheckable when it needs cards whose effects are not written (`GoldfishKit.inert`, computed off the frame
    thread).
  - Guide ids are `g:` plus a hash of the words with the label taken off, so moving an entry between sections keeps its
    id; carrying ids across a rewording is W.3's.
- **Tools:** `brain_state`, `brain_search` and `brain_read` (`BrainTools`, READ, in `readOnly`, answered by
  `AiBrainTools`). None is in `AiTools.DUEL` or a study step's list.
- **The brain dialog shows it:** "What it knows, checked" lists a deck per row, and opens its items with their states in
  words, read-only.
- **Keep or undo each change in the review** (`undoEntry`, `entryWise`).
  - Memory files are undone one entry at a time.
  - A book or a skill is undone whole, as before.
  - The playbook's `.md` view is never undone, because it is drawn from the playbook's data. Undo all used to revert only
    that view; since B1396 (1.3.9) it takes the run's own writes back out of the data, an entry at a time.
- **The exam baseline** waits for kai after the regional (Dec 7).

**Before W.5 gates anything** (found by wave 1's session, 2026-12-01; not yet fixed):
- **The flaw.** A seat's name is part of its `DuelView` (`SeatView.name`), and `Seen.fingerprint` seeds the search's
  worlds from that view.
- **Where it bites.** `LadderRun` names seats by player, so a candidate and its parent are never dealt the same worlds,
  and their "paired" games are not paired. `MatchSeries` has the same problem if it names seats per arm.
- **What it puts in doubt.** v1's p 0.062 and the tuning sweep may be read through this, and so does any gate W.5 would
  run.
- **The fix**, gated on its own first: the same seat names in both arms, or names taken out of the fingerprint.
- **Built since, waiting:** wave 1's playbook move order (`TurnSearch(prior)`, `PlaybookOrder`, `LineHints`), with ties
  kept in engine order. Its gate is a paired `MatchSeries` on the person's deck, same seeds and seat names. W.5 starts
  from it.

W.1 and W.2 carry the most value: after them nothing Ai says about a line is "verified" unless the game said so. W.3 is
kai's sleep. It is safe only once ids and checks exist, which is why it comes third, not first.

---

### 12.3 W.2a, the line check on real hands (2026-12-01)

- **`LineReach`** (core, beside wave 1's `LineCheck`, which it never changes): a line's needs dealt with the rest of the hand
  from the deck's own riffle — real cards — on **all 40 hands** (200 when it claims a rate), read as followed in k of 40
  with its Wilson range. Every hand followed → measured beside wave 1's verification; at least half → MEASURED; under half
  and the line names no condition → CONTRADICTED (a condition, "if …", keeps it MEASURED); fewer than half decided → not
  said. The hands that failed are kept by seed for the why.
- **A missing effect is never counted against a line**: an unwritten card, a script with an open warning or words that do
  not read make it UNCHECKABLE, the card named ("Pond Caller's effect isn't written").
- **Seeds are the app's**: the deck's print and the item's id, so re-checking the same item on the same deck deals the same
  hands on purpose, and a new deck version deals new ones.
- **Where readings live**: the brain's own records, `ai/brain/<deck>.checks.json` (`BrainChecks`, keyed by the entry's
  `LinePrint` and the deck's print; device-only, since each device runs a check again rather than trusting a copy; on
  `DeckLearning`'s list). `Play.check` keeps meaning a verifying run, written only by wave 1's `AiLearn.check`, so the
  table's read of `trust` never changes. `BrainItems` reads the records: CONTRADICTED outranks a check on blanks; MEASURED
  is a new computed state.
- **`brain_check`** (the tier of `playbook_check`; a crew's profile never blocks the app's proof tools,
  `RunProfile.PROOF_TOOLS`, the person's tiers still do): wave 1's verifying run, then the reach. One check function, two
  hosts: on the desk a `checker` task on the conversation's crew (a lane of its own, one at a time, seen and stoppable;
  `Roles.CHECKER`, which no agent can start); elsewhere, inline off the frame thread, as `playbook_check` runs.
- **MATCHUP** (`MatchupCheck`): measured by the person's own games against that deck (by id or name; never Ai's or
  simulated), won k of n with its Wilson 95 % range. A claimed rate the range holds is MEASURED, one it excludes
  CONTRADICTED, and under 8 games it is said ("4 games played"), never raised. `brain_check` runs it on matchup entries.
- **A claimed rate** ("about 70 % of the time", read by `Numbers`): the line runs on 200 hands, and the claim inside the
  run's 95 % range is MEASURED, outside it CONTRADICTED (`LineReach.judgeClaim`) — the app's count against the words. Only a rate is
  a claim — a percentage, odds or a probability; "Level 4", "2 materials" or "3000 ATK" claim nothing and run 40 hands
  (`LineReach.handsFor`). **The rate measured is a proof** (`BrainChecks.sources`, tool `line_reach`): a guide entry that
  later writes it passes `Evidence.judge` from the brain's record on this deck print, its proof stamped with the print and
  the effects' library, stale when either moves. The range decides the brain's state; Evidence decides whether a number
  may be written.
- **CARD** (`CardCheck`): every card the entry names known to the pool and held by the deck — main, extra or side, by
  `CardIdentity`: SHOWN; a card this version of the deck does not hold, STALE "not in this version of the deck" (cut since,
  never refuted); a name the pool does not know, UNCHECKABLE until fixed.
- **After a sync** that brings Ai's files or Prep's games, the open deck's matchups are measured again (cheap, no engine);
  a line's run stays the person's or Sleep's.
- **A card's role** (`StarterRole`): "its best starter", "a starter", "an extender", "a brick" read off the Mapper's
  starter table — what the card reaches alone and beside each partner. Only a table of this deck print with these scripts
  is read (`StarterRun.stale`); another's is said ("map its starters again"). "Best" is the table's measure, said in words:
  the most boards alone of any one card. A row cut short, or a table stopped before the card, is never held against it.
  The table knows only the written effects: while any card of the deck (main or extra) is inert for the mapper or has an
  open warning, what would be a contradiction is UNCHECKABLE "on the written effects …; N of the deck's cards are not
  written yet (…)".
- **The Mapper's corroboration** (`MapperCorroboration`): a live board in the library of this deck print and these scripts
  holding everything a line's end board names, reached from a starter made only of the line's needs. It is said beside the
  run, and raises a line whose run had too few hands decided to MEASURED; it never contradicts — the Mapper not finding a
  board says nothing of a line.
- **The end board** (the review): a line with none is UNCHECKABLE by both checks, "no end board to reach"; a run that
  makes every step without its board is not followed (`LineReachTest`, `LineCheckTest`).
- **Device-only, said**: every reading from the brain's own records ends "(checked on this device)" (`BrainItems.here`).
- **Forget everything** stops every crew (nothing it writes after is kept), takes this desk's schedules out of the synced
  list and keeps every other desk's — a deletion merges as gone everywhere — and the desk's id is new after.

### 12.4 W.3 planned, and W.3a as built (2026-12-01)

**How "not degraded" is measured** — the heart of Sleep, by code, against what was frozen before any model sees the brain:
the probes (recall at the table by the cue's own function at the cue's budget, recall in chat, and on Deep the answer
probes with paired non-inferiority and "underpowered" never read as passed), the invariants as set diffs of the brain
before and after, each op judged alone so a breach refuses that op only, a merged CHECKED line re-checked under its new
print, a canary of every way to degrade, and a second sleep on a slept brain finding nothing. Size is reported, never
gated: that is "compact".

**The review of the plan added five rules** (2026-12-01), each a rule of the gate and a case of the canary:
1. **The person's words stay byte for byte.** An item whose source is the person is never reworded, restated or distilled
   by Ai. It may be linked, forwarded or cooled; merged, its title and body are carried whole into the successor, still
   marked theirs.
2. **Attributions survive.** Every "(per <author>)" in the guide stays, and every author's source stays on the item that
   holds it.
3. **Refutations are facts.** A CONTRADICTED item is never merged away, archived or cooled: it is what stops Ai learning a
   wrong line again.
4. **Sync follows the forwards.** A device that has not seen a sleep may edit an entry the sleep merged away: on sync the
   edit follows the forward to its successor (if newer), its sources joining, and the old id is never an entry again
   (`SyncMerges.playbook`, both ways round).
5. **Who applies what** — kai's to decide (§13, 7).

**Slices**: W.3a light (code only); W.3b re-check (part 1); W.3c merge and distil by Ai (`MODE_SLEEP`); W.3d Deep and
O.3d's batches (the answer probes at half price, both sides in one record); W.3e suggestions, the rhythm and sync of
Sleep's files.

**W.3a, as built** (`core/ai/brain/sleep`):
- **Freeze** (`SleepProbes.draw`): table probes for every checked, measured or shown entry that names a card, at a hand
  holding its needs (else its cards), its matchup and its going, scored by `DuelGuide.playbook` untouched; chat probes, an
  item's kind and cards through `BrainItems.search`, top five. Only probes that pass before are kept, frozen in the
  record.
- **Find** (`SleepFind`): entries that say the same word for word (sources, date, confidence and check aside) proposed as
  one, kept as the best-known of them with every source carried; items said, stale or uncheckable, untouched 60 days and
  of low importance (state, whose word, recency) proposed cold — never pinned, contradicted, checked or measured, and
  never the last warm entry about a card, a matchup or a kind. The person's own notes do not cool in W.3a (their word
  weighs two).
- **The gate** (`SleepGate`): twelve rules — kept, sources, numbers, ids, pinned, checks, the person's words,
  attributions, refutations, floors, guide entries, recall — each naming its item. `judge` holds each op alone, then
  together, refusing last first.
- **The changeset** (`SleepOps`, `SleepRecord`): cool and merge, each with its revisions and the entries as they were.
  **Nothing applies until the person keeps it**, held to the gate again against the brain as it is then; an entry edited
  since wins and the op is dropped and said; undo restores the originals by id. Only the latest sleep's ops can be kept
  or undone; a new sleep folds the last one in.
- **Where it lives**: `brain/<deck>/items.json` (marks: cold, pinned, guide forwards), `archive.json` (merged entries,
  whole) and `sleep/<n>.json`, device-only (under `brain/`, as `InboundPath.aiPrivate` keeps it) until W.3e; deleted with
  the deck (`DeckLearning.folders`). The playbook's `forwards` sync with it (`OldDataTest` holds the old shape).
- **The table untouched** (the regional rule): the cue reads no mark. Cooling changes what the brain dialog shows; whether
  a cold item leaves the cue's block waits for after Dec 7: nothing at the table reads a mark until then.
- **In the app**: the brain dialog's **Sleep** runs a light sleep of the deck and **Review sleep n** lists its changes with
  Keep and Undo each, the refused ones with the rule that refused them, and the recall before and after.
- **Tests**: `SleepTest` (the canary's twelve cases, the light sleep, refusal per op, idempotence, an edit meanwhile, undo),
  `SyncMergesTest` (forwards both ways), `SleepHolderTest` (through the app), `DeckLearningTest`, `OldDataTest`.

### 12.5 W.3b, the re-check (2026-12-01)

- **Part 1** (`SleepRecheck`): the stale items run again on the deck and the effects as they are, cheapest first — cards,
  matchups, then at most eight lines a sleep (the rest said, for the next) — by the app's own checks (`AiBrainTools.measure`,
  the same `brain_check` runs, split so a run's records can be held without being written; never wave 1's verifying run,
  which alone writes a line as verified). Each item's new records are a **restate** op carrying the records it made and the
  ones they replace: kept by the person like any op, undone whole.
- **The rule of runs** (the gate's thirteenth): no check record is taken away, only put in place of by a newer one of its
  item and kind, and no item's state rises without a new record or a new check behind it — not by a record removed, an
  older one, or a word typed (`SleepRecheckTest.noStateRisesWithoutARun`).
- **Missing effects on the way down** (the review): a run since a line's check that could not play it — a card whose effect
  is no longer written — reads **uncheckable**, never contradicted and never still checked; a checked line whose card is
  inert now reads so too, naming the card (`BrainItems`; `SleepRecheckTest` runs it through the real `LineReach` on the
  goldfish's cards).
- The record says what it ran and what waits.

### 12.6 W.3c, merge and distil by Ai (2026-12-01)

- **It proposes, never writes** (`AiSession.MODE_SLEEP`, its `AiModes` row: no deck, no other deck, no advisor). Each call
  shows the model one cluster of near-duplicates (same kind, cards alike at 0.8, titles at 0.6; never a checked,
  contradicted or pinned entry, never a word-for-word pair, which code merges) or one label of the guide (three entries or
  more, none holding a proven number), and offers **`sleep_propose` alone** — nothing that writes, no `brain_check` or
  `playbook_check`, no `consult` (`SleepSweepRunTest` holds the offered tools to that one). Its answer becomes an op with its
  before (`SleepBrief.read`), held to the same gate on the same frozen probes; only the person's Keep, gated again, writes.
- **Ai writes only words.** A merge keeps the oldest entry's id and its structure — a line's needs, steps, end board and
  going — and every card of the group, so a line's check and records still stand for what they ran; the successor's old
  words are archived. A reword keeps its id. A distil writes a label's entries as fewer, each old id forwarded to the new
  entry that carries it, never to "the label"; a label never falls under a tenth of its words.
- **Outside words in their envelope**: an author's entry reaches the model inside `Untrusted.wrap`; the person's is marked
  to be carried word for word. `SleepSweepTest`: a planted instruction stays inside its envelope, a paraphrase of kai's
  note and a reword of it are refused by the rule of the person's words, a distil that drops a "(per …)" or leaves an entry
  unforwarded is refused, and a merge carrying everything passes and undoes exactly.
- **Its minutes and its cost**: the person gives Sleep with Ai its minutes; what they did not reach is said ("N not
  reached"), never half-done; the review says what Ai's part cost at list prices, or that it is not known for that model.
  On the desk it runs as a task of its own crew, seen and stoppable. When ops clash, cools give way first.
- **Not yet**: a plan's command-line app (it needs a tool server of the sleep's own, as a course study's step has), and a
  profile of its own beyond the minutes. Both are W.3d's, with the batches.

### 12.7 W.3d, Deep: the answer probes, batches, and a plan's app (2026-12-01)

- **The answer probes** (`SleepAnswers`): up to 40 questions code can grade, drawn from the frozen brain — a line's needs
  (as a set), a decision's card, a matchup's deck, a ruling's source — each asked twice on each side. Each ask is **one
  message of its side's own brain**: its core block (the guide, the entries in view) and what `brain_search` returns on
  that side for the question, run by the app — no tools, so every path asks the same way and a batch can carry it.
  `SleepAnswersTest`: a difference planted between the two sides shows in a scripted model's answers.
- **The reading**: paired by question; the drop's 90 % one-sided upper bound under 5 points passes; a drop shown worse
  keeps Ai's ops for the person, offered as Undo; fewer than 20 answered pairs is **underpowered**, never passed. An ask
  that errored or expired is asked once more inline, else counts neither way.
- **Batches** (O.3d, Anthropic's API): every ask in one batch at half price; the record keeps the batch's id, says
  "waiting for the batch", survives a restart, and is finished by `sleepResume` (whenever the brain opens) once the batch
  has ended, its results read by `custom_id`. `SleepDeepTest`: a waiting batch, resumed by its id, results shuffled, one
  errored ask answered again inline, one that fails twice not answered.
- **The cost said first**: Deep… shows the questions, the answers and "≈ $x at list prices" (halved when batched) or
  "about N calls of your plan"; the person starts it; the review shows what it said before beside what it spent.
- **A plan's command-line app**: the sweep reaches `sleep_propose` through a tool server of its own serving it alone; the
  probes through one serving nothing. No batches there; the cost is the plan's calls.
- **Not yet**: Sleep's own profile beyond its minutes; the exam before and after a sleep is W.3e's.

### 12.8 Blind work never on Codex (the review of W.3d, 2026-12-01)

- Codex's read-only sandbox reads any file through its shell, and a sleep's frozen probes, Deep's questions and their
  answers are on this computer (`brain/<deck>/sleep/<n>.json`). So **Sleep with Ai and Deep refuse a Codex connection**;
  the light sleep, code alone, runs anywhere (`SleepDeepTest.codexGetsTheBlindWorkRefusalAndLightStillRuns`).
- **One refusal for every blind test kept on disk**: `BlindWork.refusal` (core) — the course exam (1.1.47), Shootout's
  exam and ablation (`ShootoutTools.heldOutRefusal` delegates to it), and Sleep. A new feature whose test is kept on this
  computer calls it too.

### 12.9 W.3e, suggestions, one job a deck, and the exam beside each sleep (2026-12-01)

- **Suggested** (`SleepSuggest`): the deck changed since the last sleep, 30 entries new or changed since it, a week with
  anything learned, or 30 entries and no sleep yet — a line beside the deck's brain ("Sleep suggested: …"), never a
  sleep started alone. A line needs no switch, so there is no `ai.sleepSuggest` preference.
- **One learning job a deck**: a sleep refuses while a course study or a Fine Tuning run works on its deck, or another
  sleep does (`learningBusy`, `oneJob`; `SleepHolderTest`). A study that starts during a sleep is held by the gate's own
  rule — an entry edited meanwhile wins at Keep. Blocking a study's start while a sleep runs touches the study's path and
  waits for after Dec 7.
- **Held awake**: Sleep with Ai and Deep hold Android's `AiWorkService` (`Platform.keepAwake("sleep", …)`) as a study does.
- **The exam beside each sleep**: the record keeps the deck's latest exam when it began (its first choices, when) — the
  measure across sleeps, never a probe; the next exam the person sits reads against it.
- **Waiting, with why**:
  - *A sleep on a rhythm*: closed (kai, 2026-12-01, §13.8) — Sleep is suggested and started by the person, never
    scheduled, and every op waits for the Keep (§13.7).
  - *Sleep's own files syncing* (marks, archive, records under `brain/<deck>/`, device-only now): the playbook's forwards
    already sync and are followed (addition 4); the marks and the archive need merge rules of their own — a pin on either
    device kept, an archive as a union — and a record is a device's own. Next, beside W.4's sync work.

### 12.10 W.4 planned (approved 2026-12-01)

- **W.4a** packages (one immutable file a version, a manifest), the deck scope binding, `ygo.test`, packages run
  deterministic (seeded `Math.random`, `Date`), `code_run`.
- **W.4b** admission gates 0–5 by code. **The mutation kinds** (the app's own rewriter, so "half killed" means these): a
  comparison flipped (`<`↔`>=`, `>`↔`<=`, `==`↔`!=`); a bound moved by one (an integer literal ±1); `&&`↔`||`; a numeric
  constant replaced (0, 1, its negation); a branch dropped (an `if` body emptied); a return replaced by its type's zero.
  Up to 20 a package (10 on a phone), in 3 minutes on the desk (1 on a phone); a mutant that times out counts as
  survived; under half killed refuses, naming the survivors.
- **W.4c** the critic as a `critic` role (look-only through its own tool server; never on Codex), a veto only, failing
  closed; `code_propose`.
- **W.4d** a package's numbers: proof `code:<name>@v<n>`, **always shown apart from the app's own** wherever a number
  shows its proof — "computed by Ai's code (pkg@v3)" against "computed by the app"; satisfies `Evidence.judge` while the
  switch is on (on by default, `INTERNAL`); never raises CHECKED or MEASURED; a package Sleep's re-test unmounts makes its
  proofs STALE.
- **W.4e** typed outputs: a `target` into the goldfish's and the Mapper's presets marked `by: ai`; a `classifier` into
  Shootout's patterns and **into Prep as a reading of its own, labelled Ai's code — never folded into `EventOdds` or
  `TestStats`** (EventOdds byte-identical with or without one). A `prior` waits for after Dec 7 and is gated as a search
  version.
- **W.4f** agents as roles, after O.4b.

### 12.11 W.4a and W.4b, the package and admission by code (2026-12-01)

- **The package** (`core/ai/code`, `CodePackage`): `function main(args, ygo)` answering `{lines, answer, claims}`, its
  tests, an example of its arguments; one immutable file a version (`code/<deck>/<name>@<n>.json`) and a manifest naming
  the version in use; a version is never written over (`CodeCodec.refusal`).
- **The harness** (`PackageHarness`): every run deterministic — `Math.random` seeded, `Date` fixed at the epoch — with
  `ygo.test` (`case`, `eq`, `near`, `throws`, `seeded`); a test run's report is data the app reads.
- **Admission by code** (`Admit`), each gate named and kept in its `Admission`, the first failure ending it:
  0. deterministic (the harness); 1. its tests pass, twice, the same; 2. **real** — some test checks against the app's own
  maths, instruments, simulation or engine (a test that only repeats main's answer proves nothing; a literal both in main
  and expected is flagged for the critic); 3. **mutants** — the rewriter's six kinds (§12.10), up to 20 (10 on a phone) in
  3 minutes (1 on a phone), a timeout survived, under half caught refused with the survivors named; 4. **a second way** —
  a number it answers is held, in one assertion, against the app's own; 5. its output decodes for its kind (target,
  classifier, prior).
- **Tests** (`AdmissionTest`, in the World's real sandbox): a good package admitted through all six; no tests, a failing
  test, a snapshot-only test, tests too weak for the mutants, a number never checked a second way and a classifier that
  does not decode, each refused by its own gate; the rewriter's kinds, never inside strings or comments; a version never
  written over.
- **Next (W.4a in the app)**: the store under `<data>/ai/code/`, `code_propose` and `code_run`, the deck scope binding
  and the read-only mount at `lib/deck/` in the deck's worlds.

### 12.12 W.4a, the library in the app (2026-12-01)

- **The tools** (`core/ai/code/CodeTools`): `code_propose` (a change, scoped to the deck in a crew), `code_run` and `code_list`
  (reading). The handler is `neue/ai/AiCodeTools.kt`, its logic `CodeLibrary`, one more line of `AiHost.handlers`.
- **Admission is each device's own** (the review of 8c2553f6): package files sync under `ai/code/<deck>/`; this device's
  admissions are `ai/brain/<deck>/admitted.json` (device-only, `InboundPath.aiPrivate`), keyed by the SHA-256 of the
  package file's text. A record that arrived inside a file, or one for other bytes, never admits it here: `code_run` runs
  the gates here first, and a file changed by a byte is not admitted. A phone uses the 10-mutant budget.
- **`code_run` runs in the World's sandbox** (`JsRuntime`'s time, instruction and memory limits, no host access): a main
  that never ends is stopped and said, before admission (the gates are stopped) and after (`CodeLibraryTest`).
- **`lib/deck/`** in every world: the builder's deck's package files admitted here, read-only.
- The library is deleted with its deck (`DeckLearning.folders`) and by Forget everything (`CodePaths.FOLDER`).
- **Not yet**: a `code:` proof in `Evidence.judge` is W.4d — its test (a synced record without a local one does not satisfy
  it) lands with it, on `admittedHere`.

### 12.13 W.4c, the critic (2026-12-01)

- **`CodeCritic`** (core) and `Roles.CRITIC` (not among the roles an agent may start): after the gates pass, a model is
  handed the package and the gates' record and **one tool, its verdict** (`critic_verdict`), served by a tool server of its
  own on a plan's app — it reads nothing else and writes nothing.
- **A veto only**: its gate is appended to the admission (`withVerdict`), so a pass never admits what the gates refused,
  and the critic is not asked when they did.
- **Fails closed**: no connection, Codex (which runs what it reads), an error, or anything but a clear pass or veto is a
  veto — "not judged (…): a package goes in only past the critic".
- It runs wherever a package is admitted on this device: `code_propose`, and the first `code_run` of a package that arrived.
- Tests: `CodeCriticTest`, and `CodeLibraryTest.theCriticOnlyVetoesAndFailsClosed`.

### 12.14 W.4d, a package's numbers (2026-12-01)

- **The proof**: `code_run` writes "code <name>@<v> #<hash>" atop its answer; a number written from it is proved by a
  `Proof` whose `code` names the package and its file's hash (`Evidence.CODE_RUN`, `codeOf`). It is a deck tool, so it goes
  stale with the deck.
- **Only where admitted here**: `Evidence.judge` counts a `code_run` answer only through its caller's `admitted` — by
  default none. The guide's writer passes `AiCodeTools.admittedSource`: the person's switch (`AiPrefs.codeProofs`, on,
  `INTERNAL`) and the package admitted on this device for the exact file it ran. A record that came by sync, or a file
  changed by a byte, vouches for nothing (`CodeLibraryTest`).
- **Always apart**: wherever a number shows its proof — the living guide, the Library, the brain — it says "computed by
  Ai's code (name@v)" against "computed by the app" (`Evidence.proofWords`). In the brain it is **shown**, never checked or
  measured (`BrainItems.guide`).
- **Unmounted, stale**: when a package's version leaves use, its numbers go STALE (`Evidence.unmounted`, run by the library
  on each admission). Sleep's re-test of packages will call the same.
- Tests: `CodeProofTest`, `CodeLibraryTest.aNumberFromCodeVouchesOnlyWhileAdmittedHereForItsExactFile`.

### 12.15 W.4e, typed outputs put where they belong (2026-12-01)

- **`code_apply`** (a change, in the deck's scope, under a `brain:<deck>` claim for a worker) runs an admitted package and
  puts its answer where it belongs, always marked Ai's code and never over the person's own:
  - **a target** answers `{name, goldfish: [conditions], mapper: {preset}}` (admission now checks the conditions read as
    the goldfish's own, `Admit.decodes`); its end board joins the goldfish's targets and its preset the Mapper's, both
    Ai's (`EndBoard.AI`, `BoardPreset.AI`), named "<name> (Ai's code pkg@v)";
  - **a classifier** (hands → class names) is kept as **a reading of its own** (`CodeReading`,
    `ai/code/<deck>/readings/<name>.json`) and shown on Prep's Plan tab under the odds: "Readings of Ai's code · not part
    of your odds". `EventOdds` and `TestStats` never read it, held by `CodeReadingLawTest`.
- **Not yet**: a classifier's classes as Shootout's patterns (S4.2's pooled fit reading them as one more grouping) — the
  pattern read is a fit, and joins after its own test of a planted classifier. A `prior` waits for after Dec 7, gated as a
  search version.
- Tests: `AdmissionTest.aTargetAnswersAnEndBoardThatReadsAndAClassifierHandsToClasses`,
  `CodeLibraryTest.aClassifierIsKeptAsAReadingOfItsOwnLabelledAiCode`, `CodeReadingLawTest`.

### 12.16 W.4f, agents as roles (2026-12-01)

- **An `agent` package answers its recipe** (`AgentRecipe`): instructions, tools from **the allow-list for agents**
  (`AgentRecipe.ALLOW`: card and deck look-ups, the playbook's and brain's reads, `run_instrument`, `code_run`,
  `calculate`, `hand_odds` — never drawn from `AiTools.readOnly`), the library packages it may run, and at most 30 steps.
  Admission reads the recipe as spawning does, so an outward or writing tool is refused by name at the gate.
- **Admitted, it is a role**: `agent_spawn` with role `agent:<name>` runs the open deck's package here (the gates and the
  critic first if it arrived) and starts its recipe as a look-only task under the crew's profile. Its report comes back
  inside `Untrusted.wrap`, like every agent's.
- **Held at the host**: its tools are its recipe's alone, and `code_run` runs only the packages it names (`AiHost`).
- A task of an agent package stopped by the app closing is not taken up again by itself (its role is the deck's code, read
  at spawn): it stays stopped, as a task of a role no longer listed does.
- Tests: `AgentRecipeTest`.

### 12.17 The red team of W.4 and O.4 (2026-12-01)

- **Arguments are data**: `PackageHarness.run` parses them as JSON and hands them over as a string literal the script
  parses — before, Ai could paste code beside `main` and have a package "compute" any number (`argumentsAreDataNeverCode`).
- **A package reads cards, decks, groups and banlists only** (`cardsAndDecks`): never a world's files or Ai's knowledge,
  which change after admission.
- **The critic reads it whole or not at all**: a main or tests past 12,000 characters is refused, never cut.
- **The models are recorded** (the review of W.4c): the author's model (the `code_propose` call's connection) and the
  critic's are kept in the `Admission`; when they are one model the answer, its summary (so the crew's review) and the
  library's line say "checked by the same model that wrote it".
- **Said apart everywhere**: the ledger's marks in prompts read "computed by Ai's code (…), not checked by the app", and
  the review's undo of the manifest makes a package's numbers stale.
- **Taint on every path**: a task offered the provider's own web is tainted from its start; a note carries its sender's
  taint; reading a deck's knowledge while a tainted write waits takes on its sources.
- **The review**: files are read for it after any asking, just before the tool runs; one deck for the checks and the tool
  (a write naming none or "open" is given it); `memory` "deck" is the `notes:<deck>` resource (the deck's notes file);
  the review's files under one lock, off the frame thread.
- **Under a crew** `undo` and `run_action` are the person's, as `edit_deck` is.
- Left as said: a cancelled admission's mutants run out their time (at most 3 minutes); Prep shows a synced reading
  without asking this device's admission — it is labelled Ai's code and never in the odds.

### 12.18 W.5a, the miners and hypotheses fixed in advance — off (2026-12-01)

- **Off by default** (`AiPrefs.brainInsights`, the person's, `INTERNAL`): the regional rule. With it off, both tools refuse.
- **Miners** (`core/ai/brain/insight/Miners.kt`, pure): *losses by card* over the person's own games of the deck (people's
  games, never one Ai logged, never a draw; the opening hand where kept, else the key cards; at least 5 games, 15 points
  over the deck's rate), and *disagreements* (entries a run contradicts). The other miners (misplays, dead ends,
  Shootout's lifts) are next. `InsightLawTest`: nothing in `insight/` names the exam, a held-out replay or the gate set.
- **A candidate is "the app found this pattern"**: never a check, never an entry's state, never a guide number — nothing in
  W.5a writes an entry, the ledger or the playbook (the review of the plan). `brain_candidates` lists them.
- **Hypotheses, fixed first** (`Hypotheses`, `brain_hypothesis`, `brain/<deck>/hypotheses.json`, this device's): from a
  candidate only (none blind), Ai's statement and what would show it; the experiment is the ledger's rate — loss rate with
  the card against without — **on the person's games logged after registration only**, 20 a side. The family is every
  hypothesis the deck will have: the k-th spends 5 % / 2^(k+1), so registering one at a time never escapes the correction.
  Supported, refuted or inconclusive by code, and never judged again; a refuted one is never registered again.
- **Not before Dec 7**: a supported hypothesis becoming a MEASURED principle in the playbook — the table's cue reads the
  playbook. It waits as a hypothesis.
- Tests: `InsightTest` (a planted pattern found and supported, a null supported in at most 2 of 40, nothing counted
  before registration, Ai's games never counted, none blind or twice), `InsightLawTest`.

### 12.19 W.5b, paired seats — the harness only (2026-12-01)

- **The flaw** (§12.4's "before W.5 gates anything"): a seat's name is part of its view, and every search seeds its worlds
  from the view (`Seen.fingerprint`); the ladder named seats by player ("Search v1 · Fast (1)"), so a candidate and its
  parent on one seed were never dealt the same worlds, and their "paired" games were not paired.
- **The fix, in the harness**: `MatchTable.seatName(i)` ("Seat 1", "Seat 2") names every seat of `LadderRun` and
  `MatchSeries` by its place; who plays is kept as the seat's connection and model, as before. The search seat itself,
  its fingerprint and its play are untouched (the regional rule).
- **Not yet**: reading v1's p 0.062 and the tuning sweep again through it is a ladder run — after Dec 7, with W.5c.
- Test: `PairedSeatsTest` — two arms with different players on one seed see the same table from either seat.
- **Never paired or pooled across the change** (the review): ladder games and series runs carry `pairing`
  (`MatchTable.PAIRING`, 2; absent reads as 1). The ladder's ratings and gate read only the current pairing
  (`LadderBook.on`); older games are kept and listed apart (`earlierPairing`); an older series run says it was played before
  seats were named by place, and is read as unpaired. Ai vs Ai's own seats (`BrainSeries`) were never renamed — the dialog
  names them by player in both arms alike — so its pairs cross no such change. Tests: `PairingVersionTest`, `OldDataTest`.

### 12.20 W.6a, the brain measured (2026-12-01)

- **`BrainMeasure`** (core), `brain_measure` (reading) and Test scores' last section ("Does the brain make Ai play better",
  on the builder's deck), each measure with what it rests on:
  - **the exam against its control** — the newest learned sitting against the newest control of the same version, on the
    positions both asked (`ExamLog.compare`); with no control sat, "not measured against nothing learned" (kai's baseline
    waits for after Dec 6);
  - **predictions split by the brain behind them**: `Prediction.brainChecked` (new, a default of null: older predictions
    read unchanged) is how many of the deck in play's playbook entries stood checked when Ai spoke — Ai's seat's deck at a
    duel, the event's for a round; each group scored by Brier with how many, "not measured" under 20 settled;
  - **the report's scores beside them**, said as Ai's own estimate, never a measure.
- **Stored**: `ai/predictions.json` entries gain `brainChecked` (release notes).
- Ai vs Ai with against without the brain is W.6b.
- Tests: `BrainMeasureTest` (empty reads as not measured, never 0; split and scored; the report its own estimate).

### 12.21 W.6b's code, Ai vs Ai with the brain against without — off (2026-12-01)

- **A seat without its brain** (`MatchSeat.noBrain`, the Ai vs Ai dialog's More options › Without its brain, *Both with it*
  by default): that seat plays with no guide, no combos, no playbook and no study tools. Recorded on the result
  (`ResultSeat.noBrain`, a default of false: older records read unchanged).
- **Paired by deal** (`BrainSeries`): the deck's seat with its brain and without, on the same seed, seat and opponent deck;
  the difference in wins with Newcombe's 95 % range and McNemar's p; unpaired games said and never counted. It stands in
  `brain_measure` and Test scores' last section.
- **Run by the person only**: a pair is two matches the person starts with the same seed, one each way — nothing plays
  by itself. It is a match-table option, so it ships off and is run after the regional (Dec 7). An automatic series runner
  waits with it.
- **Stored**: duel records' seats gain `noBrain` (release notes).
- Tests: `BrainSeriesTest`.

## 13. kai's decisions (2026-11-30)

1. **Sleep is suggested and started by hand**, or, when the person tells Ai to, **on a regular basis**: Ai creates a
   standing schedule with `schedule_run` (`O.md` §8.4), whose confirm card always shows the rhythm, the profile and the
   budget per run. The person's yes is the telling.
2. **Trust Ai's admitted code for numbers in the guide** (§5.5). kai asked why it would be off; the reason is that
   admission proves the code is *tested*, not that its model of the game is right — a constant typed into the code
   passes every test. Decided: **on by default**, because admission (real tests, mutants, a critic) is a high bar, with
   three things kept:
   - the number is shown as "computed by Ai's code (name)";
   - it never raises an item to CHECKED or MEASURED;
   - the switch stays the person's (`INTERNAL`).
3. **Ai at the table against itself with and without the brain** runs on the person's word, per deck, **and in
   self-study runs whose profile allows matches** (`O.md` §8.1, `matches`).
4. **Subscriptions work.** Helper loops refused a plan's command-line app only because they borrowed the panel's backend,
   whose tool server serves every tool. The critic (§5.3, gate 6) runs as its own task with its own tool server serving
   look-only tools (`ownMcp`, as course studies do), so admission works on Claude Code or Codex plans too. It still fails
   closed when no connection can run it.
5. **Unwritten cards are one ask**: "write these N cards to check M lines", with its cost, one click. Under a profile
   that allows the engine (`O.md` §9), Ai writes them itself within the profile's effects budget, and a line checked
   through a script Ai wrote unasked says so until the script is played or reviewed.
6. **Ai has full control except what is destructive**, spawns agents and consults advisors: `O.md`, Phase O, the
   orchestration this phase now runs on (W's checks, Sleep and critic are crew tasks; its `agent` packages are roles).
7. **Decided (kai, 2026-12-01, relayed by the reviewing session): always the person's Keep.** No "apply what passes" —
   code-only or otherwise, scheduled or not: every op of a sleep waits for the person's Keep, as it does today.
8. **Decided (kai, 2026-12-01, relayed): Sleep is suggested, never scheduled.** No schedule kind for a sleep; the
   suggestion and the person's own start stay the only ways one begins (§12.9's "sleep on a rhythm" is closed).

### 12.27 Cue cooling, off (2026-12-02)

- **What it is** (§8.2's "cooling, never deleting", held back by the regional rule in §12.9): with `AiPrefs.sleepCueCooling`
  on — and the table's retrieval (`brainRetrieval`) on, since only it reads the brain — the table's playbook block ranks the
  items Sleep cooled (`brain/<deck>/items.json`'s `cold`) after every warm one: a cold item fills only room the warm ones
  left, never puts one out, and is never deleted (`PlaybookSearch.ByState.cold`, read in `brainByState`).
- **Off by default**, synced, the person's alone (`AiSettings.INTERNAL`); its Settings row is "Cooled items at the table".
  Off, or with no cold marks, the table reads exactly as W.2b left it (the same ranking: the cold key sorts first and is
  equal for all).
- Test: `PlaybookByStateTest.aColdEntryComesAfterEveryWarmOneAndOnlyInRoomLeft` — a checked entry, cooled, comes last; all
  three shown with room; with room for two the cold one is the one left out.

### 12.28 Slice i: W.5a's promotion path, behind the insights (2026-12-02)

- **What it is** (§12.18's "not before Dec 7"): a hypothesis the person's own later games **supported** — its two sides full,
  never promoted before — becomes a PRINCIPLE in the deck's playbook (`Promotion`), **only by the person's click**: the brain
  dialog lists each supported hypothesis with *Add to the playbook* (`AiState.promoteHypothesis`); no tool reaches it, so
  Ai never promotes. With `brainInsights` off (the default) nothing is listed and the call refuses.
- **Its state is the record's, never the words'**: a `BrainCheck` of kind `insight`, MEASURED, carrying the experiment's
  own counts ("with Raigeki: lost 14 of 20; without: 6 of 20, on your games logged after the hypothesis was registered",
  its p under its alpha), on the entry's `LinePrint` — so an edit to the entry lets it go, as any check. Without the record
  the entry reads SAID.
- **Once**: `Hypothesis.promoted` keeps the entry's id (a defaulted field; an older file reads with nothing made) and a
  second click is refused; the entry's source is `hypothesis <id>`, which a twin is known by.
- **The table**: an entry made this way is in the playbook the cue reads, so it reaches the table only after the person turned
  the insights on and pressed Add — the regional rule's "behind a switch", by two of the person's own acts.
- Tests: `PromotionTest` (only supported, full, not yet made; the entry kept and MEASURED by its own counts, SAID without
  the record; an older file reads), `PromotionClickTest` (off refuses; on, the click writes the entry, the record and the
  hypothesis's mark; a second click refused, one entry). `InsightLawTest` still holds: nothing in `insight/` reads the exam.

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

### 12.22 Slice c planned: W.2b, decisions and rulings checked (2026-12-01)

What exists (read for this slice): `Play` has `situation`, `choice` (free text), `cards`, `againstId`, `going`, no
"always/usually" field; `LinePrint.of` hashes only kind, needs, steps, end board and going; `brain_check` refuses every kind
but LINE, MATCHUP and CARD (`AiBrainTools.MEASURED_KINDS`, held by `CrewsTest`). The misplay finder: `Decisions.of(game)` →
`Decision(seat, at, end, by, actions, tags)`; `Review.judge(game, d, kit, prior, version, strength, words…)` →
`Judged(drop, mark, complete, why…)`, matching through `DecisionRoots.matches`, whose untagged branch reads any typed
actions charitably. `DuelCommand.parse(text, state, seat, catalog, secret = header.seed)` → `Parsed.Actions`. Replays are
`<data>/duel/replays/<id>.json` (`DuelRecord`; `header.seats[i].deckId` says who played what). `DuelPosition.of` gives the
names a seat sees.

The plan, c1 (this push):
- **`DecisionCheck`** (core): the moments are code's — every `Decisions.of` decision of the seat that played this deck,
  in the person's kept replays, against `againstId` when the entry names one, where every card the entry names stands in
  that seat's view (hand or field). At most 8, chosen by the app's seed. At each, the choice is parsed as a typed move from
  that seat (a choice that never parses is UNCHECKABLE, said), wrapped as a decision of its own and weighed by
  `Review.judge` itself (no new judge). Within an inaccuracy (`Mark.of(drop) == null`) passes; a miss counts against the
  entry only where the search was complete, else "not judged". "Always"/"never" in its words asks every judged moment,
  otherwise most. Under 3 moments found, or 3 judged: UNCHECKABLE ("2 moments seen").
- **`LinePrint`** of a DECISION also hashes its situation and choice, so an edited decision's record goes stale. Nothing
  wrote a print for a decision before (they were refused).
- **RULING**: SHOWN with its source when one is YGOrganization's (OCG caveat) or Yugipedia's. CHECKED only by an engine
  position: its steps and end board played by `LineReach` on the effects engine, as a line is; a position that does not
  reach is never a contradiction (the engine may not encode the ruling), so it stays SHOWN, said.
- `brain_check` takes DECISION and RULING; `CrewsTest`'s refusal moves to a PRINCIPLE.

c2 (next push): **the table's retrieval by card id and state** (§7), behind a switch, off.

### 12.23 Slice c1: decisions and rulings checked (2026-12-01)

- **`DecisionCheck`** (core): the moments are the decisions the seat that played the deck made in the person's kept replays
  (`Decisions.of`, any phase, chains and responses included), against the entry's opponent deck when it names one, going
  first or second as it says, where every card the entry names stands in that seat's view (`DuelPosition`). At most 8,
  chosen by the seed of the deck's print and the entry. At each, the choice is parsed from that seat as a typed move
  (`DuelCommand.parse`, the replay's own seed for coordinates), wrapped as a decision of its own, and weighed by
  `Review.judge` itself at Fast with the search in use: within an inaccuracy passes, a miss counts only on a complete search
  (a cut search is "not judged"). "Always"/"never"/"every time" asks every judged moment, otherwise most. Under 3 moments or
  3 judged it is UNCHECKABLE, said with the count; a choice that is no move anywhere says to write it as a typed move.
- **`LinePrint`** hashes a DECISION's situation and choice too; every other kind's print is unchanged.
- **`RulingCheck`** (core): SHOWN with its YGOrganization (with the OCG caveat) or Yugipedia source, else SAID; CHECKED only
  when its steps and end board play out on the engine on every hand that decided (`LineReach`, as a line's run). A position
  that does not play out stays SHOWN, said ("may not encode this ruling"). `BrainItems` reads a CHECKED record.
- `brain_check` and Sleep's `measure` take DECISION and RULING (`MEASURED_KINDS`); the records are kinds `decision` and
  `ruling` in `BrainChecks`. `CrewsTest`'s refusal is a PRINCIPLE now.
- Nothing at the table changed: the judge is the misplay finder's, run only by `brain_check` or Sleep.
- Tests: `DecisionCheckTest` (the moments, the verdicts, too few, eight by seed, the print), `RulingCheckTest`,
  `CrewsTest.aDecisionIsCheckedAtTheMomentsItsReplaysHold`.

### 12.24 Slice c2: the table's retrieval by card id and state, off (2026-12-01)

- **`PlaybookSearch.ByState`** (`W.md` §7): a card's name read as its card (the canonical id, `CardIdentity`) and each
  entry's state as `BrainItems` computes it from the brain's records; at the table an entry weighs ×1.5 checked or
  measured, ×1.1 shown, ×0.7 stale, ×1 said or uncheckable, and a contradicted one is never shown. Each entry carries its
  state's tag (`[chk]`, `[msr]`, `[shown]`, `[stale]`, `[unchk]`, `[said]`).
- **Off by default**: `AiPrefs.brainRetrieval` (synced, `AiSettings.INTERNAL`: the person's alone). Off, `DuelAi` calls
  `DuelGuide.playbook` with no `by` and the table reads exactly as before — the ranking, the budget and the words. Ai vs Ai
  (`MatchTable`) and Sleep's probes never pass one.
- Tests: `PlaybookByStateTest` (off reads as it did, contradicted hidden, checked first and tagged, a card by id whatever
  its name).
- **The review of c1**, answered:
  - *The judge's prior is not the playbook*: `Review.judge` searches with `order = MovePrior.NONE`, and its prior is
    `searchPrior(h)` — the field's interaction cards as a chance of being in the other seat's hidden hand, else blank —
    so a decision entry never steers its own verdict (`DecisionJudgeLawTest`).
  - *A decision's print*: no code ever wrote a check onto a decision (the engine's run and the Mapper's Teach Ai stamp
    lines only), and a decision's check now needs its print (`Play.checked`): one with an older print, or none, reads as
    not checked (`OldDataTest.aDecisionWithACheckFromBeforeItsPrintHeldItsChoiceIsNotChecked`).

### 12.25 Slice e: W.5c, Regret's ties by a canonical key (2026-12-01)

- **`SearchVersion.ties`** ("" for every version before; `SearchVersions.CANONICAL`): with it, `Regret.choose` breaks a tie
  between ways of equal regret by `Regret.key` — the way's kind, then its cards and choices, padded — so an ordering that
  only reorders can never change which of equal ways is chosen. Without it the choice is exactly as before (the first met).
  The search seat and the misplay finder pass it from the version; v0 and v1 are unchanged.
- **The candidate is a version of its own** (`SearchVersions.canonicalTies(from, n)`): the version in use with canonical ties,
  judged against it, a proposed file — never a built-in number, which would hide a file of that number on kai's device.
  The app keeps it once the person runs the ladder (`Ladders.start`), and it plays at the table only if its gate passes
  (`SearchVersions.inUse`).
- **Its gate** (`LadderPlayTest.canonicalTiesGate`, `NEUE_W5C=1`): the candidate of v0 against v0 on the ladder's 24 fixed
  deals from both seats, at pairing 2, judged once every deal is played — never a deal added after the verdict.
- **Its verdict (run 2026-12-01, bench d9ee52917657, pairing 2): not passed** — 48 deals (24 seeds from both seats), 1 ahead,
  2 behind, 21 even; p 0.875 against a bar of 0.025. So it is kept as a candidate and never plays: the version in use stays
  v0. Most deals end the same either way (the two searches choose the same way when no tie decides). The seeds where they
  differ, from either seat: 6 (v2 first: won turn 8; v0 first: won turn 10), 8 (v2 first won by the limit; v0 first lost on
  life points turn 9), 9, 18, 19, 21 and 22 (the winner or the turn moves with who sits first). No deal was added after the
  verdict. Every deal is in the run's log.
- **The deals** (winner by seat, how, turn; seat 0 sits first):

  | Seed | v2 first, v0 second | v0 first, v2 second |
  |---|---|---|
  | 1 | 0 limit 11 | 0 limit 11 |
  | 2 | 0 lp 8 | 0 lp 8 |
  | 3 | 1 limit 11 | 1 limit 11 |
  | 4 | 1 limit 11 | 1 limit 11 |
  | 5 | 0 lp 7 | 0 lp 7 |
  | 6 | 0 lp 8 | 0 lp 10 |
  | 7 | 1 lp 7 | 1 lp 7 |
  | 8 | 0 limit 11 | 1 lp 9 |
  | 9 | 1 limit 11 | 1 lp 10 |
  | 10 | 0 lp 8 | 0 lp 10 |
  | 11 | 0 lp 10 | 0 limit 11 |
  | 12 | 1 limit 11 | 1 limit 11 |
  | 13 | 1 lp 10 | 1 lp 10 |
  | 14 | 1 limit 11 | 1 limit 11 |
  | 15 | 0 limit 11 | 0 limit 11 |
  | 16 | 1 lp 7 | 1 lp 7 |
  | 17 | 0 lp 9 | 0 lp 9 |
  | 18 | 1 limit 11 | 1 lp 7 |
  | 19 | 1 limit 11 | 0 limit 11 |
  | 20 | 0 lp 10 | 0 lp 10 |
  | 21 | 1 limit 11 | 1 lp 7 |
  | 22 | 1 limit 11 | 0 limit 11 |
  | 23 | 1 limit 11 | 1 limit 11 |
  | 24 | 1 limit 11 | 1 limit 11 |

- What it means for W.5d: the ordering's gate, a series on kai's deck, is still read with ties broken as before (v0), and
  the canonical key is ready if a later version takes it.

### 12.26 Slice f: W.5d and W.4's `prior` as players, off, and their series on kai's deck (2026-12-01)

- **The players** are the search in use with one thing changed, never a new version at the table:
  - **W.5d**: it reads the deck's checked playbook lines as a move order (`SearchPlayer(lines = true)`, wave 1's
    `PlaybookOrder`), handed only its own deck's lines (`MatchSeries.play(lines)` → `MatchTable.lines`, seat 0 only).
  - **W.4's `prior`**: it guesses the other seat's hand by a `prior` package's answer (`PriorPackage`: each card's chance in
    0…1, every card known, at most 300). The package is run through the code library, which refuses one not admitted on
    this device for its exact file, so a package not admitted here never feeds a search seat.
- **Their gate is a series on kai's deck** (`PlayerSeries`, core; `PlaybookSeries`, the app's): the search in use and the
  candidate each play the deck on the same deals against the web's field (seeds by share, each from both openers, best of
  three). The plan — deals, seeds, both openers, the opponents and the bar — is said before the first deal. It is judged
  once, by the sign test, only when every deal is played: a stopped run has no verdict, and a deal not in the plan is never
  counted. The verdict is kept on this device (`brain/<deck>/playbook-series.txt`).
- **Kai's to start**: Test scores › "Does the search play better reading the playbook" — Prepare says the plan and its time
  on this desk (both arms, about 2.5 games a match at the ladder's pace on Fast; no model, nothing spent), then Start.
  Nothing at the table changes, whatever the verdict, until kai says so.
- Tests: `PlayerSeriesTest` (the plan fixed and said, judged once on every deal and never on a stopped run or an added deal;
  a prior only from an admitted package, bounded), `PlaybookSeriesTest` (a prior package not admitted here is refused).
- **After a pass** (the review of f): `PlaybookSeriesRecord` (`brain/<deck>/playbook-series.json`, device-only) keeps the
  verdict with the deck's print. Test scores offers **"Use it at the table"** — the person's switch, off by default — only
  beside a pass on the deck as it is now. A deck changed since, or a newer run that did not pass (`after`), withdraws the
  offer and turns the switch off, said in words (`withdrawn`, shown there and as a note when the table finds it). With it on,
  the table's search seat for that deck reads its checked lines (`PlaybookSeries.tableLines` → `SearchPlayer(lines)`,
  `TableDoor` → `Seen.lines`); off, the seat is exactly what it was. A prior's run is kept in words and never offered.
  Test: `PlayerSeriesTest.useAtTheTableIsOfferedOnlyOnAPassOnThisPrintAndWithdrawnInWords`.
