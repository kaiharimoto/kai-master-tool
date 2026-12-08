# The harness lab

kai, 2026-12-08: "start autonomous improvement on the harness side of things … really make our output and process efficient
and accurate", and "build an environment where you can a/b test with the deepseek api … for the guide". The lab measures
changes to **Ai's own harness** (`core/ai`: the prompt, the skills, the tools, the loop) by A/B trials run inside the app on
kai's computer, started and read by Claude through the operator. The map of what to try is `docs/harness/AI-HARNESS.md`.

It runs under `docs/AUTONOMY.md`: A1 (a change counts only on a measure the loop did not write), A2 (paired measures), A3
(decisions kept, reversals on new evidence), A5 (never widens itself), A6 (budgets in code), A8 (name the problem), A11 (one
at a time).

## 1. What a trial is

Two **arms** — two variants of the harness — doing one **task** (for now: writing the reader's guide, `MODE_WRITE`), on the
same snapshot of one deck, the same connection and model, under the same budget, **repeats** runs an arm (five by default),
interleaved A B, B A, A B … so a drift over the hours falls on both arms alike. Pair k is the k-th run of each arm.

A **variant** (`core/ai/lab/HarnessVariant.kt`) is data, not a build: edits of the shipped prompt's `## ` sections, skills'
words, a skill written into the prompt, the offered tools (narrowed, or widened only within what a lab run answers), the
loop's numbers (rounds, result cap, pruning), words added after the brief, and five named lab behaviours, each off by default:

| Behaviour | Gap | What it does |
|---|---|---|
| `clear_written` | H3 | A chapter the book kept is a line in the history once four newer turns stand after it; its words are on disk. |
| `partial_chapters` | H5 | A chapter keeps the sections that pass; the rest are named with what to fix. |
| `verify` | H6 | Once, when the run would end, the app's checklist of what the book lacks is the next message. |
| `facts_up_front` | H7 | The deck's per-card odds, computed by the app, are in the first message, and prove numbers. |
| `steps_left` | H13 | In a run's last N rounds (at most 10), the newest tool result ends with the rounds left. Only the newest turn changes, so the cached prefix holds. |

`HarnessVariant()` — id `baseline` — is the shipped harness byte for byte: `LabPromptTest` and `LabTrialTest` hold the
baseline arm's system prompt equal to `AiState.systemPrompt(connection, MODE_WRITE)` and its tools to the shipped write
mode's, in order. A variant is checked before a trial is made (`HarnessVariant.problems`) and never names a budget.

On a DeepSeek connection a lab arm's `loop.effort` (`none`, `low`, `high`, `max`, DeepSeek's own values) is sent as
`reasoning_effort` (`LabWire`), in a lab run only; the baseline sends what a shipped run sends, nothing, so DeepSeek thinks at
its default, high (`AI-HARNESS.md` H10). Variants `effort-low` and `effort-high`.

A trial also names its **brief**, the first message both arms are given (`LabBriefs`): `baseline-brief`, the shipped one
(`WriteBrief`, the very text `AiTuning` sends), or `textbook`, kai's ask that the guide read like a textbook or a paper (why
the deck is good, its strengths and weaknesses, the theory of each card choice and count, the math, a card taught from zero).
A brief is the same for both arms of a trial; two briefs are compared by two trials, never inside one.

Writing style (`core/ai/style/WritingStyle.kt`, owned here, read by `claude/guide-textbook`'s prose pass) is a section of the
shipped prompt for every long-writing mode, so a variant removes or rewords it like any section (`no-style`).

## 2. Laws (`LabLawTest`)

- **The shipped path never names a variant.** `PromptBuilder`, `AiRun`, `AiHost`, `AiState` take none; only `core/ai/lab`,
  `neue/ai/lab`, the holder's line and Settings' section name the lab. Only the lab passes `AgentLoop` a history editor.
- **Ai can neither start, read nor grade a trial.** No tool, no `DeskAction`, no palette entry, no preference of Ai's reaches
  it (`lab` is `AiSettings.INTERNAL`). A run is told nothing of the lab: a tool it does not answer says only "This tool is not
  available in this conversation."
- **kai's pick is kai's tap**, in the pick view alone; never Claude's, never Ai's.
- **The budget is kai's, and so is the yes**: `NeuePreferences.lab` (`LabPrefs`), device-only, internal, changed only in
  Settings › The harness lab; the operator's `desk_set_prefs` refuses any change to it (`OperatorReach.REFUSED_PREFS`). No run
  starts until kai turns on **Allow trials** there (`LabPrefs.allowed`, off by default; `LabBudget.NOT_ALLOWED`).
- **The folder never travels**: `<data>/lab/` is in `InboundPath.DEVICE_FOLDERS` — never synced, backed up or restored.
- **The real stores are never written by a trial.** A trial reads the deck, Ai's stores and the deck's own book once, into its
  snapshot, read-only; every run writes only its own folder. The one way a trial's words reach the real guide is kai's own
  **Keep** in the pick view (and its **Undo**) (`Labs.keepDraft`, `undoDraft`, held to `LabPickDialog` by `LabLawTest`): a chapter a chosen run wrote,
  added as a new chapter through the guide's own checks (card names, every number proven by what that run computed or the
  deck's facts), under the book's lock, never over a written chapter of the same name, never on a deck changed since the trial. `LabTrialTest` hashes the deck's guide notes, its book (kai's is live on his site), the reader's marks, its
  playbook, its evidence ledger and the site's folder before and after a whole trial: byte for byte the same.
- **API connections only.** A plan's command-line app runs its own tools through the app's MCP server, which is the real host;
  a lab run answers every tool itself. Codex never (`BlindWork`).

## 3. A lab run

`neue/ai/lab/LabRun.kt` rebuilds the shipped write run from the snapshot: the shipped prompt (`LabSnapshot.shippedPrompt`)
with the arm's edits; the shipped first message (`WriteBrief`, shared with `AiTuning`) behind the same `<app_context>`; the
shipped tool list under kai's tiers, edited; `AgentLoop` with the arm's numbers on a backend of its own (`newBackend`, closed
after); traced (`tracedFor`, mode `lab`).

Its `reader_guide` is the shipped tool, `ReaderGuideTool.run` (checkpoint 3): the same actions (the prose pass and the
upgrade plan included), `read_chapter`'s pages, the base a rewrite needs, the numbers a replaced chapter lends, a written
chart's values read as numbers. Its context is the shipped handler's (`labBookContext`: the Extra Deck, what each card is, the
app's version), so a stepper or a lookup is judged in a lab run, in kai's Keep and in the measures as Ai meets it. The lab
hands it only the run's own proofs.

Its tools are answered by `LabHost`, deny by default — never `AiHost.run`, whose policy reads the panel's conversation, face
and crews:

- **its own copies** (`LabTools.LAB_OWN`): `reader_guide` on the run's book (`LabBook`: `BookWriter` and the shipped number
  check, except that the lab's first message never proves a number), `memory`/`memory_read` on the run's copy of the guide's
  notes, `skill_view` as the arm words the skills, `todo_write` (never the panel's plan);
- **reads of the app** (`LabTools.PASS_THROUGH`), by the app's own handlers: `get_deck`, `list_webs`, `get_web`,
  `get_siding`, `search_cards`, `card_info`, `resolve_cards`, `calculate`, `hand_odds`, `playbook_search`, `playbook_read` —
  each held to `ToolTier.READ` and never outward; a call naming no deck reads the trial's;
- **everything else** the shipped mode offers is offered as shipped (its specs are part of a round's cost) and answered
  "not available", counted.

What differs from a shipped run, on purpose and alike in both arms: no web or rulings fetch (a run never reaches outside the
app), no questions to the person, a book that starts empty, the context's date and page from the snapshot.

A run stops at its budget (`BUDGET`), and is **void** — not counted, made again — when another of Ai's runs starts beside it.
A trial refuses to start while the panel answers, Test scores run, a crew, an app job, a course study or a Heavy Swarm
campaign runs; and refuses a run whose deck changed since the trial was made.

## 4. Files

```
<data>/lab/
  variants/<id>.json            what Claude wrote through the operator (baseline is built in)
  trials/<t>/trial.json         the plan: deck, connection, model, intensity, arms, repeats, seed, judge, why
  trials/<t>/snapshot.json      the inputs, read once: deck, notes, memory, skills, field, tools, window
  trials/<t>/runs/<nn>-<arm>/   run.json (cost and calls, never words), book.json, notes.md, transcript.json, measures.json
  trials/<t>/judge.json         the API judge's readings of each pair, both orders, both questions
  trials/<t>/judge-operator.json  the operator's blind verdicts (kept once, never changed)
  trials/<t>/picks.json         kai's picks
  trials/<t>/reading.json       the paired reading
  pick/<t>-<pair>/              the two books as HTML side by side, for kai's pick
  log.jsonl                     every trial made, run started and ended, refusal, judge and pick
  decisions.jsonl               the variant decision log (§6)
  spend.json                    the day's spend
```

## 5. Measures and their pairs

Computed by code from a run's book, its record and its transcript (`GuideMeasures`), never by a model (A1); each read beside
the one it cannot game (A2):

| Measure | Read beside |
|---|---|
| (a) accepted: chapters and sections kept, writes refused (numbers, checks) | kai's pick |
| (b) card truth: names the book plays as the deck's that the deck does not run; a line's steps supported by their card's text (a heuristic, said so) | the blind judge |
| (c) numbers: the share a tool in the run, the facts or the notes proved | coverage — a book with no numbers proves all of them |
| (d) coverage: the deck's cards, its roles, lines and starters, the field's matchups, siding ledgers — raw and per thousand words | cost and kai's pick — padding covers |
| (e) cost: tokens of every kind, output, rounds, tool errors, minutes, cents at list price | (a)–(d) |
| (f) completion: finished within budget with the intensity's chapters | (a) |
| the round of the first kept chapter (`RunRecord.firstChapterRound`): how long a run reads before it writes | (a), (d) |
| textbook (read off the book's JSON by block type, so a block this build does not know still counts): claims made whole and with evidence, choices with their reason, the Main Deck's cards explained, worked examples, terms defined before use | kai's pick and the judges' "teaches" |
| style (`WritingStyle.measure`: sentence-length spread, flat runs, stock phrases, filler, dashes, repeated openers) — reported, never a gate | kai's "reads better" |

Then the two outside readers:

- **The judges**, each asked two questions apart — which book **teaches** better, which **reads** better — told neither arm:
  - an API connection the trial names, reading each pair twice, in both orders. A verdict that follows the order is counted as
    "flipped", and a judge that mostly flips is read as no verdict. A judge on the trial's own connection and model is allowed
    and counted, but marked **weak** (it may favour its own writing);
  - **the operator** (Claude through `desk_lab`), shown each pair twice with Left and Right from the seed, the arms' names
    withheld until the verdict is kept; a kept verdict is never changed.
- **kai's pick**: Settings › The harness lab › Compare opens a pair's two books side by side in the browser — the app's own
  HTML export, pictures and all, Left and Right by the trial's seed — and kai taps Left, Right or Not now, with a word why, and
  may also say which **reads** better.
  **kai's pick outranks every other measure.**

`LabReading` reads a trial as pairs: per measure the mean difference B − A with a 95 % Student's t interval and the exact sign
test; "no difference shown" when the interval holds zero, never "the same". Five pairs show only a large difference, and the
reading says so.

## 6. Decisions (A3)

`lab/decisions.jsonl` (`VariantDecision`): a variant is **adopted** only on a named trial with a reading and kai's own pick
for it; **reverted** only on a trial made after the adoption; the same decision on a variant within thirty days goes to kai.
Adopting means changing the shipped code, with its own tests and in a release — never loading a variant file in a normal run.

## 7. Budget (A6)

kai's, in Settings: by default a run may take 8 million tokens of every kind or $2 at list price, a day 60 million or $10, and
the lab **$20 in all** (kai, 2026-12-08: `LabPrefs.totalCents`; the whole spend is kept across days, runs and judge alike).
A run is stopped at its budget; a day's is judged before each run, a whole run at a time, so a day never ends over its cap by
more than was already spent. The blind judge's spend counts in the day. On kai's DeepSeek connection (list prices in
`Prices`, read 2026-12-04) a Quick write run is estimated at 3–4 million tokens, mostly cached, about $0.20 — my word only
until a run measures it.

## 8. Order of work

1. Done: the variant, the run, the host, the measures, the reading, kai's pick, the laws; the briefs, the two judges, the
   textbook and style measures, the round of the first chapter, `steps_left`.
2. Done after checkpoint 2: `desk_lab`, the operator's one door (`neue/operator/OperatorLab.kt`, its input read by core's
   `LabDesk`): status, variants, write_variant, trials, make, start, stop, results, judge_next, judge, decide. Under the
   operator's lock its reads are open, a stop narrows, the rest are changes. Claude judges blind: a pair by sides alone, the
   arms named once the verdict is kept, and once Claude reads a trial's measures (`results`, which asks `unblind` while
   readings are owed) it judges that trial no more. It has no op for kai's pick, the budget or the yes.
3. No trial runs until the orchestrator has told kai the budget and the release carrying the lab is installed on kai's PC.
4. The first trial: an A/A (baseline against a copy of itself) to measure the noise, then H1 and H2, then style with and
   without, one axis a trial (`AI-HARNESS.md` §4); kai's own runs (§6 there) put reading the whole book before writing next.
