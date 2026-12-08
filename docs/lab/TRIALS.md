# The first trials of Ai's harness

The plan for the harness lab's first trials (`docs/harness/LAB.md` is how the lab works; `docs/harness/AI-HARNESS.md` is
why each trial is here). Every trial writes the reader's guide for kai's deck on kai's DeepSeek connection, on copies in
`<data>/lab/` alone: the deck's real guide, book, notes, playbook, ledger and the site are never touched (`LabTrialTest`
holds each byte for byte). Nothing here runs until kai has been told the budget (§5) and has the release with the lab
installed.

## 1. The shape every trial shares

- **One axis a trial.** Two arms that differ in one thing: the variant named, against the shipped harness.
- **Five pairs, ABBA.** Runs go A B, B A, A B, B A, A B (`TrialPlan.order`), so a drift over the hours (the provider's
  load, its cache, the time of day) falls on both arms alike. Pair k is the k-th run of each arm.
- **Quick, the textbook brief, from kai's own book** (kai, 2026-12-08: "anything the trials write should be used, or be
  something that could be used for the guide"). Every run starts from a read-only copy of the deck's current book and writes
  the textbook chapters it does not have yet (the thesis, strengths and weaknesses, the theory of the build, the mathematics,
  and the lesson from zero on the card kai named in DECISIONS.md), leaving the written ones as they are. So each pair is two
  candidate versions of real missing chapters, measured and judged on what each run wrote alone, and kai's pick view adds a
  chosen chapter to the guide with one tap (**Add to my guide**, through the guide's own checks). Quick, 40 rounds at most.
- **The same everything else.** One snapshot of the deck read when the trial is made, one connection and model, one budget.
  A trial whose deck changed is refused and made again, never mixed.
- **Fixed before it starts.** Arms, pairs and the measure each trial is about (§3) are written in `trial.json` and
  `why` before the first run. Never add pairs after seeing a reading (AUTONOMY A2): if five pairs are too few, the next
  trial is made with more, from the start.

## 2. The stop rule

A trial stops early only for these, each in code or in words in the lab's log:

1. **A budget.** A run stops at its cap; a run is not started when the day's cap would be passed (§5). The trial carries on
   from its next run another day; nothing already run is thrown away.
2. **Something else of Ai's runs.** A run that finds the panel, a crew, a study, a campaign or Test scores at work is void,
   not counted, and made again when it is alone (A11).
3. **The harness fails, not the arm.** A run that fails for the network, a refused key or the provider is made again once.
   The same arm failing twice the same way stops the trial, and I report why before anything else.
4. **Anything touches a real store.** Not expected (the lab holds no handle that writes outside its folder), but if a
   reading ever shows it, the trial stops, nothing from it is believed, and it is a bug to fix first.

No trial stops early because its numbers look good or bad.

## 3. The trials, in order

| # | Arms (A against B) | Gap | What it is about (fixed before it starts) | What must not get worse |
|---|---|---|---|---|
| 1 | `baseline` against `baseline-again` | — | **A/A**: the noise of every measure (§4). Nothing else is read until it is. | — |
| 2 | `baseline` against `book-tools-only` | H1 | Tokens and cost a run (the tool list is about 35,000 tokens a round, 31,000 of them tools a book never uses) | Chapters kept, refused writes, card truth, kai's pick |
| 3 | `baseline` against `skill-in-prompt` | H2 | Refused writes (the skill is cut by pruning late in a run), rounds before the first chapter | Cost, chapters kept, kai's pick |
| 4 | `baseline` against `no-style` | style | Which **reads** better (kai's pick, the judges); the style measures, reported only | Which **teaches** better, refused writes |
| 5 | `effort-high` against `effort-low` | H10 | Output tokens and cost (every DeepSeek run thinks at "high" by default) | Which teaches better, card truth, refused writes, chapters kept: cost alone is not the question |
| 6 | `baseline` against an outline-first variant | §6 of AI-HARNESS | Rounds before the first chapter, cost (kai's own runs read the whole book first) | Chapters kept, kai's pick |
| 7 | `baseline` against `steps-left` | H13 | Runs that finish within their rounds (completion), chapters written | Kai's pick, refused writes |

Trial 5 sets both arms' effort explicitly, so the arms differ in effort alone; the shipped default (no effort sent) is the
baseline's in every other trial.

**Trial 6 needs one thing first.** A lab run starts from an empty book (the snapshot holds none), so the waste it tests,
reading a whole book before writing, cannot happen in it. Before trial 6 the lab needs a trial that starts from a copy of
the deck's current book. It is built after trial 1 has run (the orchestrator, 2026-12-08): the real book read once,
read-only, into the run's own folder, under the same byte-for-byte store check. Then the outline-first variant (the brief and
skill pointed at `reader_guide outline` before any chapter is read), and only then the trial.

After these seven, in the order AI-HARNESS gives: `clear_written` (H3) on a Standard trial, `partial_chapters` (H5),
`verify` (H6), `facts_up_front` (H7), then the wording and cache knobs.

## 4. What the A/A must show before anything else is believed

The A/A runs the shipped harness against itself. Whatever it "finds" is noise, and it is read for exactly that:

- **No difference shown on any measure a later trial is about** (tokens, cost, refused writes, chapters kept, rounds before
  the first chapter, completion). With twenty-odd measures, one shown at 95 % by chance is possible; if one of the measures
  above is among them, the noise is too large for five pairs, and the later trials are made with more pairs from the start.
- **The noise of each measure, in numbers.** The spread of the pair differences per measure, so each later reading says how
  large a difference five pairs could have shown at all. A later result inside that is "no difference shown", never "the
  same".
- **The judges behave.** An API judge that follows the order (picks First, or Second, in both readings of a pair) more than
  half the time is read as no verdict. The operator's two readings of a pair (sides swapped) should agree with each other.
  On an A/A, picks split near even and ties are fine; one arm chosen five times of five says the judge, or the pick, sees
  something that is not the harness.
- **kai's picks on the A/A** are read the same way: near even. kai's pick still outranks every measure in later trials.
- **The cost of a run, measured.** The A/A replaces every estimate in §5 with what ten runs cost.

## 5. The budget

The caps are kai's, set in Settings › The harness lab, device-only; nothing else can raise them (the operator refuses).
The defaults:

| Cap | Tokens (every kind, cached reads included) | Dollars at list price |
|---|---|---|
| A run | 8 million | $2 |
| A day | 60 million | $10 |

**kai approved $20 in all for the trials (2026-12-08)**, held in code beside the run and day caps: the lab keeps its whole
spend and never starts a run that could carry it past $20. The trials also wait for kai's own **Allow trials** switch.

What a run costs is an estimate until the A/A measures it. From kai's own write runs on 2026-12-07 (8–24 rounds each, 96–99 %
of input from the cache) and DeepSeek's list prices in `Prices` (read 2026-12-04: $0.30 a million input, $1.20 output,
$0.006 a cached read), a Quick run of up to 40 rounds should take about 2–4 million tokens and cost about $0.10–0.25 (most
of it output). A trial is ten runs: about $1–2.50, and 20–40 million tokens, so one trial fits a day under the default cap
(the token cap binds before the dollar cap; cached reads are counted at full weight there). An API judge, if a trial names
one, adds about $0.25 a trial; the operator judging costs kai nothing.

The seven trials: about $10–20 in all, over about a week at one a day, inside kai's $20. If the A/A shows a run costs more
than estimated, the later trials are cut (fewer trials, never fewer pairs) to stay inside it, and I say which before.

**For kai, in plain words:** The lab runs about seven small experiments on your DeepSeek connection, each writing practice
copies of your deck's guide in a folder of their own. Your real guide, book and site are never touched. A test run costs
about 10–25 cents, a whole experiment (ten runs) about $1–2.50, at most one a day. The app stops a run at $2 and a day at
$10, and only you can change those caps, in Settings › The harness lab. All seven: roughly $10–20 over a week, with the
first experiment measuring the real cost.
