# The first trials of Ai's harness

kai approved **$20 in all** for these trials (2026-12-08), on one condition: what a trial writes is used, or usable, in the
guide — no tokens spent on text nobody reads. So every trial below writes the guide's own chapters, and every chapter it
writes is a draft kai can keep. `docs/harness/LAB.md` is how the lab works; `docs/harness/AI-HARNESS.md` is why each trial
is here. Nothing runs before kai switches on **Allow trials** in Settings, and before the textbook's blocks land (§5).

## 1. What every trial writes

Each trial writes **the five chapters the guide needs**, one a pair, both arms the same chapter
(`TrialPlan.chapters`, `LabBriefs.chapter`), titled as the textbook's upgrade plan titles them:

| Pair | Chapter | What it teaches (`docs/guide/TEXTBOOK.md` §4) |
|---|---|---|
| 1 | Start here | the deck on one page: its thesis, what the book teaches in what order, the odds of opening with a starter, the list |
| 2 | The math | the mathematics from zero: drawing without replacement, at least one, two things at once, exactly k, going second, bricks, a copy more or fewer, every number from the deck's facts |
| 3 | Simultaneous Equation Cannons | the card taught from zero: its text in plain words, the equations, every total this Extra Deck makes, one real board worked step by step, the mistakes |
| 4 | Strengths and weaknesses | each strength and each weakness a claim, with its mechanism, its evidence and what the player does about it |
| 5 | The theory of the card choices | every Main Deck card: why it is here, why that many, what was considered, the flex slots |

- **From kai's own book.** Every run starts from a read-only copy of the deck's current book. A chapter the book lacks is
  added; one it has (a chapter kai kept from an earlier trial included) is read to its end and written again, better. So the
  first trial drafts the five chapters, and each later trial is a chance to improve what kai kept.
- **A draft, a chapter at a time, for kai's Keep or Undo.** The lab never writes the book itself. kai opens a pair's two
  books side by side, unlabelled, picks the better, and **Keep** puts that chapter in the guide through the guide's own checks
  (card names as printed, every number proven by what the run computed or by the deck's facts; a chapter kai has is replaced
  only if kai has not changed it since the trial). **Undo** puts back what was there, as long as kai has not edited the kept
  chapter since. The losing arm's draft stays in the lab beside it, opened with the winner, so a better paragraph can be
  lifted from it.
- **Read on what each run wrote**: the measures, Claude's blind readings and kai's pick see only the chapter a run wrote,
  never the rest of the book it was handed.

## 2. The shape every trial shares

- One axis a trial: two arms that differ in one thing.
- Five pairs (one a chapter), ABBA order, Quick (40 rounds at most).
- The same snapshot, connection and model for both arms.
- Arms, pairs, chapters and the measure the trial is about are fixed in `trial.json` before its first run.
- Never a pair added after a reading.

## 3. The trials, in order of usefulness per dollar

What a run costs, until the first trial measures it: kai's own one-chapter runs on 2026-12-07 cost about $0.05 each (8–13
rounds, 96–99 % of input from the cache, DeepSeek's list prices in `Prices`); the textbook's chapters are heavier, so about
$0.05–0.20 a run, and **$0.50–2.00 a trial** of ten runs. Claude judges blind for nothing; no API judge is planned.

| # | Arms (A against B) | Gap | What it is about | Why it is here in the order | Estimate |
|---|---|---|---|---|---|
| 1 | `baseline` against `baseline-again` | — | **A/A**: two drafts of each of the five chapters with the shipped harness, and the noise of every measure (§6) | The guide's five missing chapters, drafted twice each: the most guide for the money, and everything after is read against it | $0.50–2.00 |
| 2 | `effort-high` against `effort-low` | H10 | Cost and output tokens a chapter, with which teaches better and card truth held | The cheapest drafts if low effort writes as well; every later trial is cheaper if it does | $0.40–1.50 |
| 3 | `baseline` against `book-tools-only` | H1 | Tokens and cost a chapter (each round re-sends about 35,000 tokens of tools, 31,000 unused) | Cuts the cost of every chapter after it | $0.30–1.50 |
| 4 | `baseline` against `skill-in-prompt` | H2 | Writes refused for their shape, rounds before the chapter | Fewer chapters lost to refusals | $0.50–2.00 |
| 5 | `baseline` against `no-style` | style | Which reads better (kai's pick, Claude's reading); the style measures reported | kai's own ask that the guide not read as machine-made | $0.50–2.00 |
| 6 | `baseline` against an outline-first variant | AI-HARNESS §6 | Rounds and cost before the chapter is written | kai's own runs spent half their rounds reading the book; this pays most on the chapters rewritten from kai's book | $0.50–2.00 |
| 7 | `baseline` against `steps-left` | H13 | Chapters finished within their rounds | Fewer runs that end with nothing | $0.50–2.00 |

Trial 2 names both arms' effort, so they differ in effort alone; every other trial's baseline sends what a shipped run
sends. The seven: **about $3.50–14 in all**, inside kai's $20.

The A/A earns its place: both its arms write real drafts of real chapters, so it is not folded into a later trial.

## 4. The stopping rule

1. **In code.** A run stops at $2. A run is not started when it could carry the day past $10 or the lab past kai's $20 — a
   whole run is reserved — so nothing starts once $18 is spent, and the lab never ends over $20.
2. **Before each trial is made**, its cost is estimated from what the runs before it actually cost (their mean a run, ten
   runs, half again for safety). It is made only if that fits in what is left of the $20 less one run's $2. If it does not,
   it and the trials after it are dropped from the end of the order, and I say which before; a trial is never made smaller
   to fit (fewer pairs read nothing).
3. **A trial cut short** by a budget keeps its finished pairs' drafts for kai's Keep, and its reading counts complete pairs
   only.
4. Whatever is left of the $20 when the seven are done stays unspent unless kai says otherwise.

## 5. When they run: after the textbook's blocks

The five chapters are made of the textbook's new blocks: claims, choices, worked sums, formulas, charts, the Cannons lookup,
the stepper, terms. These land with checkpoint 3. A chapter written before then, in today's blocks, would have to be
upgraded again, and its tokens spent twice. So **no trial runs before checkpoint 3**, the A/A included. At checkpoint 3 the
lab also calls the textbook branch's `ReaderGuideTool` in place of its stand-in, so a lab run is handed the shipped tool,
prose pass and upgrade plan included.

## 6. What the A/A must show before anything else is believed

- **No difference shown on any measure a later trial is about**: tokens, cost, refused writes, the chapter kept, rounds
  before it, completion. If one is shown at 95 % by chance, the noise is too large for five pairs, and the later trials are
  made with more pairs (more chapters again) from the start.
- **The noise of each measure, in numbers**: the spread of the pair differences, so each later reading says how large a
  difference five pairs could have shown at all. A result inside it is "no difference shown", never "the same".
- **The judges behave**: Claude's two readings of a pair (the sides swapped) agree. On an A/A, picks split near even, ties
  fine. One arm chosen five times of five means something other than the harness is being seen.
- **kai's picks on the A/A** split near even. kai's pick still outranks every measure in the later trials.
- **The real cost of a chapter**: it replaces every estimate in §3, and §4's rule uses it.

## 7. For kai, in plain words

The lab runs seven small experiments on your DeepSeek connection, each writing the five chapters your guide still needs:
Start here, The math, Simultaneous Equation Cannons, Strengths and weaknesses, and The theory of the card choices. Each
experiment writes every chapter twice, two different ways, and you see the two side by side without knowing which way wrote
which. Keep the better one and it goes into your guide, checked like every chapter; Undo takes it back out. Your real guide
is never touched otherwise. A chapter costs about 5–20 cents to write, an experiment about $0.50–2, all seven about $3.50–14,
and the app stops everything at your $20. Nothing starts until the textbook's new chapter blocks are in and you switch on
Allow trials in Settings › The harness lab.
