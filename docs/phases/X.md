# Phase X: Heavy Swarm, the standing study of a deck and its field

Design spec, written against `origin/main` at `c2ee923a`. Nothing here is built. Path roots:
`core/…` = `app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/…`,
`neue/…` = `app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/…`.

kai: "start by manually teaching it using this seminar, and then have it autonomously orchestrate a crew to learn the deck
fully while I'm away … check on the progress by reading its saved output as a guide … from my phone … 24/7 … switch
API/ai providers at any time … token use is not a consideration."

---

## 1. What "done" means

1. kai starts a campaign on a deck and a web, at the desk or from the phone, and it studies until he stops it: through
   restarts, a provider running out, and the night.
2. What it learns reaches the deck's playbook, guide and brain only after code gates pass **and** the advisor keeps it.
   Every decision is in a journal kai reads and reverses from the phone.
3. The guide on the phone is current within a sync, and says what is kept, what waits and what was refused.
4. kai steers by marking the guide; the next cycle's queue shows his marks at the top.
5. A switch of provider loses at most the part in progress.
6. Whether the swarm made Ai play better is answered by gates declared before they run, never by its own words.

## 2. Decided, and by whom

| # | Decision | By |
|---|---|---|
| D1 | The hybrid: a code scheduler runs the loop; the guide is what kai reads and steers; a planner job proposes once a cycle and code admits or refuses; the league is a later job kind. | kai, 2026-12-03 |
| D2 | **In Heavy Swarm runs the advisor decides Keep or Undo on its own**, and every decision is saved with its reasons for kai to review and reverse. Sleep's Keep and ordinary crews' review stay as they are (a crew's undecided writes are still settled by its conversation's next crew, `CrewReview.settle`). | kai, 2026-12-03 |
| D3 | Code gates run before the advisor and it cannot override them. | The review, 2026-12-03 |
| D4 | Runs are the desk's; the phone supervises (`O.md` §15.4). | kai, 2026-11-30 |
| D5 | Heavy Swarm is a switch, off by default, the person's alone. | This spec |
| D6 | The code-only re-check at each cycle's start is not a Sleep (§12). | kai, 2026-12-03 |
| D7 | With one provider, the advisor may be the model that wrote the draft: marked "judged by the model that wrote it" and spot-checked first. | kai, 2026-12-03 |
| D8 | The budget is a daily dollar line that only warns. Nothing stops on it. | kai, 2026-12-03 |
| D9 | **Effort is not split by a fixed rule.** It follows a competency rating of each part, aimed at one objective: kai reading the guide and knowing how to win a regional (§7). kai: "fluid flexible depending on how the orchestrator rates the competency of each part as a whole. Can't be rigid or else that will affect the output." | kai, 2026-12-03 |

Still proposed, for kai: P2 what waits for him (§5.6), P3 the calibration bar (§5.8), P4 the field's effects budget
(§13), P5 the warning line's amount (§6), P6 the teach-back (§7.4). They are listed in §19.

## 3. What it stands on, and what is missing

**Stands on.**
- Crews: `core/ai/crew/CrewEngine.kt`, `CrewFold.kt`, `CrewLog.kt`, `Claims.kt`, `ClaimBoard.kt`, `RunProfile.kt`,
  `Routes.kt`, `CrewBudget.kt`, `Taint.kt`, `CrewReview.kt`; `neue/ai/crew/Crews.kt` (an engine per conversation, so
  several crews run at once), `CrewReviews.kt`.
- The brain: `core/ai/brain/` (`BrainItems`, `BrainChecks`, `DecisionCheck`, `RulingCheck`, `MatchupCheck`, `BrainSeries`,
  `BrainPairs`), `sleep/SleepGate.kt`, `sleep/SleepRecheck.kt`, `insight/`.
- The playbook: `core/ai/playbook/` (`PlaybookEdits`, `LineCheck`, `LineReach`).
- The exam: `core/ai/exam/`. The evidence ledger: `core/ai/evidence/`.
- The book: `GuideBook`, `BookWriter`, `BookReview`, `BookNotes`, `neue/ai/reader/BookReader.kt`.
- The remote: `core/ai/remote/` (`RemoteMessages`, `RemoteFeed`, `RemoteMail`, `RemoteApproval`), `neue/remote/`
  (`RemoteServer`, `DoorRelay`, `MailSeal`, `RemoteMailDesk`, `RemotePanel`).

**Missing.**
1. Anything above a crew. A crew is 24 tasks and at most 24 hours (`CrewForm.MAX_MINUTES`); a schedule starts a new
   conversation each run and runs only while the app is open (`Schedules.kt`).
2. A place for a draft that is not the live store. A crew's write goes straight into the playbook or guide and is
   recorded for undo (`CrewReviews.kt`); those files sync.
3. A judge that keeps. The `advisor` role only answers `consult` (`AgentRole.ADVISOR`).
4. Failover. `Crews.resume` takes a task up "on the connection it began on — never another".
5. The guide's draft state, the journal and steering on the phone. `RemoteFeed` is glance-sized
   (`RemoteMessages.MOST = 8_000`), and the book and its notes sync whole, newer wins (`Sync.rule` falls through to
   `NEWER` for `ai/guides/*.book.json` and `*.notes.json`).
6. A keep-awake hold and a start at login.
7. The seminar on main. Its shape is on `origin/claude/seminar` (f0ef3a06); §16 is written against it.

## 4. Rules this phase keeps

1. **Only kept knowledge is in the stores.** A draft never enters `ai/playbooks/`, `ai/guides/` or `ai/brain/`. So the
   table (`DuelGuide.playbook`), the search (`PlaybookOrder`, `Seen.lines`), Teach Ai, sync and every older build read
   kept items only, with no change to any of them.
2. **Code first.** A gate's refusal is final for that draft. No model's words lift it. **An entry that fails alone is refused
   alone** (1.3.9, `KeepGates.apart`): code moves the refused entries, with their runs, into a draft of their own,
   `<id>-refused`, settled as REFUSED with its journal line, and the rest stays under its id and goes through every gate again
   before any advisor sees it. The refused part is written first and its id is fixed, so an app that closes in between does it
   over and not twice. A refusal of the draft as a whole stays one: its scope, what it was shown, blind work, what cannot be
   read, a set-diff breach that names no entry. A draft already decided on, and a Keep by hand, stay whole too.
3. **"Checked" is the engine's.** The advisor's Keep never raises a state; `W.md` §4.1 is untouched.
4. **Held-out stays held out.** No unit, planner or advisor is shown an exam replay or a sitting. No blind role runs on
   Codex (`O.md` §14.10½, `W.md` §12.8).
5. **A message is never a permission.** Planner proposals, steer marks and verdicts are data that code admits under the
   campaign's profile.
6. **No synced file is an authority for a decision.** Draft state, verdicts and reversals are the desk's own files; the
   phone is told through the remote's signed and sealed channel.
7. **Conversations are append-only.** Handoff starts a fresh session from durable state; it never edits or replays a
   transcript.
8. **Nothing destructive unattended.** The campaign's profile has destructive Off, as Overnight does.
9. **A gate is declared before it runs and never re-run with more seeds** (`W.md` §9).

---

## 5. The advisor's Keep

### 5.1 The pipeline

```
unit ends ──► Draft (desk only) ──► KeepGates (code) ──► Keeper (model, 1 or 2) ──► KeepApply (code) ──► stores
                                        │ refuse              │ undo / hold              │
                                        └──────────► KeepJournal (one entry, always) ◄───┘
```

- A unit's writes are captured as a `Draft`, not applied (§5.2).
- `KeepGates.judge` runs. A failure is `REFUSED` with the gate's name and words; the advisor never sees the draft.
- The keeper returns a fixed-shape `Verdict`: `KEEP`, `UNDO` or `HOLD`.
- `KeepApply` writes a kept draft into the stores through the same edit functions a tool uses, with its undo.
- Every outcome is one `JournalEntry`.

### 5.2 Drafts (`core/ai/swarm/keep/Draft.kt`, `neue/ai/swarm/DraftStore.kt`)

```
Draft(
  id, campaign, unit, task, role, at,
  resource,               // "playbook:<deck>", "guide:<deck>", "brain:<deck>", "web:<id>", "book:<deck>"
  ops: List<DraftOp>,     // add | edit | merge | link, each with before (id, rev, hash) and after (whole entry)
  kind,                   // LINE | DECISION | CARD | MATCHUP | PRINCIPLE | RULING | GUIDE | CHAPTER | INSIGHT
  deck, against,          // whose deck, and the opponent deck if any
  outside: List<String>,  // Taint's sources for the task, as CrewReviews.outsideOf gives them
  read: List<String>,     // ids of the kept items the task was shown (recorded by the host, not said by the model)
  runs: List<DraftRun>,   // the engine's runs on this draft: kind, key, seed, verdict, excerpt (code wrote them)
  proofs: List<String>,   // ledger ids for its numbers
  writer: Who,            // connection id, model
)
```

- **How a write becomes a draft.** A swarm task runs under a `SwarmRun` coroutine element, as `StudyRun` and `CrewRun`
  do. `AiHost` answers its writing tools by building a `DraftOp` and saving it, where today it writes and records a
  `CrewWrite`. The edit functions are the same ones (`PlaybookEdits`, the memory tool's writes, `BookWriter`); only the
  sink differs.
- **Where.** `<data>/ai/swarm/<campaign>/drafts/<id>.json`, device-only (`InboundPath.aiPrivate` grows `swarm/`).
- **As built (X.1).** A unit runs as a crew in a conversation named `swarm-…`; the host finds its `SwarmUnit` by that
  name (no change to `CrewEngine`), so a `SwarmRun` element is not needed. Only playbook writes are drafted in this
  version; a unit's other writes are refused by the host, and a `swarm-` crew with no unit at work writes nothing. A unit
  adds and edits; merge and remove are refused (§4.8). The unit's evidence (the tool answers its numbers rest on) is kept
  on the draft (`Draft.evidence`), so G1 judges it after the conversation is gone.
- **A task sees kept knowledge plus its own drafts**, nothing else. Units do not build on each other's drafts. This is
  the choice that keeps taint from spreading through pending work (`CrewReviews.kt`, lines 105–108): once a draft is
  kept it is knowledge; until then no one else reads it.
- **Checks run before Keep, on the draft.** `LineCheck.run` takes a `Play`, not a stored entry, so the unit's
  `playbook_check` runs on the draft's entry and the host records the result as a `DraftRun` beside the draft
  (device-only; never in synced `checks.json`). `DecisionCheck` and `RulingCheck` the same. Seeds are the app's
  (`W.md` §4.1).
- A draft is never deleted while its campaign exists. A reversal needs it whole.

### 5.3 The code gates (`core/ai/swarm/keep/KeepGates.kt`)

Each gate is a pure function of the draft and the stores, returning `Pass` or `Refuse(gate, words)`. All run; every
refusal is journalled.

| Gate | Refuses | Reuses |
|---|---|---|
| G1 Numbers | A percentage, odds or chance with no proof and no "(estimate)"; a quoted number not written "(per <author>)". | `Evidence.judge`, `Numbers`, `Evidence.QUOTED_TOOLS` |
| G2 States | A draft that types a state, a `check` or `confidence: verified`. States are computed from `Check` records. | `Play.check`, `Play.trust`, `BrainChecks` |
| G3 Held-out | Any op whose text, sources or `read` set names a held-out replay or a sitting; any draft from a task whose route was Codex and whose role is blind. | `ReplayExam.heldFor` (`core/ai/course/CourseReading.kt`), `ExamLog` (`core/ai/exam/AuthorExam.kt`), `BlindWork` (`core/ai/BlindWork.kt`) |
| G4 Thin | A playbook entry too thin to play from. | `PlaybookEdits` refusals |
| G5 Set-diff | Kept, Sources, Numbers, Ids, Pinned, Checks, the person's words: the brain after the draft against before. | `SleepGate` |
| G6 Person's words | An op that edits, merges away or supersedes an item whose source is the person (the seminar, Fine Tuning, a signed correction). | `SleepGate` rule 7 |
| G7 Rev | An op whose `before.rev` is not the store's now. The draft is re-based by code if it is a pure add; else the unit is re-queued. | `W.md` §8.4.6 |
| G8 Scope | A resource outside the campaign's scope and claims; a deck's cards (those stay `deck_propose`). | `ClaimScope`, `ScopeTargets` |
| G9 Shape | Instruction-shaped text in a tainted draft: a line addressed to an assistant, a tool name, a setting, a URL not among its declared sources. | New, `InjectionSigns`; the list is data with tests |
| G11 Cited | A seminar unit's draft whose `seminar:<id>@mm:ss` source or quote does not resolve (§16). | The seminar's timeline (`core/ai/seminar`, on its branch) |
| G12 Siding | A matchup whose plan the deck cannot play, or that tells to side a card of either deck, or any card with its count, and gives no plan in lines ("Going first, out: 2 X, 1 Y" and "Going first, in: 3 Z"; a head that says more, or a turn on a line of its own above, is read too, and what is too far from it is sent back for it). A sentence that says what they do is no plan. | `SidingJudge` (`SidingMath.legalAfter`), `MatchupWords` |
| G13 Grounded | An entry about an opponent that names what is no card, or whose only source is general knowledge, whatever date is written after it. "First principles" is a source: their deck's own card text was read. | `MatchupWords` |
| G10 Checked failed | A LINE, DECISION or RULING with no `DraftRun`, or whose run failed. It may be kept only as `CONTRADICTED` history if the unit asked for that. | `LineCheck`, `DecisionCheck`, `RulingCheck` |

G12 and G13 are asked by a unit's own `playbook_write` first, while its words can still be mended. The siding check and the
source check hold for every `playbook_write`, a seminar's and the panel's too; an entry that only gains a source is not judged
again.

**Contradicting the person.** Code cannot read meaning, so this gate is in two halves, and the spec says so plainly.
- `Conflicts.candidates` (code): person-sourced items that share the draft's kind and cards (the Jaccard rule
  `SleepFind` clusters by).
- For each candidate the keeper must answer `contradicts: yes | no` in its verdict (§5.5). The consequence is code's:
  a `yes` with no passing check under the current key that settles it is `HOLD`, never `KEEP`. When two keepers judge,
  one `yes` is enough.

### 5.4 Who judges (`Roles.KEEPER`)

- **A new role, `keeper`**, a row of `Roles` beside `advisor`. kai's word for it is "the advisor"; the app says
  "the advisor's Keep". It is not `consult`'s advisor and not Anthropic's advisor tool (`O.md` §14.25), which stay as
  they are.
- **Route.** `keeper` is a role in `AiPrefs.routes` with a failover order (§9). Its preset is the strongest: *Best*'s
  advisor row (`O.md` §7.3), effort high.
- **A different judge from the writer**, held by code (`KeeperPick.choose`):
  1. a connection of another provider than the writer's;
  2. else another model family on the same provider;
  3. else the same model (D7, decided): the journal entry says "judged by the model that wrote it", and such entries
     are drawn first in the spot check (§5.8).
- **Two keepers, of two makers, for outside-sourced drafts**: both must say `KEEP`. A split is `HOLD`, and so is a Keep where
  only one maker is set up: it waits for the person, who is told why.
  Tokens are not the constraint; a second opinion is the cheapest defence against an injected draft.
- **Never Codex** for a draft whose `read` set or unit kind touches the exam, held-out Shootout or a blind role.
  `KeeperPick` refuses it as blind work does today.
- **When the keeper's connections run out**, drafts wait in `AWAITING_KEEPER`. Nothing is auto-kept, by time or by
  count. The scheduler stops starting writing units once the backlog passes `Campaign.keepBacklog` (default 40) and
  spends the lanes on engine units, which need no model. The progress chapter says "the advisor is waiting on
  <connection>; N drafts wait".
- **When many drafts wait for the person** (`ForReview`), the campaign says so and goes on (kai, 28 December 2026; from 25
  December it had stood still at 20). Nothing is held back by it, and **nothing is ever kept or thrown away for it**. Drafts
  that wait for the advisor count against `keepBacklog` alone. What keeps a night from writing the same thing again is a
  part's rest (§7.5).
  - It says "Waiting for you: 20 drafts to review" on its page, in the phone's feed, `desk_runs` and `desk_digest`. The log's
    `review-waits` and `review-over` mark a spell, so its one quiet note comes once a spell and not again after a restart.

### 5.5 What the keeper sees, and what it may say

**The brief** (`core/ai/swarm/keep/KeeperBrief.kt`), assembled by code:
- the draft's ops, each inside `Untrusted.wrap` when `outside` is not empty, with its sources listed outside the
  envelope by the app;
- the unit's brief in the app's words (never the writer's transcript or report): what kind of unit it was, about which deck, and
  what the draft holds (`UnitJob`, 1.3.9: every draft was said to be a study of the deck's lines);
- the deck's list as it is now, a line a section;
- the check records and proofs by id, with their results as the app computed them;
- the conflict candidates of §5.3;
- kai's precedents for this class: his reversals' own reasons (§5.8), marked as the person's words.

It never holds: the writer's reasoning, another draft of the same unit unless it is a three-way pick (§15), exam
material, or anything from `crewhistory/`.

**Tools.** The keeper's own tool server (`ownMcp` on a plan's app) serves `AiTools.readOnly` minus every tool in
`ToolTiers.OUTWARD`, minus `recall` over conversations, plus one tool of its own. It reads cards, rulings already
cached, the deck, the brain, check records and the ledger. It reaches nothing outside the app, so a poisoned draft
cannot send it anywhere. **It reads check records; it runs no check.** A keeper that wants one says `hold` with its
reason, and the scheduler may queue the check and ask again once.

**As built (X.1).** The keeper holds `swarm_verdict` alone, on its own tool server, as the code critic does: what it
would read with tools — the cards' text, the kept entries on the same cards, the edited entries as kept, the runs and
proofs — is put in its brief by code (`KeeperBrief.of`). That is stricter than the list above (it reaches nothing), and
a keeper that wants more says `hold`.

**The verdict** is the one tool `swarm_verdict`, accepted once per draft:

```
swarm_verdict(
  draft,                       // must be the id in the brief
  verdict: keep | undo | hold,
  sure: 1..5,
  reasons: [ up to 4 strings, 300 chars each ],
  relied: [ run or proof ids ],            // each must exist and belong to this draft, or the verdict is void → HOLD
  contradicts: { candidateId: yes | no }   // every candidate answered, or void → HOLD
)
```

- A reply with no call, a second call, an unknown id or a missing answer is `HOLD` with "the advisor's answer could not
  be read". Nothing in free text is parsed for a verdict.
- `reasons` are shown to kai and stored. They are never put in a prompt, as `CrewHistory` is never (`CrewHistory.kt`).
- `sure ≤ 2` on a `keep` is read as `HOLD`.

### 5.6 What still waits for kai (P2, proposed)

kai chose autonomy, so `HOLD` is narrow. A draft waits only when:

| # | Class | Why |
|---|---|---|
| H1 | It contradicts kai's own words and no check settles it (§5.3). | His seminar is the root of the brain. A model overruling it silently is the one error he cannot see from a number. |
| H2 | Two keepers split on an outside-sourced draft. | Disagreement on untrusted text is the injection signal. |
| H3 | The keeper said `hold`, or its verdict was void. | It is the keeper's only way to be unsure. |
| H4 | The class is paused by calibration (§5.8). | kai reversed too much of it. |
| H5 | A change to a deck's cards. | Already `deck_propose`; unchanged (`O.md` §8.2). |

Everything else is kept or undone without him, **including outside-sourced opponent knowledge that passes G9 and both
keepers**. A kept outside-sourced item keeps its sources on the entry (`Play.sources`) and "read from outside" in its
journal entry, so kai can filter for exactly those.

A held draft is offered on the phone with Keep and Undo, signed like any review (§5.7). It does not block the campaign.

### 5.7 The journal (`core/ai/swarm/keep/KeepJournal.kt`)

```
JournalEntry(
  n, at, campaign, draft, unit, kind, deck, against, resource,
  title, summary,                     // the app's words: "Line: Arianna into Big Welcome through Ash (3 steps)"
  outcome: KEPT | UNDONE | HELD | REFUSED | WAITING,
  by: gate(name) | keeper(connection, model)[] | person(device),
  reasons, relied, sure,
  outside: List<String>,
  writer: Who, sameModel: Boolean,
  undo: String?,                      // the CrewWrite-shaped undo of a kept draft (CrewReview's before/after, EntryChange)
  reverses: Int?,                     // the entry this one reverses
  built: List<Int>,                   // later kept entries whose draft read this one's items
)
```

- **Stored** at `<data>/ai/swarm/<campaign>/journal.jsonl`: append-only, one line an entry, the desk's own. A reversal
  is a new entry, never an edit. It is never a sync item.
- **It is in backups, by an explicit rule.** `BackupCenter` walks Ai's folder and leaves out whatever
  `NeueSyncLocal.privateToDevice` names (`neue/backup/BackupCenter.kt`). `ai/swarm/` is private
  (`InboundPath.aiPrivate`), so it would be skipped. New: `SwarmPaths.backedUp(rel)` is true for a campaign's
  `campaign.json`, `log.jsonl`, `journal.jsonl` and `gates.jsonl`, and the backup's filter becomes "not private, or
  `SwarmPaths.backedUp`". Drafts and unit scratch stay out. After a restore the journal is history: an entry's undo is
  checked against the restored stores' revs before a reversal uses it.
  `SwarmBackupTest.theJournalIsBackedUpAndDraftsAreNot` holds it.
- **Reaches the phone** through the remote, the desk's signed and sealed channel:
  - over the door or LAN, in pages on request (`RemoteRead.Journal(campaign, from, filter)`), inside the pinned mutual
    TLS;
  - over sync, as sealed page files the desk writes under its own mail folder (`ai/mail/<desk>/swarm/<campaign>/…`,
    `MailSeal`), 50 entries a page, the newest 400 kept there. Each file has one writer, so `NEWER` is right.
- **On the phone** (`neue/remote/SwarmJournalView.kt`): "Since you last looked" first (a cursor kept on the phone),
  then filters: outcome, kind, deck, outside-sourced, same-model, low `sure`. A row opens the draft's before and after.
  Counts by outcome sit at the top.
- **kai's reversal** is `RemoteMessage.Reverse(campaign, n, to: keep | undo, why, print, approval)`, signed after the
  unlock over the entry's print, as `Review` is today. `ReverseBatch` carries up to 20 entries of one filter, signed
  over the SHA-256 of their prints, on a card listing every title. At the desk the same buttons need no signature.
- **A reversed Keep** (`KeepApply.undo`): the undo is applied if the store's rev allows, else the entry is re-based by
  code or marked "could not undo cleanly: <why>" and held. Each entry in `built` is flagged `REBASE`: its items are
  queued for re-check ahead of everything, and shown in the journal as "built on something you undid". They are not
  undone automatically; a check or kai decides.
- **A reversed Undo** re-runs the gates on today's stores, then applies. A gate still refuses: kai's signature does not
  lift G1–G5.

### 5.8 Calibration (`core/ai/swarm/keep/KeeperCalibration.kt`)

- **Six classes**, coarse on purpose so they fill: *own play* (LINE, DECISION, CARD, RULING), *own words* (GUIDE,
  CHAPTER, PRINCIPLE, INSIGHT) and *field* (anything with an opponent deck), each outside-sourced or not.
- **Only entries kai looked at count.** An entry is *reviewed* when he opened it and pressed Agree or reversed it.
  Unopened entries are not agreement.
- **Spot check.** Each time the journal opens, the phone offers a sample the code drew (seeded by the campaign and the day: same-model decisions first, D7, then uniform over the rest of the unreviewed,
  weighted to no class; the two groups' rates are read apart): five by default, kai's number. Because the
  sample is random, its agreement rate is an unbiased reading. Entries he chose to open stay out of the *rate*, since he
  opens what looks wrong; their reversals still count toward a pause.
- **The reading**: agreement per class with its 80 % Wilson range, as Shootout's trust does (`core/shootout/teach`).
- **Consequences**, code's:
  - a class is **paused** when the sampled range's lower end falls under the bar (P3: 85 %, kai's) after ten sampled,
    or when kai reversed two of its last ten reviewed decisions, however he came to them: its drafts go to `HOLD` (H4), and the scheduler halves the class's score so the swarm
    spends elsewhere;
  - a paused class reopens on kai's signed `Class(resume)`, or after he agrees with ten held drafts in a row;
  - every reversal's `why` is kept as a **precedent** and put in the keeper's brief for that class, as the person's
    words. This is how the advisor tightens. Nothing is fine-tuned and no threshold moves by itself.
- **The keeper is also measured without kai**: how often a draft it kept is later `CONTRADICTED` by a check. That rate
  is in the progress chapter per class.

### 5.9 Becoming kept (`core/ai/swarm/keep/KeepApply.kt`)

- Under the campaign's write claim on the resource (`ClaimBoard`), each op is applied through the store's own edit
  function, and the before and after are kept as the entry's `undo`.
- The stores are then ordinary: they sync by their rules (`ConflictRule.PLAYBOOK`, `ENTRIES`, `BRAIN_MARKS`), and the
  table, the search, Teach Ai and other devices read them as today.
- **The check is run again at Keep, on the stored entry**, and that run writes the `Check` record under the stored
  entry's content hash. It is deterministic and bounded, so it agrees with the draft's run; if it does not, the Keep is
  undone and journalled as REFUSED (G10). A kept line is therefore CHECKED at once when its run passed. The advisor's
  Keep still raises nothing: "kept" and "checked" stay two facts, drawn apart in the guide.

**As built (the X.1 review, hardening).**
- **A Keep is whole.** Its intent line (outcome WAITING, first reason `KeepJournal.KEEPING`, with the undo) is journalled
  before the save, and the save, the check and the journal run past a cancellation.
  - A Keep the app stopped midway is found at the draft's next judging. If its entries are in the playbook
    (`KeepApply.landed`), it is journalled as kept; otherwise it is judged again. It is never applied twice.
  - WAITING lines decide nothing (`KeepJournal.decisions`). A wait is journalled once per reason.
- **The check at Keep runs in chunks of `LineCheck.MOST`.** When it cannot run (the Mapper busy, the deck changed), the
  Keep is taken back and the draft waits. When a take-back fails, that is journalled and the draft is held.
- **The person's Keep is the advisor's path:** the gates again, the same check at Keep, the same claim. A HELD whose undo
  failed, with its entries still in the playbook, is refused rather than written twice.
- **G5 reads the brain whole**, as Sleep does (marks, archive, ledger, checks, each view's states). When it cannot be read
  the draft waits.
- **H1: no run settles a contradiction** in this version, so any "yes" holds, whether the verdict was keep or undo.
- **G6 refuses any op that names the person as its source**, add or edit; only the person's own act writes that.
- **G2 refuses only a check a draft brings.** The brief wraps run output, the edited entries as kept and the person's
  words in envelopes.
- **G9 also reads `against`, `needs` and step cards.** A draft's own refs never declare an address; only what the host
  recorded as read outside does.
- **A provider error is not a Hold.** The draft waits, and the next keeper of the campaign's keeper order is tried.
  `Draft.writers` keeps every connection that wrote into a carried draft, and the advisor is none of them.

---

## 6. The campaign (`core/ai/swarm/Campaign.kt`)

```
Campaign(
  id, name, deck, web, made, desk,
  profile: RunProfile,                // saved on the desk; destructive Off; asks ASSUME; unit crews run with resume off (§9)
  failover: Map<role, List<RouteStep>>,
  warnAt: Dollars,                    // D8: a daily line that only warns; default $150 (P5)
  quiet: Hours?,                      // optional hours with no model units
  effects: EffectsBudget,             // §13
  lanes: Lanes,                       // model lanes per connection, CPU lane size
  keepBacklog, spotCheck, bar,
  state: RUNNING | PAUSED | STOPPED,
)
```

- `<data>/ai/swarm/<campaign>/campaign.json`, and `log.jsonl`, append-only, folded by `CampaignFold` as `CrewFold`
  folds a crew. Entries: `Made`, `CycleBegan`, `Board`, `Planned`, `Admitted`, `Refused`, `UnitQueued`, `UnitBegan`,
  `UnitEnded`, `Requeued`, `Handover`, `GateDeclared`, `GateVerdict`, `ExamSat`, `Steer`, `Paused`, `Resumed`, `Stopped`.
- **Each unit is an ordinary crew** in a conversation of its own (`AiSession.MODE_SWARM`), so every bound of
  `CrewEngine` holds: tasks, depth, budget, stalls, claims. The campaign never raises a cap; it starts more crews.
- `neue/ai/swarm/Swarms.kt` is the holder: lazy `h.swarm`, on `Background.scope("swarm", …)`, the desk's alone. Every
  model loop it starts is wrapped with `tracedFor`.
- One campaign a deck. Two campaigns on one desk share lanes.
- **A unit is never asked near the end of its budget** (kai, 28 December 2026): it uses the whole of it, which ends it, as Overnight
  does (`RunProfile.asksNearEnd`).
- **The daily line only warns** (D8). Spend is read from each `AgentEvent.Round` through `Prices`, as `CrewBudget`
  reads it. Past `warnAt`, the progress chapter's head and the phone's Now tab say "Today: $212, over your $150 line",
  with one notice a day (`RemoteNotices`). Nothing pauses. A call the app cannot price is said as "plus unpriced calls
  on <connection>", never guessed. A plan connection shows its share of the plan's limit instead. Each unit's crew
  keeps the engine's own bounds; the campaign sets no dollar pool on them.
- **Starting** shows a card with the profile, the routes, the budgets and this sentence: "The advisor keeps or undoes
  what the swarm writes without asking you. Every decision is saved for you to review and reverse." At the desk that
  is a click. From the phone it is `RemoteMessage.Start` naming a campaign saved on the desk, signed.

## 7. The scheduler and the gap board (`core/ai/swarm/GapBoard.kt`, `SwarmQueue.kt`)

### 7.1 Units

| Unit | Who | Makes |
|---|---|---|
| `recheck` | Code (`checker`) | States, by checks only (§12) |
| `check` | Code | A `Check` record for one item |
| `study-line` | `worker` | LINE drafts, each run through `playbook_check` in the unit |
| `study-decision` | `worker` | DECISION drafts with `DecisionCheck` |
| `opponent-read` | `scout` then `worker` | An opponent deck's plan, cards and choke points; outside-sourced |
| `matchup-study` | `worker` | MATCHUP entries keyed by `Play.againstId`, and siding (`SideChooser`) |
| `map` | Code | Mapper and goldfish runs, stress sets (`core/duel/mapper`) |
| `series` | Code | A declared gate (§14) |
| `chapter` | `worker` | A book chapter (`reader_guide`, `BookWriter`) |
| `effects` | `worker` under `MODE_EFFECTS` | Field cards' scripts, within §13 |
| `seminar-read` | `worker` | Drafts that cite and quote the seminar (§16) |
| `teach-back` | A fresh session, then code | A readiness reading for a part (§7.4) |
| `plan` | `planner` | Proposals and estimates (§8) |
| `exam` | `exam-position` | A sealed sitting (§14.2) |
| `league` | later | — |

### 7.2 The objective (D9)

One question orders everything: **can kai read the guide and win a regional with this deck?** It has two measured halves.

- **The match win at the event**: the expected match win across the web with its range.
  - From kai's own logged games it is `EventOdds.read` (`core/prep/EventOdds.kt`), unchanged.
  - From simulated series it is `SeriesReading` weighted by shares, with `SeriesCoverage` beside it
    (`core/duel/match/series`). Simulated games are never kai's: the two are shown side by side and never added.
- **Readiness per part**: whether the guide lets a player play that part (§7.4).

The swarm's score for a part is how far it is from ready, weighted by how much the event turns on it.

### 7.3 The parts (`core/ai/swarm/rate/Parts.kt`)

Derived by code from the deck and the web at each cycle, never a fixed list:

| Part | One per | Weight toward the event |
|---|---|---|
| `plan` | The deck: its game plan and openers | 1 |
| `lines` | Each starter family the Mapper finds (`StarterTable`) | The share of dealt hands that open it |
| `decisions` | The deck's key decisions (`Decisions` kinds seen in its games and reviews) | How often the kind comes up per game |
| `field:<deck>` | Each deck in the web | Its web share |
| `matchup:<deck>` | Each deck in the web | Its web share |
| `siding:<deck>` | Each deck in the web | Its share × the post-side games' share of a match |
| `rulings` | The deck's interactions with the field's cards | The share of matchups each touches |
| `guide:<chapter>` | Each chapter of the book | The weight of the part it teaches |

A deck added to the web, a share that moves, or a new starter family changes the parts at the next cycle, and the log
says so (`Parts` entry).

### 7.4 A part's competency (`core/ai/swarm/rate/Competency.kt`)

```
Rating(part, low, point, high, kind: MEASURED | ESTIMATE, readings: List<Reading>, at)
Reading(what, value, low, high, n, source)     // source: a check set, a series id, a ledger read, a journal range
```

A rating is on 0–1 with an 80 % range. It is built from readings, each with what measured it:

| Reading | For | From |
|---|---|---|
| Coverage | every part | The share of the part's targets (boards, starters, decision kinds, the opponent's choke points) that have a **kept** item. `BrainItems`, the Mapper's `BoardLibrary`. |
| Checked share | `plan`, `lines`, `decisions`, `rulings` | Kept items CHECKED or MEASURED over those checkable, Wilson range. UNCHECKABLE for unwritten cards is counted apart and named. |
| Series | `matchup`, `siding` | The paired win rate against that deck with its Newcombe range (`MatchSeries`, `SeriesReading`), pre- and post-side; `SideCoverage` for siding. |
| The person's games | `matchup` | The ledger's games against that strategy (`MatchupLedger`), where there are any. |
| Misplays | `decisions`, `matchup` | `MisplayRate` and `AiBesideYou` on the games played, by kind and matchup. |
| Stress | `lines` | Boards kept through the suite's hand traps (`StressSearch`). |
| Kept that held | every part | The share of the advisor's Keeps in this part not later CONTRADICTED or reversed (§5.8). A low one lowers the rating. |
| Teach-back | `guide`, and each part's readiness | Below. |

- **Combination.** A part's rating is the lower of its coverage and the mean of its other readings, each weighted by
  its `n`. Its range is the widest of the ranges it rests on. A part with no reading but coverage is at most coverage.
- **Where nothing is measured**, and only there, the planner's rating stands in: `kind = ESTIMATE`, with its reasons,
  a range no narrower than ±0.25, capped at 0.5. **An estimate never outweighs a measurement**: the moment a part has one
  measured reading the estimate is dropped from the number and kept only as a note. A planner cannot rate a part ready.
- **A rating rises only on a new reading.** `Competency.next(prev, readings)` caps the result at `prev` when no
  reading is newer than `prev.at`. Words, a Keep count or a longer chapter move nothing.
- **The sealed exam is not a reading.** It is shown on the front page as a whole-deck number (§14.2) and is not an
  input of `Competency` or `Allocation`.

**Readiness: "can kai play it from the guide".** A part is *ready* when all three hold, each measured:
1. **Covered**: every target of the part has a block in the guide that cites a kept item (`BookWriter`'s ids).
2. **Grounded**: the cited claims are kept, and those that can be checked are CHECKED; every number has a proof (G1).
3. **Followable**: a **teach-back** passes (P6, proposed).

**The teach-back** (`core/ai/swarm/rate/TeachBack.kt`). A fresh session is given the part's guide chapters and nothing
else: no playbook, no brain, no tools but an answer tool. It is asked practice positions for that part and graded by
the engine.
- **The positions are not the exam's.** They are made by code, new each sitting, from fresh seeds:
  - Mapper and goldfish hands for `lines` (right = reaching a board within one step of the library's best for that
    hand);
  - `Review.judge`'s ways for `decisions` and `matchup` (right = within an inaccuracy of the best, as `MisplayDrills`
    grades);
  - `RulingCheck` positions for `rulings`.
- **This fits the exam's rules** because no held-out replay or sitting is involved: positions come from the engine, the
  grader is the engine, and the sitter writes nothing. Fresh seeds each sitting mean the loop cannot learn the test; it
  can only make the guide teach better.
- **The author's held-out replays do not fit, and are not used here.** A part-level score from them would steer the
  loop on the sealed set, which §4 rule 4 forbids. They stay the weekly whole-deck reading only.
- **What it cannot measure, said plainly:** a model following the guide is a proxy for kai following it. His marks
  (`WRONG`, `QUESTION`) and, if he wants them, the same positions offered to him as drills in Prep (`Drill`) are the
  check on the proxy. A matchup position is only as good as the engine's play of the opponent.
- The sitter runs on a route that is not the chapter's writer where another exists, and never on Codex.

### 7.5 Allocation (`core/ai/swarm/rate/Allocation.kt`)

For each part, `gap = 1 − rating.low`. Using the low end makes an unmeasured or thinly measured part look as weak as
it might be. That is the exploration: wide ranges draw work until they narrow.

For each (kind of part, unit kind) the desk keeps a **yield**: how much that unit kind has raised such a part's rating
per hour of work on this desk, read from the log (`Yield`: the last 20 units, with a floor so a kind that has not
worked yet is tried). A unit whose drafts were all refused or undone counts as an hour with no gain, so the swarm moves
off what the advisor keeps rejecting.

`gain per hour = weight(part) × gap(part) × yield(kind of part, unit kind)`

- **Lanes go to the highest gain per hour**, re-read as each unit ends, not once a cycle.
- **Never starved.** A tenth of the lanes, at least one, goes round-robin to the parts with the fewest readings. A part
  whose rating has not been read for three cycles gets a measuring unit (`check`, `map`, `series`, `teach-back`) before
  anything else of its own.
- **Diminishing.** Each unit queued on a part multiplies that part's remaining gain by 0.7 for the cycle, so one weak
  part does not take every lane.
- **kai's steer marks** multiply a part's gain: `PRIORITY` ×4, `DEEPER` ×3, `QUESTION` ×2. `ENOUGH` sets it to zero.
  `WRONG` queues its re-check first. A mark decays by half each cycle unless he renews it. Marks change where work
  goes; they never change a rating.
- **The planner's proposals** enter as units with the allocation's own gain × 1.5, capped at a third of the lanes (§8).
- **A paused class** (§5.8) halves the gain of the parts that produce it.
- **What is written and waits counts as work on its part** (kai, 28 December 2026; `Rests`). Each draft held for the person or
  waiting for the advisor diminishes its part as a queued unit does. The planner is given the counts, and a unit's brief lists
  what its part's drafts already hold. A draft that read outside the app is named there by its cards alone.
- **A part that goes round in circles rests.** It has had three writing units, and the last two brought nothing new: nothing
  drafted, everything refused or undone, or only what an earlier draft of the campaign says already (the same kind and
  opponent, four cards of five; for anything but a line, half the title's words too). New work held for the person is new.
  - Code counts it from the log, the drafts and the journal, never from a model's words. The log gets a `rests` line and one
    quiet note is shown. The part's lanes go to the others, and the engine's checks of it go on.
  - It is taken up again, with a `wakes` line, when the person keeps or takes back one of its drafts, marks it or presses
    Go on, or when the deck or its field changes. An entry or the guide edited by hand does not wake it. The campaign's line in
    Settings and on the phone names the parts at rest and says what wakes one (`Rests.page`).
  - Where every part rests, those marked Enough left out, the campaign says so and is not paused. No planner is asked. Each part gets one unit as the next
    cycle begins, and then one a day.
  - Three units in a row that failed for another reason rest their part for an hour, with no line of its own.
- **Measuring units are in the same sum.** A `series` or `teach-back` has a yield in range narrowed per hour, so the
  swarm measures when not knowing costs more than not writing.

There is no weight by kind and no fixed share for kai's deck against the field. Right after a seminar the deck's own
parts are all gap at weight 1, so they draw the work by themselves; as they fill, the field's shares take over.

### 7.6 The board and a cycle

- **The board** (`GapBoard.compute`) is the parts with their ratings, readings, gaps, yields and the queue they imply,
  from the stores only. It also lists, for the planner and the chapter: field cards with no written effect by checks
  blocked (`FxTrust`), `REBASE` flags, and chapters behind their sources.
- **A cycle**: 1. `recheck` (code, §12). 2. Parts and ratings. 3. `plan`, and admission (§8). 4. Fill lanes by §7.5
  until the cycle's end (default six hours). 5. The regional view and the progress chapter (§10.1). Drafts are gated
  and judged as they arrive.

### 7.7 Holding it honest

- `SwarmLawTest.allocationNeverReadsTheExam`: nothing of `core/ai/exam` is imported by `Parts`, `Competency`,
  `Allocation`, `Yield` or `GapBoard` (read off the sources, as `ArchitectureLawTest` reads).
- `CompetencyTest`: `aRatingNeverRisesWithoutANewerReading`, `anEstimateNeverOutweighsAMeasurement`,
  `anEstimateIsCappedAndNeverReady`, `aRangeIsNeverNarrowerThanWhatItRestsOn`, `aKeepCountAloneMovesNothing`.
- `AllocationTest`: `anUnmeasuredPartIsNeverStarved`, `aSteerMarkMovesWorkAndNoRating`, `aMarkDecays`,
  `thePlannerNeverTakesMoreThanAThird`, `rejectedWorkLowersItsYield`.
- `TeachBackTest`: `theSitterIsGivenTheGuideAlone`, `positionsAreNeverTheExams`, `seedsAreNewEachSitting`,
  `theEngineGrades`.
- `PartsTest.thePartsFollowTheWebAndTheDeck` (a share moved, a deck added, a starter family found).
- Every `Reading` carries a `source` that resolves; `RegionalViewTest.everyNumberHasItsSource` (§10.1).

### 7.8 As built (X.4)

- **Parts** come from the deck's web (shares as the web holds them) and its book's chapters. Starter families and decision
  kinds are not wired to the Mapper and the reviews yet, so `lines` and `decisions` are one part each.
- **Readings** come from the stores: coverage and checked share from the brain's states over the playbook as stored, the
  advisor's "kept that held" by calibration class, and teach-back records. Each reading is dated by the newest entry or check
  it counts, so a reading is new only when what it measures changed. Ratings are kept per campaign in
  `swarm/<campaign>/ratings.json` (the desk's own, not backed up).
- **Units this desk runs** in this release: `study-line`, `opponent-read`, `matchup-study`, `seminar-read` (writing; playbook
  drafts only) and `check` (the app's own line checks). The allocation chooses only among these (`SwarmScheduler.runnable`).
  `study-decision`, `chapter`, `map`, `series`, `teach-back` and `effects` are designed in core (`Allocation`, `TeachBack`,
  `EffectsPlan`) but no unit of them runs yet. Decisions and rulings need `DecisionCheck`/`RulingCheck` runs on a draft (G10),
  and a chapter is a book draft, which X.1 does not hold.
- **The regional view** is written each cycle with readiness by part, what to read first and what is weak. Its match-win
  rows (`EventOdds`, `SeriesReading`) and the sealed exam are not wired yet: a row with no source is not drawn, so the page
  says nothing is measured rather than guessing.
- **The planner** runs once a cycle on the first answering step of the keeper's order, with `swarm_propose` alone on a
  tool server of its own (`MODE_PLANNER`, `Roles.PLANNER`), traced. Code admits each item.
- **The seminar** (§16): a `seminar-read` unit is handed its part of the timeline in its brief (`SeminarTimeline.chunks`).
  It holds `seminar_read`/`seminar_search` as a worker, since they are in `AiTools.readOnly`, to read around a moment. It
  runs in `MODE_SWARM`, not `MODE_SEMINAR`: its writes are drafts. G11 (`SeminarCite`) resolves every
  `seminar:<id>@mm:ss` citation and its quote against the seminar on this desk.

### 7.9 As built (the X.3/X.4 review)

- **Lanes are chosen together.** Every free lane is chosen in one call. The starve share (a tenth) and the planner's share
  (a third) are of the cycle's lanes, counted from the units queued since the cycle began (`Allocation.FEWEST`, `PLANNED`).
  A kind that cannot move its part is never chosen (`Inputs.moves`): `check` goes only to the lines part, and only while
  it has said lines.
- **The planner plans the cycle that begins next.** It runs once per cycle, remembered by a `planned` line in the log,
  and its admissions are logged under that cycle. No model is asked in quiet hours: not a unit, the advisor or the planner.
- **Coverage is a target the app set**, and every reading says so in its source; the regional view shows it there. Plan
  coverage counts the game plan's own principles: no matchup's, and none of the person's corrections. Held-up readings
  are dated by their own decisions, and a field part reads both field classes.
- **The spot check is drawn from a keeper's own decisions** (`KeeperCalibration.byAdvisor`), ranked by a hash of the
  day's seed and the entry's number, so it stays put as the journal grows. Only reviews of what a keeper kept or undid
  count (`advisorReviews`). Keeping or undoing a hold is the person's decision on it, so it neither counts against the
  advisor nor resets the run of agreed holds.
- **A reversal carries whether it was sampled,** and the desk decides that from its own spot list, never the phone's word.
  A row's print includes the draft's standing decision, so a decision that moved since is refused.
- **Classes are per campaign:** the campaign is in the class card's print, and an unknown campaign is refused. The
  feed, the progress chapter and H4 all read one `Swarms.classReadings`, which honours resumes and hand pauses.
- **A steer mark names one of the campaign's parts** from the feed's `targets`; the desk refuses any other. A WRONG's
  lines are re-checked first.
- **G11:** a quote of speech is four words or more, matched on word boundaries. An event is quoted whole. A quote kept
  before this rule is still read by its words when marking stale.
- **Off the frame thread:** the feed is read on IO (the remote's own feed takes the last one read), the judge's reads
  are on IO, and the drafts are cached by revision.
- `SwarmLawTest` also reads `SwarmScheduler.kt` and `SwarmCampaigns.kt`. `SwarmMeasures` is left out on purpose: it
  holds the exam, which chooses no work.

### 7.10 As built (the second review of the X.4 findings)

- **At one or two lanes the work still varies.**
  - The starve slot is offered only to parts that a runnable unit can move.
  - The planner gets at least one slot a cycle while it has an admitted item.
  - The cycle's own choices diminish a part, as units in flight do (`Allocation.Inputs.chosenThisCycle`).
  - Tested on the desk's own runnable set, at one lane and at two (`X34ProbeTest`).
- **A restart resumes the open cycle.** It reads that cycle's parts and ratings again, with no planner, no re-check and no
  new `cycle-began`.
- **The person's final word decides a review** (`KeeperCalibration.reviews` follows reversal chains). Undone then kept
  again agrees with the advisor. The run of agreed holds is "in a row" again: a hold the person kept or undid, or a
  reversal of the advisor, breaks it.
- **The day's spot check is drawn once and kept** (`spot` in the campaign's log). Holds are never drawn. The phone's
  signed `sampled` is honoured.
- **A WRONG mark's lines are re-checked first, stale or not**, ahead of any cut. The mark is retired once its lines have
  been checked since it was made (`Steer.wrongLines`).
- **Signatures are checked under the journal's lock**, one row at a time for a batch.
- **Off the frame thread:** messages from the phone, the judge's reads, and a fresh feed for the sealed mail. The live
  feed keeps one read in flight.
- **No model is asked in quiet hours**, the advisor included: a draft finished then waits unjudged.
- **Held-up readings are dated by every change that moves them.**

### 7.11 As built (the on-path review)

- **A settled draft is never written over.** A unit queued again after a restart that fell between its draft's save and its
  end ends at once (`Swarms.SETTLED`); a waiting draft is judged where it waits. `saveDraft` refuses an open draft over a
  settled one, whatever wrote it. The unit's `unit-ended` still follows its judging, so its gain counts what was kept.
- **A Keep a re-check proved since is still undone** (`KeepApply.same`: its check, confidence and stamp are not words), and
  goes with its check. `landed` reads the whole entry the Keep set, not its title and body alone.
- **Undoing a hold whose entries stayed** (an undo or a take-back that failed) takes them out under the claim, or says it
  could not (`KeepApply.leftIn`). The person may withdraw their own Keep while it waits to land.
- **Taint is put on a unit's draft as the crew records it** (`CrewReviews.onTaint`), not only at the unit's end.
- **A Keep found landed after a restart settles as any Keep lands**: under the playbook's claim, never during a sitting,
  past a cancellation.
- **Units started by hand** log their spend in their hand campaign's log, and their waiting drafts are judged again once
  what each waited on changed, at launch and after each such unit.
- **A second WRONG on one part is its own entry** (the day and the mark in its title), and the desk says the words were kept
  only when the playbook holds them.
- **The scheduler's checks** (a check unit, a cycle's re-check) write Check records, so they take the playbook's claim and
  never run during a sitting; busy, they are skipped until next time.
- **G10 stays as §5.3 has it.** No unit runs `DecisionCheck` or `RulingCheck` yet, so a unit's write of a decision or a
  ruling is refused when it is written, with why, rather than drafted for G10 to refuse.
- **A unit that could never run on its connection goes on with the next** (B1378): its crew refused to start it, or the
  provider answered 400 or 404 (`CampaignDecisions.pauses`). That connection is passed over for a while, as one out is. With
  no other left in the order that has not refused the same unit since the last Go on, the campaign pauses, with the reason in its log and a note that names the connection.
  The unit waits for such another while that one is out, and holds no lane as it waits (B1404); once three wait for one part
  nothing more is queued for it, and the log says once a cycle which connection is waited for and why. Where each other one waits for the person (a refused
  key, an empty account) the unit ends instead, what it wrote going to the advisor, and the night goes on.
  A unit given up so may have been paid for first, so it counts as failed in its part's rest: three in a row rest the part an hour. It
  counts for nothing in the yield or among a seminar part's three tries, and the seminar's part is given again an hour later. Where every connection is out and only the person can bring one back, they are told
  once a cycle, and the campaign is not paused, since one that refused is asked again after its twenty minutes.
- **G8 reads the campaign's own deck** from its file (a hand campaign: the deck it is named for), never the draft's word.
- A second advisor of the writer's own make and family is marked same-model, and a phone's agreement is checked and
  written under the journal's lock.

### 7.12 As built (the independent review), and what is known

- **A declared gate series stops with the switch** (`PlaybookSeries.stopDeclared`) and writes nothing after it: neither its
  verdict nor its record. Its declared deals may run again later, from the start.
- **A Keep's draft is WAITING with its decision before the intent is journalled**, so a crash in the check leaves it to the
  recovery path. A withdraw is refused while that intent is open. An add whose id is still there counts as landed, even
  edited, since ids are never reused.
- **Off the frame thread:** the desk's journal. **One at a time:** the OS's keep-awake and login calls, so an off and an on
  can never land out of order. A paused campaign holds the desk awake no longer. The login entry goes with the switch even
  when Heavy Swarm was never built.
- **Unit ids are unique within a millisecond.** **A line whose check keeps failing waits** half an hour, doubling to half a
  day (`CheckBackoff`, for the app's run). A check that could not run counts as none. `append` reads the log again only when
  something else wrote it.
- **The person's corrections are always conflict candidates**, so H1 guards them. **Outside sources are capped and reach
  the advisor by host only, inside the envelope.** The desk offers Undo on a hold that kept its undo. "consult" left G9's
  list. A unit keeps the draft as stored, never one the store refused. A campaign whose file cannot be read has its drafts
  held, said once in its log.

Known, and not changed in this release:

- `Competency` never returns ESTIMATE today (every part has a coverage reading with n > 0), so the planner's estimates
  become notes only; `next()` would cap an estimate at the first 0.0 point anyway.
- The teach-back readings drop Wilson's range (they are not produced yet).
- The `lines`, `decisions` and `guide` parts share the deck-wide numbers.
- `KeepApply.same` ignores a confidence the person edited by hand: such an edit does not block the undo.
- `DraftState.SETTLED` leaves out HELD, while `Swarms.settled` counts it: a held draft is never re-run by its unit, and is
  judged again only through the person's reversal.
- A person's own chapter whose id slugs exactly to `swarm-regional` or `swarm-progress` would be replaced by the view.

## 8. The planner (`Roles.PLANNER`, `core/ai/swarm/PlanAdmit.kt`)

- One task a cycle on the strongest route, look-only, with the board, the steer marks, the last progress chapter and
  the calibration reading. It has no memory of earlier cycles but those documents, so it is safe across a handoff.
- It answers through `swarm_propose(items: [{kind, deck, against?, target, why, share?}])`, at most 12.
- **Admission is code's.** A proposal is admitted only if:
  - its kind is in §7.1 and not `series`, `exam`, `teach-back`, `effects` or `plan` (gates, exams and spending are never the
    planner's to start);
  - its deck and opponent are in the campaign's scope and web;
  - its target resolves to a real id (an item, a card, a board, a matchup);
  - it does not duplicate a queued unit.
- Admitted items get the allocation's own gain times 1.5 (§7.5), capped at a third of the lanes, so a planner cannot
  starve the measured gaps.
- **It also rates what nothing measures.** `swarm_propose` takes `ratings: [{part, value, why}]`. Code accepts one only
  for a part with no measured reading, as an ESTIMATE under §7.4's caps. Refusals are logged with why and shown to the next planner.
- The planner's `why` is shown to kai in the progress chapter and goes in no prompt but the next planner's.

## 9. Provider handoff (`core/ai/swarm/Failover.kt`, `Handover.kt`)

- **The order.** `failover[role]` is a list of `RouteStep(connection, model | family, effort)`, this desk's connections
  only (device-only, like `routeConnections`). The stricter of the route's and the panel's ceiling applies at each step
  (`AiConnection.ceiling`); a step that may not do what the unit needs is skipped and said.
- **When it moves.** A lane's connection is *out* when `StudyRetry` has waited past `Failover.PATIENCE` (default 20
  minutes), the budget reads spent (`CrewBudget`), the key is refused, or kai sends `Route` (below).
- **What moves is the unit, not the task.** A running task is ended at its part boundary (parts as `StudyChunks` cuts
  them) and its crew is **cancelled**, so nothing takes it up again. `Crews.resume` is unchanged, and only `Swarms.restore` calls it: a
  unit's crew runs with the profile's `resume` off, and after a restart `Swarms.restore` alone decides, from the
  campaign's log, whether a unit's stopped crew goes on where it was (its own connection, `Crews.resume`) or is
  cancelled and re-queued. A unit never runs twice. The re-queued unit carries a
  **handover brief** and starts on the next step as a new crew and a new conversation.
- **The handover brief is code's**, built from durable state: the unit's own brief, the drafts it saved (ids and
  titles), the checks that ran and their results, the parts done, and what the unit kind still requires. No transcript,
  no summary by the old model. A unit must therefore save its work as drafts as it goes; a unit that keeps findings
  only in its conversation loses them, and its role's instructions say so.
- **Coming back.** When a higher step answers again, new units start there. Running ones finish where they are.
- **As built (X.2).** `Swarms.restore` (`SwarmCampaigns.restore`) re-queues every unit a restart left running, and never
  calls `Crews.resume`: that takes a task up in a stored conversation's mode, and a unit's crew has none, so it would come
  back without `MODE_SWARM`'s bars. The unit goes on as a new crew from its saved draft and the handover brief, which is
  what a handoff does anyway; a unit still never runs twice. A connection is read as out from its unit's failure words
  (a limit, a refused key, a spent budget: `SwarmCampaigns.outOf`) and is out for `Failover.PATIENCE`.
- **From the phone.** `RemoteMessage.Route(campaign, order, print, approval)` names a failover order saved on the desk
  ("Claude first", "OpenAI first", "plans only") and is signed. It carries no connection and no key.
- **Blind roles** skip Codex at every step. If nothing else is left the unit waits.
- **As built (the provider mix, 2026-12).** The start card sets both orders before a run: **Decides** (the planner and
  the advisor, the `keeper` order) and **Writes** (the units, the `worker` order). Each is every connection, on or off, in
  order, with an optional model from its live list (`StartOrders`). Kai's example takes a click an order: Claude Code
  alone decides, DeepSeek alone writes. With an order the person set (`Campaign.ordersSet`) the advisor comes from that
  order alone. The planner uses its step's pinned model. A worker's route never moves a unit off its step's connection,
  and the step's pin wins over the route's model (`Routes.inCampaign`). `KeeperPick.maker` reads Grok as xAI, Kimi and
  Moonshot as Moonshot and MiMo as Xiaomi, so D2's two makers count right; the card says when every advisor is of one
  maker.

## 10. The guide, and steering

### 10.1 The regional view and the progress chapter (`core/ai/swarm/RegionalView.kt`, `ProgressChapter.kt`)

**The guide is organised around winning the event.** `RegionalView` is the book's front page: a reserved chapter
written whole by code from `Competency` and the stores.

1. **Where you stand.** The expected match win across the web with its range: from your own games (`EventOdds`), and
   from simulated series beside it, with coverage. The weekly sealed exam as one whole-deck number.
2. **Readiness by part.** A row a part: its rating with its range, ESTIMATE marked as such, ready or what is missing
   (covered, grounded, followable), and what measured it. A row opens its readings.
3. **Read first.** The chapters of the ready parts with the most weight, in the order a player needs them: the plan,
   the openers, then matchups by web share.
4. **How to win each matchup.** A card a field deck, by share: their plan in two lines, your line, what to side, the
   paired win rate with its range, and the link to its chapter. A matchup that is not ready says what is missing.
5. **Still weak.** The parts with the largest weighted gap, and what the swarm is doing about each now.

Every number shows its source (a check set, a series id, a ledger read), and a number with none is not drawn
(`RegionalViewTest.everyNumberHasItsSource`). The chapters themselves are written by units and kept by the advisor;
only this page and the progress chapter are code's.

**The progress chapter** feeds it: the log of what changed.

- A chapter of the deck's `GuideBook` with a reserved id, written whole by code at each cycle's end and when a hold is
  raised. Its numbers come from the stores and the journal; no model writes a word of it.
- Sections: since the last cycle; kept, undone, held and refused by kind; what was checked and what failed; measured
  numbers with their proofs; each field deck's coverage; the queue's top ten and why; the advisor's calibration;
  provider status; what waits for kai.
- It also carries today's spend against the warning line (D8).
- **The desk is the book's only writer while a campaign runs**, so whole-file `NEWER` is safe for `*.book.json`. The
  phone never edits the book.

### 10.2 Drafts on the phone

Review note B1. The synced book holds kept content only. The phone learns of drafts from the desk, signed:

- `SwarmFeed` (`core/ai/swarm/SwarmFeed.kt`), sent beside `RemoteFeed` over the door and sealed into the mail folder:
  the campaign's state, lanes, the counts, and `DraftStatus(block or item id, outcome, entry n)` for the newest 200
  waiting, held and refused drafts.
- `BookReader` on the phone overlays it: a chapter's head shows "3 drafts wait, 1 held", and a held or waiting block is
  drawn from the feed under a "Draft · not kept" rule, never from a synced file.
- If the feed is older than the book, the reader says "status as of <time>" and draws nothing as a draft it cannot
  vouch for.

### 10.3 Steer marks

Review note B2. Marks from the phone do not edit `*.notes.json`.

- `RemoteMessage.Steer(campaign, deck, target: block | item | matchup | chapter, mark, words, print, approval)` with
  `mark` in `PRIORITY | DEEPER | QUESTION | WRONG | ENOUGH`.
- It travels over the door, or as a signed letter (`RemoteMail`). The desk applies it: a `Steer` log entry, a gain
  multiplier (§7.5), and a mark merged into the deck's notes by the desk, the one writer.
- `WRONG` with words is the person's correction: it is kept as a person-sourced item (`SAID`, source person), so G6 and
  H1 protect it, and the item it marks is re-queued. Because it will count as "the person said", it is always signed.
- `ENOUGH` drops a target's score to zero until lifted.
- The phone keeps an outbox and shows each mark as sent, then as applied once the feed echoes it.
- kai's ordinary notes and highlights on the phone stay `BookNotes` as today, newer wins; only steering goes by
  message.

### 10.3½ As built (X.3)

- The phone's six kinds are `SwarmReverse`, `SwarmReverseBatch`, `SwarmSteer`, `SwarmRoute`, `SwarmClass` and `SwarmStart`
  (the crews' `Start` keeps its name). Each is signed over a print the phone works out from what it shows, and the desk
  works the same print out again from the live journal or campaign before it applies anything. `SwarmReverse` also takes
  `to = agree`: the person's Agree on a decision, which is how calibration counts what they looked at. An older desk
  answers an unknown kind with "a message of a kind this desk does not read: update Neue on the desk".
- The journal reaches the phone as the feed's newest 60 rows (over the door and in the sealed feed) and as sealed pages
  in the desk's mail folder (`mail/desk/swarm/<campaign>/page-<k>.json`). Paging the door on request is left for later.
- A steer mark is a line of the campaign's log and a gain. It is not merged into the deck's `notes.json`. A WRONG with
  words goes into the playbook as the person's own entry (`Steer.correction`, source "the person", `steer:<n>`).
- The drafts overlay is the panel's Guide tab: drafts by status under "Draft · not kept", from the signed feed. The book
  reader itself is unchanged.
- There is no `NeueSmokeTest` walk for a signed reversal: the emulator has no paired desk. `SwarmMessagesTest` covers what
  a reversal signs, and `RemoteDesk.swarm` checks it again.

### 10.4 Batched views (`neue/remote/SwarmPanel.kt`)

One screen, four tabs: **Now** (state, lanes, provider, today's spend against the line, Stop and Pause), **Guide**
(the reader, opening on the regional view, with the overlay),
**Decisions** (the journal, §5.7, with the spot check), **Held** (drafts of §5.6 in batches by chapter or opponent, each
batch one signature). At 360 dp each is one column.

## 11. Staying up (`neue/platform/KeepAwake`, `LoginStart`; expect/actual, desk only)

| OS | Keep awake while a campaign runs | Start at login |
|---|---|---|
| Windows | `SetThreadExecutionState(ES_CONTINUOUS \| ES_SYSTEM_REQUIRED)` from a `Background.thread`; cleared on stop | A value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |
| macOS | A child `caffeinate -i -w <pid>` | A LaunchAgent plist in `~/Library/LaunchAgents` |
| Linux | A child `systemd-inhibit --what=idle:sleep`; absent, none, and said | A `.desktop` file in `~/.config/autostart` |

- Both are device-only preferences (`SyncedPrefs.DEVICE`) and `AiSettings.INTERNAL`: Ai never sets them.
- The display may sleep; the system may not. A closed laptop lid still sleeps on most machines, and Settings says so.
- At launch `Swarms.restore` takes up each RUNNING campaign: the log is folded, and each unit that was running goes on from its last part or is re-queued by §9.
- Windows needs a native call. If the build has no JNA, a child PowerShell holding the request is the fallback; decide
  at build time, not here. **As built (X.2):** the build has no JNA, so Windows uses the child PowerShell, which ends with
  the app; Linux's child is `systemd-inhibit … tail --pid=<app>`, so it too ends with the app.

**As built (the X.1–X.3 review, hardening).**
- The Windows scripts go as `-EncodedCommand`, so no quoting rule touches the path. The keep-awake script says `HELD` only
  once Windows took the request; `hold` waits for that word and says why when it does not come. Switching Heavy Swarm or Ai
  off releases it and takes the login entry out.
- `restore` runs once per process (and again after a switch is turned back on). The first instance holds `swarm/desk.lock`
  for its life; a second runs no campaign and says so in Settings.
- A campaign made on another desk (`swarm/desk-id`, never synced or backed up) is paused at launch, never run from a file,
  and so is a campaign restored from a backup. Units already at work in this process are never queued again.
- A campaign's units, judges and three-ways are children of its loop, so Stop or a switch off ends them. Each step reads
  both switches. A failing step is logged (`failed`) and the loop backs off, doubling to an hour.
- An outage comes from typed signals only (`CampaignDecisions.outage`). A failure the backend marked `auth` or `retryable`
  is kept by the crew as a fixed opening of its words (`CrewFailure`). A provider status written as a status (`HTTP 429`,
  `status: 403`, "Anthropic answered 529") counts too, and the crew's own budget stop is the unit's, never the
  connection's. A refused key benches the connection at once. A busy one is waited out: its units are queued again on it
  until it has been busy past `Failover.PATIENCE_MS` (`waitedMs`, counted from when it first stayed busy). A model's words
  about limits are never an outage.
- **Units claim nothing; the Keep takes `playbook:<deck>`, bounded.** A unit's writes go to its own draft file. The
  advisor's Keep and the person's take the claim without waiting (`wait = false`). If the claim is busy, the draft WAITS
  with its decision kept (`Draft.decided`, `waitFor = claim`), holding nothing. It is judged again only once the claim is
  free, and the advisor is never asked twice. Lanes are counted across every campaign on the desk.
- **A waiting draft is judged again only when what it waited on has changed** (`WaitFor`): the engine (the Mapper), the
  claim, a sitting of the deck's exam, or, for a read that failed, half an hour. A Keep that needs the engine while it is
  busy waits before anything is applied, so nothing is written and taken back each tick.
- **The campaign loop is a supervisor.** A unit's, a check's or a judge's throw is caught and logged (`failed`); it never
  cancels its siblings or ends the loop.
- **A cancelled unit keeps its draft:** it is queued again with it, and its outside reads are recorded first.
- **Going on with a campaign here makes it this desk's** (`resume` rewrites `desk`). The desk's lock is taken once a
  process and reused (`SwarmFiles.lockDesk`). Keep-awake is asked off the frame thread, once a run of the app.
- Spend is logged per unit end, including cancelled units and units that threw. A unit that died with the app is logged as
  "unpriced". The advisor's and the planner's rounds are logged too, each on the connection and model it ran on.
- **Deferred:** rotating the campaign log and pruning UNDONE drafts. Drafts are kept for reversals (§5.2), and rotation
  needs a format decision; both are open for X.6.

## 12. The re-check, and "Sleep is never scheduled" (D6, decided)

`W.md` §13.8 says Sleep is suggested, never scheduled. `SleepRecheck` is Sleep's part 1. kai decided (2026-12-03) that
the code-only re-check at each cycle's start is not a Sleep.

**Wording to add to `W.md` §13.8:** "A sleep is a run that merges, cools, archives or rewords, and ends in a changeset
for the person. Re-running stale checks is not a sleep: it changes no item's words, makes no changeset, and moves
states only as a check moves them. A Heavy Swarm campaign runs the re-check at the start of each cycle. A sleep itself
is still never scheduled, and its ops still wait for the person's Keep."

- It runs inside a campaign only; nothing else schedules it.
- The swarm never starts a Sleep. When the brain passes Sleep's own thresholds the progress chapter carries the
  suggestion.
- `SwarmRecheckTest.theRecheckChangesNoWordsAndMakesNoChangeset`.

## 13. The field's effects (P4, proposed)

- A campaign's `EffectsBudget(perDay, total, dollars)`. Default 60 cards a day (one crew's `CrewForm.MAX_EFFECT_CARDS`),
  the field's whole count as the total, shown with `FxCost` before the campaign starts.
- **The ask is kai's.** The start card lists "Write the effects of N cards across M field decks, about $X". His click or
  signed Start is recorded through `NeueHolders.go` in `effects/asked.json`. A card that joins the field later is a new
  ask in the Held tab.
- The profile's `engine.writeEffects` must be Allow, else `effects` units are never queued and the board says which
  checks are blocked for want of cards.
- Cards are ordered by checks unblocked per card. Scripts start UNTESTED under `FxTrust`; a check that ran through one
  says so in its record and in the guide until the script is played or reviewed, as today.

## 14. Measurement

### 14.1 The gate ledger (`core/ai/swarm/GateLedger.kt`)

- `<data>/ai/swarm/<campaign>/gates.jsonl`. A `GateDeclared` entry is written before a series plays: the question, both
  arms, the deck print, the seeds, the number of deals, the stop rule and the week's family.
- A question's key is a hash of its arms and prints. A second declaration under a key that has a verdict is refused.
- Verdicts within a week's family are to be called by Holm at 95 % (`VersionCompare`'s rule): not wired yet (§14.4).
- At most three gates a week by default. Only code declares one: the scheduler, from the board, when enough kept and
  checked lines are new since the last gate. The planner cannot.
- Standing questions: the search seat with the kept playbook as its order against without (`W.md` §9); Ai at the table
  with the brain against without (`BrainSeries`), only if the profile's `matches` allows.

### 14.2 The weekly sealed exam

- One sitting a week per deck with a course (`core/ai/exam`, `ExamLog`), on the keeper's-grade route, never Codex.
- The scheduler drains the deck's writers first and holds the brain as `StudyClaims` requires.
- The score, its McNemar against the last sitting and the counts by state at the time go to the regional view as one
  whole-deck reading, and to the progress chapter.
- Nothing reads the score to choose work or to rate a part (§7.7). A fall of two sittings running raises a hold for kai; that is its only effect.

### 14.3 Regressions

- The re-check each cycle; `CONTRADICTED` found after a Keep counted against the keeper (§5.8), and lowering the part's rating (§7.4).
- G5 on every draft.
- A gate that reads worse than the last under the same question's successor is to be said at the chapter's head: not wired yet (§14.4).

### 14.4 As built (X.5, after its review)

- **The gate ledger is a deck's** (`SwarmPaths.deckGates`, read together with any older campaign ledger of the deck).
  Starting a new campaign never asks a decided question again.
  - **What a declaration fixes:** the deals' seeds and their count, the deck's print and the playbook's print (its checked
    lines). The key includes the playbook's print, so the question is asked again only of a playbook that grew.
  - **The run:** the swarm prepares its own plan for its own deck (`PlaybookSeries.planFor`) and plays exactly those deals
    (`startDeclared`); a run of other deals answers nothing (`GateLedger.runRefusal`).
  - **The verdict** comes from that run alone. It is written only if the deck and the playbook are still the ones declared
    (`GateLedger.verdictOf`). The ledger is appended through the shared, newline-guarded append.
- **Not wired yet:** `GateLedger.called` (Holm over a week), `regressed`, `ThreeWay.apart` and `ThreeWay.pick` have no
  caller in the app. The gate's question is judged by its series' own declared sign test.
- **The weekly sealed exam is built, switched off this release, and coming in the next patch** (`SealedExam.ENABLED =
  false`). Off, it is never due: a campaign never sits it, never holds writers for it, logs no `exam-sat` or `exam-hold`,
  and no row, chapter, Settings line or phone text speaks of it.
- **A sitting the person starts by hand still holds the swarm.** While `CourseExams` sits a deck's exam
  (`CourseExams.sitsOn`), the swarm's Keep on that deck waits (`WaitFor.SITTING`), no new writing unit starts, and the
  person's own Keep or undo is refused with why.
- **A sitting's connection is pinned when it begins** (`BlindWork.pinRefusal`). A change of connection or model
  mid-sitting stops it with its answers kept. The rest never runs on another model, or on Codex, under the first one's
  name.
- **Three-way drafting is built, switched off this release, and coming in the next patch** (`ThreeWay.ENABLED = false`).
  Off, `ThreeWay.wanted` is false, a matchup that matters runs as the ordinary single unit judged by `judgeNow`, and
  drafts handed to `judgeThree` are judged one at a time. Its known flaws, fixed before it is switched on: the pick's
  draft id, singly-judged held drafts, the brief's skipped safeguards, restore mid-three-way, and the merge brief.

## 15. Three-way drafting

- For a target kai marked `DEEPER` or `PRIORITY`, every `matchup-study` of a field deck above 10 % share, and any draft
  a single keeper held.
- Three writers on three steps of the failover order, each its own crew, no `agent_send` between them, each seeing
  kept knowledge only.
- Each draft goes through the gates alone. The survivors go to the keeper in one brief, labelled A, B, C in an order
  the code shuffles, with writers' names withheld.
- `swarm_verdict` then also takes `pick: A | B | C | none`. A merge is not a verdict: the keeper may answer `none` with
  reasons, and the scheduler queues one `worker` to write a merged draft, which enters the pipeline as new.
- With one provider set up it runs as three sessions of one model and the journal says so.

## 16. The seminar

The seminar has a shape on `origin/claude/seminar` (f0ef3a06; `docs/formats/SEMINAR.md` there). It is not on main; this
section is written against that branch.
- A timeline at `ai/seminars/<deck>/<id>.json`: `events` (what kai did, in the screen's words, with refs) and `speech`
  (what he said, `{from, to, text}`) on one clock.
- Ai reads it through `seminar_read` and `seminar_search` in `MODE_SEMINAR`, with sources written
  `seminar:<id>@mm:ss`.

**What is the person's, and what is not.**
- **The verbatim speech is the person's words.** A `speech` segment and a `mark` event are kai's.
- **Ai's reading of it is a draft that cites it.** "Open with Arianna because…" written by a unit is Ai's item whose
  source is `seminar:<id>@12:40`. It is not person-sourced, and it is judged like any draft.
- A transcript can be wrong, and a seminar can be transcribed again. So an item's quote is kept with the segment's
  `from`–`to` and the transcription's `model`. A re-transcription that changes the segment marks the items citing it
  for re-read; it never rewrites them.

**The first cycle's seminar unit** (`seminar-read`, a `worker` with `MODE_SEMINAR`'s reading tools):
- One unit a part of the timeline. Each draft carries at least one `seminar:<id>@mm:ss` source **and the quoted words**
  of the segment it rests on.
- **G11 Cited** (§5.3): code resolves each source to a real segment or event and checks the quote is that segment's
  text, after whitespace and case. A quote that is not there is refused. It is the kind of check `SHOWN` uses
  (`W.md` §4.1): a pointer verified to exist.
- Duel events give more than words. An `opening-hand` with its `duel-move`s and a `replay` ref is a line kai played.
  The unit drafts it as a LINE and runs `playbook_check` on it. Because kai made the moves, the replay may raise it to
  SHOWN under today's rule; a line Ai inferred from his speech alone is SAID.
- While any segment of the deck's seminars is unread, `seminar-read` units are queued first, ahead of the allocation.

**How G6 and H1 use the line.**
- **G6** keeps the person's words byte for byte. The timeline is never written by a unit (it is not a claimable
  resource), and a kept item's stored quote is never edited. An item whose *body* is Ai's reading may be edited or
  merged like any other, provided its sources and quotes survive (G5's Sources rule).
- **H1** fires on a contradiction of the *quote*, not of Ai's reading. `Conflicts.candidates` offers the keeper the
  quoted segments that share the draft's cards. A `yes` with no settling check is a Hold, shown to kai with his own
  words and the moment (`@12:40`).
- A contradiction of an earlier *reading* is ordinary: the newer draft may replace it if the gates and the advisor pass
  it, and the journal shows both.
- **When a check contradicts kai's words** (he says a line works; `LineCheck` stops at step 3), nothing of his is
  changed. The item reads CONTRADICTED with the run beside the quote, and it is listed under "Still weak" on the
  regional view as a question for him.
- kai's signed `WRONG` correction (§10.3) is the person's words too, with source `steer:<n>`.

Tests: `SeminarCiteTest` (`aQuoteThatIsNotInTheSegmentIsRefused`, `aReadingIsNeverPersonSourced`,
`theTimelineIsNeverWritten`, `aRetranscriptionMarksAndNeverRewrites`). The seminar's own shape is held by `OldDataTest`
on its branch.

## 17. The switch, and what stays as today

- `AiPrefs.heavySwarm` (default false; `SyncedPrefs.DEVICE`; `AiSettings.INTERNAL`). Off: no Swarm entry in the Crew
  dialog, the remote or the palette; `Swarms` is never built; no file under `ai/swarm/` is written.
- `MODE_SWARM`, `MODE_KEEPER` and `MODE_PLANNER` are rows of `AiModes`. `swarm_verdict` and `swarm_propose` are served
  only by their roles' own tool servers and are not in `AiTools.readOnly`; `swarm_state` is READ. They are one handler
  group, `AiSwarmTools`, one line of `AiHost.handlers`, with rows in `ToolTiers`.

**Unchanged:** ordinary crews, their review and `settle`; Sleep, its gate and its Keep; `Crews.resume`; states and
checks; the evidence ledger; the exam's held-out rule; `deck_propose`; taint for crews; the remote's five messages and
their signing; sync's rules; the table, the search and Teach Ai.

One thing worth a separate look, not part of this phase: a scheduled ordinary crew never settles its review, since each
run is a new conversation, so its pending writes are live and pile up.

## 18. Slices

Each ships alone behind `heavySwarm`, with the regional rule's switch discipline.

**X.1 Drafts and the advisor's Keep.** `Draft`, `DraftStore`, `SwarmRun`, `KeepGates`, `Roles.KEEPER`, `KeeperBrief`,
`swarm_verdict`, `KeepApply`, `KeepJournal`, a journal view at the desk, one hand-started unit kind (`study-line`).
- Tests: `KeepGatesTest` (a case per gate; `aNumberWithNoProofIsRefusedWhateverTheAdvisorSays`,
  `aTypedCheckIsRefused`, `aHeldOutReplayNeverReachesADraft`, `thePersonsWordsStayByteForByte`),
  `KeeperVerdictTest` (`aReplyWithNoCallIsAHold`, `aSecondCallIsRefused`, `aReliedCheckThatDoesNotExistVoidsIt`,
  `aLowSureKeepIsAHold`), `KeeperPickTest` (`aBlindDraftIsNeverJudgedOnCodex`, `anotherProviderIsPreferred`),
  `KeepApplyTest` (`aDraftNeverTouchesTheStoresBeforeKeep`, `anUndoRestoresEveryEntry`,
  `aReversedKeepFlagsWhatWasBuiltOnIt`), `KeepJournalTest` (append-only, a reversal is a new entry),
  `KeeperInjectionTest` (a poisoned draft in the envelope changes no verdict shape and reaches no outward tool).
- Laws: `ArchitectureLawTest` and `AiModes` rows; `ToolTiersTest`; `AiToolsTest` (`heavySwarm` INTERNAL); `SyncTest`
  (DEVICE); `OldDataTest` shapes for `Draft`, `JournalEntry`; `tracedFor` on the keeper's loop;
  `BackgroundScopeLawTest`; `InboundPath` test that `ai/swarm/` never arrives by sync.

**X.2 The campaign and handoff.** `Campaign`, `CampaignFold`, `Swarms`, units as crews, `Failover`, `Handover`,
`KeepAwake`, `LoginStart`, restore at launch, the backlog's back-pressure, the warning line, `SwarmPaths.backedUp`.
- Tests: `CampaignFoldTest`, `FailoverTest` (`aLimitMovesTheUnitNotTheTask`, `aStricterCeilingSkipsTheStep`,
  `aBlindRoleSkipsCodexAtEveryStep`), `HandoverTest` (`theBriefIsBuiltFromDraftsAndChecksOnly`),
  `SwarmRestoreTest`, `KeeperBacklogTest` (`noDraftIsKeptWhileTheAdvisorIsOut`), `SwarmBackupTest`,
  `WarnLineTest` (`theLineWarnsAndStopsNothing`, `anUnpricedCallIsSaidNeverGuessed`).
- Laws: `OldDataTest` for `campaign.json` and each log entry; the two preferences sorted and INTERNAL.

**X.3 The phone.** `SwarmFeed`, the sealed journal pages, `Reverse`, `ReverseBatch`, `Steer`, `Route`, `Class`,
`SwarmPanel`, the reader's overlay, the progress chapter, the spot check and calibration.
- Tests: `SwarmFeedTest` (bounded, no transcript, no key), `RemoteMessagesTest` grown (each new kind signs what its
  card shows; an older desk refuses an unknown kind in words), `SteerTest` (`aCorrectionIsAlwaysSigned`,
  `theDeskIsTheOnlyWriterOfTheNotes`), `KeeperCalibrationTest` (`onlyReviewedEntriesCount`,
  `twoReversalsInTenPauseTheClass`, `thePausedClassHolds`), `ProgressChapterTest` (every number has a source),
  `NeueSmokeTest` walk for a signed reversal.
- Laws: `OldDataTest` for the feed and messages; `ScreenReaderTest` and the cursor on every new control; 360 dp shots.

**X.4 The scheduler and the field.** `Parts`, `Competency`, `Allocation`, `Yield`, `TeachBack`, `GapBoard`,
`RegionalView`, `seminar-read` and G11, `PlanAdmit` and the planner, `opponent-read`,
`matchup-study`, `effects` under its budget, the re-check per cycle (D6), two keepers on outside drafts.
- Tests: every test of §7.7 and §16; `GapBoardTest`; `RegionalViewTest`; `SwarmRecheckTest`; `PlanAdmitTest`
  (`aPlannerCannotStartAGateAnExamOrEffects`, `anUnknownTargetIsRefused`, `aPlannerNeverTakesMoreThanAThird`),
  `EffectsBudgetTest`, `TwoKeepersTest` (`aSplitIsAHold`).

**X.5 Measurement.** `GateLedger`, the weekly exam, three-way drafting.
- Tests: `GateLedgerTest` (`aQuestionWithAVerdictIsNeverDeclaredAgain`, Holm over the week),
  `SealedExamTest` (`theScoreChoosesNoWork`, never with a study), `ThreeWayTest` (writers never see each other; labels
  shuffled).

**X.6 The league** as a unit kind, after the field's effects are written.

## 19. Open questions for kai

Answered on 2026-12-03 and folded in: the re-check (D6), same-model judging (D7), the budget (D8), the split of effort
(D9, §7).

Still open. Each ships as proposed unless kai changes it; each is a setting he can change later, except the classes of §5.6:
1. **P2.** The classes that still wait for you (§5.6), above all H1: a draft that contradicts your own quoted words with
   no check to settle it.
2. **Two advisors on outside-sourced drafts**, both needing to say Keep. Proposed: yes.
3. **P3.** The calibration bar (85 %), and five spot checks each time you open the journal.
4. **P4.** The field's effects: 60 cards a day, the whole field as the total, one ask at the start.
5. **P5.** The warning line's default: $150 a day proposed. It is a guess, not a measurement; the first week's real
   spend should replace it.
6. **P6.** The teach-back as the measure of "followable" (§7.4): a fresh session with only the guide, on engine-made
   practice positions, never the exam's. And whether you want the same positions offered to you as drills, the only
   direct reading of whether *you* can play from the guide.
7. **Should other desks see the journal** as read-only history, or is the phone enough?
