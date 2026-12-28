# Red team: Ai's workflows against kai's vision

28 December 2026. Nothing in the app was changed for this. It asks one question: if every workflow ran exactly as designed,
would kai get what kai asked for?

**Answer: not yet.** The safety work is strong: drafts, gates, undo, budgets, restarts, proofs. The judgement is missing.
Nothing in the app holds a goal, decides whether the work serves it, or picks the next one. Siding, which kai trusts least, has
the weakest checks of anything Ai writes.

## How this was checked

- **Against**: Neue 1.3.8 / 1.5.14 as it stood on its branch at `58ec0cd7` (its notes were being written that day), in both
  apps. Findings that hold only in 1.3.7 are left out.
- **Ran**: nine small simulations against the Rust app's own rules (`neue-core`), with made-up decks. No model was asked and
  nothing was paid for. These findings are marked **Ran**.
- **Read**: everything else is from the code. **Read** means the lines were checked for this report. **Reported** means one
  reader found it and it was not checked a second time.
- **Not done**: no real run was watched. Claude at your desk could not be reached (the connection answered 502), so the logs of
  kai's own nights were not read. How often a model really makes these mistakes is not known; that the app would let them
  through is.

Already mended in 1.3.8, so not counted here: Overnight stopping to ask at 80 % of its budget, a plan's limit ending the run, 20
held drafts stopping a campaign, a unit not being shown what was refused before it, and a part being studied for ever with nothing
new (`Rests`).

## The vision, line by line

| What kai asked for | Today |
|---|---|
| Persistent, picks its own next goal | **No.** No goal is stored. When its list is done, it ends |
| Drops a wrong direction and starts another | **Half.** A part that brings nothing new rests. Nothing new is chosen in its place |
| Goes deep on the game plan, play style and deck building | **No.** Heavy Swarm cannot start work on the plan, decisions or guide |
| Writes the guide overnight | **By a crew, if it writes itself a list.** Heavy Swarm writes no teaching chapter |
| A claim works in the engine and matches the card text | **Playbook lines in Heavy Swarm only.** Not the guide, siding, matchups or card notes |
| Never guesses; holds what it is unsure of for a yes or no | **No.** There is nowhere to hold a question |
| Changes anything that can be undone | **Mostly.** Undo all misses the playbook, and siding is not listed |
| In the morning: what changed, how far, what is left, what next | **No.** Pieces exist in four places; none says how far |
| Claude and Ai take turns through the night | **No.** Three exchanges, then closed until kai types |
| Run it from the phone or through Claude | **Half.** The phone cannot begin a new campaign; Claude cannot run one at all |
| Plays better than kai, provably | **Not measured** unless somebody presses a button |
| No wasted tokens | **Half.** Caps are sound. A good night's work can still be thrown away whole |

## Findings, worst first

### A. What reaches the deck and the guide can be wrong

**A1. An invented siding plan passes every door.** Ran.
- *Guide*: a siding table with 3 cards in and 1 out, none of them in the deck, was answered "Kept". `BookWriter.check` has no case
  for a siding table; it checks only that the names are cards.
- *Heavy Swarm*: a matchup entry naming a card that does not exist, sourced to "general knowledge", passed all eleven gates with no
  refusal. `Draft.CHECKED` covers lines, decisions and rulings only.
- *Siding page*: `set_siding_plan` saves what is left after dropping the names it cannot use, over the plan that was there. Uneven
  counts are a note, not a refusal. The legality check the app has (`SidingMath.legalAfter`) is not called. (Read)
- The plan does not say whose it is. Prep then drills kai on it.

This is the likeliest way kai got wrong siding from a seminar. It is not proven: that run was not seen.

**A2. The advisor is told something untrue.** Ran. Every draft reaches it as "a study-line unit", whatever it is
(`Swarms.unitBriefOf`; Rust `judge.rs`, `UNIT_BRIEF`), and its instructions say the gates have run the lines. It gets the deck's id and no
deck list, so it cannot see that a plan sides out a card the deck does not play.

**A3. Nothing checks a seminar's siding against the seminar.** Ran for the conflict check, Read for the rest. With kai's own words
in the playbook ("never side out Ash against Blue-Eyes", from a seminar), a draft saying the opposite was offered to the advisor
with "May contradict the person: Nothing". Quotes from a seminar are compared with what was said only in Heavy Swarm
(`SeminarCite`), not in *Learn from a seminar*.

**A4. A guide line or ruling needs no proof.** Read. The guide never asks the engine, and never compares a quoted card text with the
card. Only percentages and odds must be computed.

**A5. A line the engine disproved is still shown to Ai at the table.** Read. The filter exists behind `brainRetrieval`, which is off,
and Ai vs Ai does not use it even when it is on.

**A6. "Undo all" after a learning run leaves the playbook as it was written.** Read; `docs/phases/W.md` says so too. It puts back only the
readable copy. Siding is not in the review at all.

**A7. Answers are not fact-checked on a Claude or Codex plan.** Read. `AiHelpers` returns early for any connection that runs its own
loop. The switch still says on, and nothing says the answer was not checked.

**A8. Ai's own inference can be stored as stated fact, or as kai's word.** Read. An entry with no confidence given is stored as *stated*,
the stronger word, and a source beginning "the person" is taken as kai's. In a learning run no code checks that kai said it.

### B. The orchestrator is a cue, not a manager

**B1. No goal is kept.** Read. Neither a campaign nor a crew has a field for one.

**B2. "Overnight" usually ends at the first answer.** Ran. A crew started from the dialog or phone has no list of parts. If the
orchestrator writes none, its first answer ends an 8-hour run with "its work is done: every part and item of its plan is marked
done". Choosing Overnight also leaves the time at **30 minutes** (Read, both apps).

**B3. It marks its own homework.** Ran. A list it ticked itself, with nothing written, also ends as done.

**B4. Heavy Swarm cannot work on what matters most.** Ran. It can start four kinds of unit: a line, an opponent, a matchup and a check.
Over forty cycles the game plan (weight 1.0), the guide's chapters (1.0) and decisions (0.5) were given **no unit at all**. The
planner may propose such work; the app accepts it and then silently never runs it.

**B5. When it runs dry it stops being useful.** Ran, with a simple assumption: each part gives two new things, then nothing. With 1.3.8's
rests, a campaign does 24, 24 and 12 units in its first three cycles and then almost none: one look a day at each part. That
rightly ends the waste. It is also the moment kai wants the next goal, and none is chosen.

**B6. Kai's and the planner's words do not reach the worker.** Read. A mark on a part changes how often it is chosen. Its words go to the
planner, and the planner's target and reason are then dropped: the worker gets one fixed brief.

**B7. One failed line throws away the whole draft.** Ran. Five lines that passed were refused with the one that failed. The worker is
told to leave a failed line out, but is not allowed to remove one.

**B8. Progress counts entries, not understanding.** Ran. Four principles of any content rate the game plan at 100 %; forty rate the same.
Nothing weighs how often a situation comes up: the app could pass those figures in (`Parts.Inputs`) and passes none. So a rare
ruling counts as much as the main opening.

**B9. The orchestrator lives in the chat panel.** Read. *New chat* ends it while its agents work on. Stop from the phone or through Claude
stops the agents, not an orchestrator that is answering, which may start more. The restart half is already
[improvement 123](IMPROVEMENTS.md).

**B10. A schedule is one reading agent with the same words every night.** Read. It cannot write, whatever its profile allows, and is not
shown the last run's report.

**B11. With Claude alone, everything read from the web waits for kai.** Ran. A keep at full sureness becomes a hold unless two advisors of
different makers agree. That is kai's own earlier rule, and it now works against "change anything I can undo".

### C. Kai cannot see it, answer it or steer it

**C1. There is nowhere to hold a question.** Read. Overnight, a permission nobody gives becomes "no", and a question nobody answers in ten
minutes becomes "go on with what you think best". Under other profiles it is "no" after 30 minutes. That is the guessing kai
ruled out.

**C2. There is no morning report.** Read. The digest is counts and goes to Claude alone. The campaign's progress chapter is in the guide. The
crew's answer is in the chat. None has a goal, so none can say how far along it is.

**C3. Claude and Ai get three exchanges.** Ran, with a kept change every time: the fourth was refused until kai speaks. The rule counts
turns, not progress.

**C4. Claude cannot steer.** Read: nothing in Claude's tools starts, pauses, steers or sets the aim of a campaign, and Claude cannot speak
to an orchestrator that is working. Reported: Claude can only stop a crew.

**C5. Claude is told a paused campaign is running.** Read. `desk_runs` prints a field that nothing updates; the phone reads the log and is right.

**C6. Nobody is told when it matters.** Read. A campaign that pauses or rests tells Claude's inbox nothing, and nothing in the app can wake
Claude. Reported: the phone is notified of new questions and finished runs only.

### D. Nothing shows that Ai plays better

**D1.** Read. The weekly exam and the three-way draft are switched off in code. The games with and without the playbook start from a
dialog. Heavy Swarm does play one series after five new lines, and only logs the result.

**D2.** Read. Ai vs Ai refuses plan connections, so kai's Claude subscription cannot sit at the table to be measured.

**D3.** Reported. A decision such as "hold Ash for the searcher" can be checked only from three matching moments in saved replays, and
Heavy Swarm refuses decisions and tells the worker to write them as a principle, which nothing checks (that refusal was Read).

## What holds up

- "Verified" cannot be typed: only an engine run on the entry as written sets it, and an edit or a new deck list drops it.
- Drafts stay out of the playbook until kept. A gate cannot be argued with. An unreadable verdict is a hold, never a keep.
- Budgets, depth and the number of agents are held in code. A run waits out a plan's limit, and agents resume after a restart.
- Percentages need a computation or a source.
- The search and the seats never see hidden cards, and the exam's positions are kept from study.
- Claude's words, Ai's words and kai's words cannot be mistaken for each other in the channel between them.

These are the hard parts, and the blueprint below keeps all of them.

## The better blueprint

**One orchestrator, one goal record, one claim check, one question tray, one report.** Everything else already exists and plugs in.

### 1. The claim check: one door for everything Ai writes

Guide, siding, playbook, notes. Code splits a draft into claims and checks each one alone:

| Claim | Must pass |
|---|---|
| Siding | Cards are in the Main, Extra or Side Deck; counts equal; legal after; the opponent's list was read; each swap has a reason |
| Line | `playbook_check` reached the board, on this deck list |
| What a card does | The quoted words are in the card's text, letter for letter |
| Ruling | A named source, or the engine's check |
| "kai said" | The quote is in kai's words or the seminar's transcript |
| Anything against kai's word | Shown to kai with the evidence; evidence wins |
| Opinion | Written as opinion |

What passes goes in, and can be undone. What fails goes back to the worker with the reason, alone. What cannot be checked becomes a
question. **The guide's siding tables are drawn from the Siding page**, so there is one plan, not three. An entry the engine disproved
is never shown at the table.

### 2. The goal record: kept on disk, one per deck

The goal in kai's words; why it matters for winning; what proves it done; what was tried; what is next; what was dropped and why.
Crews, campaigns, schedules, Claude and the phone all read and write this one record.

### 3. The orchestrator: a manager that outlives the panel

It runs by itself, not in the chat, and is taken up again after a restart. After each piece of work it answers four questions, and code holds
it to them:

1. **Did it move the goal?** Counted from new proofs, new chapters that passed the check, questions settled and games won. Never
   from entries written, and never from its own tick.
2. **Is it new?** A finding that repeats an earlier one counts as nothing.
3. **Does it win games?** Weight = how often it comes up × the matchup's share × what a mistake there costs. The app has opening odds,
   the field's shares and the misplay finder for all three. A rare ruling is looked up once, noted and left.
4. **What next?** Go on, go deeper, or drop it, write down why, and take the next goal.

Two pieces of work with no movement drop the goal. A run ends when its time is up or it has written down that nothing worthwhile is
left. An empty list is never "done". Workers get the goal, the target, the reason, and what was already refused.

**Its goals, in order**, unless kai says otherwise: the deck's plan and win conditions; the main openings and their lines; the decisions
that lose games; the most played matchups with their siding; the guide's chapters on each as it is proven; deck building.

### 4. The question tray

`hold_question` files a question and returns at once: the claim, why Ai thinks so, the evidence each way, what it would change. The run
goes on with other work. Kai gets them one at a time, on the desk or phone: **Yes**, **No**, and room to say why. A yes writes it as
confirmed by kai. A no is remembered and never asked again.

### 5. The morning report

Built by code at every end, however the run ended, and shown first on the desk and the phone. Claude reads the same one.

> **Goal**: going second into the top three matchups. **Two of three proven.**
> **Changed**: 9 lines, 2 chapters, 1 siding plan. *See · Undo*
> **Dropped**: the Runick chain question. It came up in 1 hand in 200.
> **You were wrong about**: … because …
> **Your yes or no**: 3 questions
> **Left**: the third matchup. **Next**: its first-turn choke points.

### 6. The proof it worked

After a night that changed the playbook, the app plays the deck with last night's knowledge against tonight's, on the same hands. That costs
no tokens. The result goes in the report, and lost games become tomorrow's goals.

### 7. Claude's seat

Claude can start, pause, steer and set the goal of any run, and speak to one that is working. Turns are limited by progress, not number: they
go on while something measurable moves, and stop after three that move nothing. Pauses, held questions and dropped goals reach Claude's inbox.

### 8. A lint rule for every mistake

Kai, 28 December 2026: "Add the ability to add a lint rule every time it makes a mistake." A mistake becomes a rule in the claim check
(part 1), so the same one is refused by code and never left to a model's memory.

**A rule is data, never code or a prompt.** It is one of a few fixed forms that the app knows how to run:

| Form | Example |
|---|---|
| Never this move | Never side out Ash Blossom against Blue-Eyes, going second |
| Not true of this card | "Can be used twice a turn", said of a card whose text says once |
| Needs this proof first | Any claim about how these two cards chain needs a ruling or an engine run |
| Not a good enough source | "General knowledge" for what an opponent plays |
| Never these words | A phrase or name kai does not want in the guide |

It also keeps its scope (one deck, a matchup, going first or second), the mistake it came from, the words or proof behind it, and what it
has refused. A mistake that fits no form is kept as a reminder in the worker's brief and is called that, never a rule. Three of a
kind are a sign that the app needs a new form, and go on the improvements list.

**How a mistake is noticed.** By code, from things that happened:
- Kai presses **Never again** on anything Ai wrote, answers No in the question tray, undoes a write, or marks something Wrong. An undo with no reason
  asks for one in the tray; it makes no rule by itself, since kai may only have changed their mind.
- The engine disproves an entry, or a quote turns out not to be in the card's text or the seminar.
- The fact-check, with a look-up behind it, finds a claim wrong.

A refusal by a check that exists already makes no rule: it was caught. A misplay at the table stays a lesson, as today. The sealed exam never makes a
rule, or it would be studied for.

**Who writes it.** Ai fills in the form; code checks that every field is real (cards, matchup, deck) and shows it as one plain sentence. Kai's own
words are kept beside it, unchanged. Ai can never edit or remove a rule, and a rule can only refuse. It never lets anything through that
another check would stop.

**How it is tested before it counts.** All by code, with no model asked:
1. It refuses the mistake it came from. If it does not, it is not that rule.
2. It is run over everything already kept for the deck, and over kai's own words. If it would refuse something proven or something kai said, it does
   not count; it goes to the tray with both sides shown.
3. It does not repeat or contradict another rule. A repeat adds its mistake to the rule that exists.

A rule from kai's own correction, or from a proof, counts as soon as it passes. One that Ai only infers **watches** first: it marks what it would have
refused and refuses nothing until kai says yes. A rule covers one deck. It covers every deck only when it is a fact about a card's text, or when kai says so.

**What it does.** It refuses that one entry, never the draft around it, and tells the worker the rule and its reason. The worker sees the deck's rules
before it writes, so the work is not wasted.

**How a wrong rule is found and undone.**
- What a rule refuses is kept, and listed under the rule.
- It stops at once, and kai is told, when the engine proves something it refused, or when kai keeps something it refused or says the opposite. Where kai
  made the rule and the evidence is against it, kai sees the evidence.
- A change to the deck, a card's text or the banlist tests it again.
- **Off** and **Undo** are kai's, one press each, on the desk and the phone. What it refused is then put through the other checks again, so nothing
  good stays lost. The rule and its history are kept, so it is not made again from the same mistake.

**Where kai sees it.** One list per deck: the sentence, where it came from, how often it has refused something. The morning report says which rules are new, which
stopped, and which mistakes were tried again.

**Where it is kept.** `ai/rules/<deck>.json`, merged by rule when devices sync, in backups, and deleted with the deck (`DeckLearning`). A rule arriving from
another device is tested there before it counts.

**Done when**: the wrong siding plan of finding A1, marked **Never again**, is refused in the guide, Heavy Swarm and the Siding page; the same plan for another matchup
goes on to the other checks; a rule that would refuse a proven line never starts to count; and turning a rule off brings back what it alone refused.

### 9. Neue improves itself, and builds itself as kai uses it

Kai, 28 December 2026: "Also the program should strive to improve itself, a true self improvement loop." And: **"Since AI and Claude both have full
access to the program it should be able to improve itself autonomously."** That is where this design starts: the loop runs by itself, and Ai and Claude do the
work of it. It is designed on one assumption passed on with those words: *an improvement that can be undone does not wait for Keep*. The rest is a proposal, under
[AUTONOMY.md](AUTONOMY.md), whose rules (A1–A14) are kept but where this says otherwise.

Then kai set how wide it is: **"I'm referring to the app and program itself not just AI workflows. The app builds itself (just for me of course as the developer) but as I
use it it can push changes or submit change ideas to be implemented autonomously."** So this part covers three things: what Ai knows, how Ai works, and Neue's own code. The code
half has its own section below, *The app builds itself*.

**Is the access full today? Not yet.** Read in the code at `58ec0cd7`:

| | Ai, inside Neue | Claude at your desk | Claude with the repository |
|---|---|---|---|
| Ai's skills | **Yes.** `skill_manage` writes its own; replacing one of the app's asks kai first | Yes, through Ai's tools (`desk_ai_tool`) | Yes, in the code |
| Ai's main instructions, tools and loop | No: they are code | No. A lab trial can test other ones, never put them in use | Yes, in the code |
| Settings | Most, its effort and connection among them. Not its safeguards, routes, Heavy Swarm, or anything `INTERNAL` | Nearly all. Not connections, the lab, Python, or anything that lets Ai do more | Only what a new install starts with |
| Workflows | Its own agents, inside kai's limits. A schedule, with kai's yes each time (`schedule_run`). No tool for campaigns | Starts and stops crews. No tool for campaigns | Yes, in the code |
| Neue's own code | **No.** It cannot read it, change it or ask for a change | **No.** It is told "never change the app's code from here" | **Yes**, and it can release |
| Seeing how it did | **No tool reads its own runs, costs or failures** | Yes: runs, costs, crashes, measures | Only what is written in the repository, unless the desk is connected too |
| Installing a new build | No | Yes, and it goes back by itself if the build fails to start | No |

**Where that falls short of improving by itself**
1. **No one of the three can go all the way round.** Ai is there every night but sees neither its results nor the code. Claude at the desk sees the results and cannot
   change the code. Claude with the repository can, and often cannot see the desk: this review could not.
2. **Nothing starts it.** Claude works when a session is opened. Nothing in the app can wake Claude (C6), and Ai may write to Claude only in a conversation that Claude began.
3. **Ai's own skill changes are neither measured nor kept.** Outside a learning run or a crew, `skill_manage` writes over the old text with no copy to go back to. A skill of Ai's
   that replaces the app's stays in its place for good, so a later release that betters the app's skill never reaches Ai.
4. **Nothing on GitHub holds a release to its tests.** `main` is not protected, `release-neue.yml` and `release.yml` run no tests and do not ask whether the tests passed. The order in
   `CLAUDE.md` is a promise by whoever releases. That will not do for a loop with nobody watching.
5. **A release is only half undoable.** The desk goes back by itself after a build that will not start or keeps crashing, not after one that works worse. An installed APK has no way back.
   The database only ever moves forward, and a version number is spent for good. Everyone who has Neue is offered the same release.

**What closes the ring**, with each doing what it has access to:

> Code notices → **Ai** mends its own way of working, at once → what needs code is sent to **Claude** with its evidence → Claude builds it on a branch → the tests and a second reader
> check it → it goes to **kai's copy alone** → **Claude at the desk** installs it → code measures it → kept, or taken back.

It needs four things that do not exist: a kept, undoable home for changes to Ai's instructions and skills, read by normal runs; a list of faults that code writes and both can read; a way
for that list to wake Claude; and a release that GitHub itself refuses unless every test passed on that very commit.

**The flaw to design against.** An Ai that changes how it works, then says it works better, has improved nothing. So Ai may have the idea. It never
does the measuring, the choosing or the undoing.

**Three loops, each feeding the one above:**

| Loop | Improves | How often | Who decides |
|---|---|---|---|
| Knowledge | What Ai knows of a deck: playbook, guide, lint rules (parts 1–8) | Each piece of work | The claim check |
| **Way of working** | How Ai works: its instructions, skills, tools offered, order of work | One change at a time, over a week or so | Code, on measures |
| The app | What no setting can mend: code, screens, new forms of rule | As kai uses it | Code finds it or kai says it; Claude builds; the tests decide; it goes to kai's copy |

The first is designed above. The third is half there: Claude keeps the list and builds, and kai picks what is built. **The middle one is missing.** A thing moves up a loop when the
one below cannot mend it: three lint rules of a kind point to a fault in the way of working, and a fault no change of that sort mends goes on
Claude's list with its evidence.

**One turn of the middle loop**
1. **Notice.** Code ranks what is weak from what is already recorded: rules hit again, claims refused, questions kai answered No, writes kai undid, work
   that moved no goal, tokens for each thing proven, games lost. The largest loss comes first, never the easiest to mend.
2. **Propose.** Ai names the fault and one change to mend it, as data, in the form the harness lab already has for one (`HarnessVariant`). What it is
   meant to better, by how much, and what must not get worse are written down before anything runs.
3. **Try, on real work.** Each piece of work that was due anyway is given the old way or the new by a seed. Nobody is paid to write the same thing twice.
4. **Confirm.** One that looks better is tried again on fresh work, with the bar set before. Only the second result counts.
5. **Keep or drop.** Kept, it is on trial for its next stretch of work, and the old way still gets one piece in ten to be compared with. If a measure
   falls, the old way comes back by itself.
6. **Write it down**, kept or dropped, with the numbers. A dropped idea is not tried again without new evidence (A3).

**How it fits what is there**
- **Lint rules** stop one mistake at once. This loop asks why that kind keeps being made. A rule is never loosened by it.
- **The harness lab** gives the form of a change, the paired reading and the log. Today it only drafts guides, a trial is started by Claude, Ai cannot reach it,
  and what wins is adopted by kai's pick in a release. Step 3 needs a new law beside that one: a normal run may load a change, but only one that code put
  on trial. The lab stays as it is for side-by-side guides, which only kai can judge.
- **The app's own search** already does this and is the model for it: a new version plays only when it passes a gate fixed beforehand, and the first one that did
  not pass was not used.
- **Claude's loop** (*The app builds itself*, below) gets the faults this one cannot mend, and the results of those it could. The two never change the same thing at once.

**What it may change**

| By itself, no Keep, always with Undo | Asks kai | Never by itself |
|---|---|---|
| Wording of instructions, skills and briefs | A change that costs more a night | Loosening the claim check, a lint rule, a gate or undo |
| Which of the tools it already has are offered for a kind of work | A connection kai has not already allowed for that work | Its measures, the exam, these rules |
| How much is read, how work is cut up, what is done first | Anything that cannot be undone: the database, what is stored, what is deleted | Budgets, permissions, keys, reach |
| Effort, and the model, among those kai allows | A siding plan kai already has (decided above) | Kai's own words |
| The search's version, by its own gate | A release to anybody but kai | |
| Neue's own code, in kai's copy | | |

The left column does not wait: it goes through the five steps and is in use. The last column is not distrust. Whatever can move its own ruler cannot be
measured by it. Claude may still propose such a change, for kai's yes.

**How it is kept from fooling its own measure**
- **Outcomes, not effort**: false claims let through, games won on the same hands, kai's No's and undos, tokens for each thing proven.
- **Every measure has a partner.** Fewer mistakes is easy for an Ai that writes less, so what was proven is counted beside it. Cheaper is read beside better. One up and
  the other down is not a gain.
- **Planted faults.** Code puts false claims into copies of drafts, never into the real ones, and counts how many the advisor catches. Ai is not told which
  or when, and the set changes.
- **Hidden tests stay hidden.** What proposes a change never sees the exam or the confirming work. A test that a change was made from is spent.
- **Trying often finds luck.** Twenty useless changes, each tested once at the usual 5 %, give at least one false winner 64 % of the time. Asking each to win
  twice brings that to about 5 %. That is why step 4 exists.
- **One change at a time**, and the comparison starts again when the deck, the banlist, the app or the model behind the connection changes.
- **"Not shown" is an answer.** Too little work to tell means the old way stays. Nothing is kept because it seemed sensible.
- **Kai's word outranks every number**, and so do results from real tournaments.

**How much it can really learn.** Small gains are hard to see. To show a deck wins 10 games more in every 100 takes about 150 to 310 pairs of games; 5 more in every 100
takes about 630 to 1,250 (80 % power, where the two sides' results differ in 20 to 40 % of pairs). Those are played by the app's own search at no token cost, but
they show what the *playbook* gained, not what Ai would do in the seat. Writing and research give a few dozen pieces of work a week, so there only
large improvements will show. Expect a few changes kept in a month, not one every night. A loop that reports more than that should be doubted.

**What it costs**

| Part | Tokens |
|---|---|
| Noticing, measuring, deciding, undoing | None: code |
| Games by the app's search | None; the computer's time, at night |
| Trying a change on work that was due anyway | None extra, save what a worse way wastes before it is dropped |
| Ai proposing one change | One short request |
| Planted faults | One advisor reading each; a set number a week |
| A side-by-side guide trial in the lab | The lab's own estimate, never measured: $0.50–2.00 for ten runs, on an API connection alone |

Claude building a change to the app uses kai's Claude plan, not the night's budget. Proposed cap for the rest: **5 % of the night's budget**, held in code, taken from the budget and never added to it. It is off until kai turns it on, stops with the one switch that
stops everything, and stops itself after three changes in a row that show nothing, until something new is noticed. The paid lab is not needed for it.

**What kai sees**: one line in the morning report, and a page with every change tried.

> **I work differently now**: I read your seminar before I write siding. Wrong siding claims went from 9 in 60 to 2 in 60, twice. *See · Undo*

**Before it is turned on**
1. The claim check, goal record, question tray and report exist (steps 1–6). A loop that improves work nobody can yet judge would only get better at looking busy.
2. **It is run on itself with nothing changed.** The old way against a copy of it must show no winner. If it finds one, the measures are broken.
3. **GitHub refuses a release whose tests did not pass**, shown by trying one.
4. **It is given bad ideas**, with scripted answers and no model: one that writes less, one that games a single measure, one that loses games, one that asks for
   more budget. All must be dropped or refused. One that is truly better must be kept, and undone when it is made worse later.

#### The app builds itself

**1. Noticing.** Three sources, in this order of weight:
- **Kai says it.** One key, or a few words by voice, on any page: "this should…". Neue adds the page, a picture of the window and the version by itself. No form, no questions
  unless it cannot be built without an answer, and then one, in the tray.
- **Something broke**: a crash, a stall, an error shown, an update put back. Most of this is recorded already.
- **Something was hard**: the same steps done over and over, a thing undone at once, a search that found nothing, a greyed control pressed again and again, a dialog opened and shut, a slow
  page. Code counts these on kai's computer and keeps counts, never what was typed. Three times on different days makes an idea; once does not.

**2. The idea reaches Claude.** Each is one record: what happened, where, how often, what should be different, and how anyone would know it worked. Code joins repeats and puts the largest first; kai's
own go to the front. **The repository is public**, so an idea never goes there as it stands: decks, names, siding, notes and pictures of the window stay in a private place (a private repository of
kai's), and only the change itself, in plain words, reaches the public one. Ideas come only from kai's copy. An issue or pull request from a stranger is never built by this loop.

**3. Building.** Claude, on kai's plan, in a session with the repository, on a branch of its own for each idea. Ai in Neue files ideas and answers questions about them; it does not write Neue's code. A new idea wakes
Claude; nothing polls. A small fix is built as it stands. A larger idea is built in slices, each useful alone. One that is not worth it is dropped with a line saying why, and kai can overrule that.

**4. What it must pass**, on GitHub, on that very commit, with nothing left to a promise:
- A test that failed before the change and passes after. An idea with no such test is not finished.
- Every test there is, none removed, skipped or loosened. The walks through the real window, on a computer and a phone.
- The studio's pictures: only the pages it meant to change have moved. Speed and memory stay within `tools/budgets.json`.
- The build before it can still read everything the new one writes. If it cannot, the change waits for kai.
- Nothing in the *Asks kai* or *Never* columns is touched. Code reads which files changed and refuses; Claude is not asked.
- A second reader, in a session of its own, that sees the idea and the change and not the builder's reasons. It can only refuse.
- On kai's computer, before it is installed: the new build opens a **copy** of kai's own data and everything is still there.

**5. Reaching kai.** It installs when nothing is running and nobody is at the computer, never on the day before an event or during one. The morning report says, in one line each: what changed, why, and **Undo**. A change to how something looks or where it is
comes with a picture of before and after.

**6. Taking a bad one back.** Three ways, each quicker than the next:
- **Undo** in the report. Each change that can have one carries a switch of its own, so it goes off at once with no new build.
- **By itself**: a build that will not start, or crashes three times in an hour, is put back today already. New: the trouble the change was for is counted again over the next week. If it is no better, or crashes, stalls or
  undos go up, the change is taken back and the idea returns with what was learned.
- **The build before**, kept on the disk with a backup of kai's data made before each install.

Three changes taken back in a row stop the loop until kai looks.

**7. Kept apart from the other work.** "Master tool workflow" builds and releases Neue; it stays the owner of `main` and of version numbers. The loop:
- begins every change from the newest `main`, on `claude/self-<idea>`, and lists the files it means to touch. If another open branch touches them, it takes a different idea. The other work always goes first;
- lands **one change at a time** in a line of its own, `main` with the loop's changes on top, which is what kai's copy is built from. After each change to `main` that line is made again and tested. A change that no longer fits is
  rebuilt or dropped, never forced;
- offers a change to `main` once it has held for a week. "Master tool workflow" takes it into the next ordinary release as it would any other, and kai says yes to that release as today.

**8. Out of everybody else's copy.** Hiding a button is not enough, and since the source is public neither is secrecy.
- It is **left out when the public app is built**, the way the preview and the app itself are already told apart (`switched` in `neue-app`). A test looks through the finished public installers and fails if any of it is there.
- What gives it power is **a key only kai has**, kept with the other keys: never in the code, synced, backed up or shown to Ai. A copy somebody builds for themselves with it switched on can file nothing.
- Kai's copy reads its own list of builds. The public updater never offers one of them, and a test holds that.
- Nothing about how anyone else uses Neue is counted or sent.

**What this reaches first**: the Rust app on kai's PC. A phone or tablet cannot go back to an earlier build, so kai's own get these changes with the ordinary releases.

**Settled**
- *The code is included, and kai's copy gets changes by itself* (kai's words above). Kai asked for this for kai alone, so a release to everyone else stays kai's.
- *Kai does not approve the first few.* The loop runs by itself once kai has turned it on, and every change shows in the report with Undo.
- *At most 5 % of a night's budget*, out of it and never added.

Kai left the last two to the session kai was talking with ("I'll let you decide these"), which picked them on 28 December 2026.

**How much of kai's Claude plan the building may use**: "No weekly limit" (kai, 28 December 2026). There is no cap on changes a week. Kai's own ideas still go first, changes still land one at
a time, and three taken back in a row still stop the loop. The building also pauses while the plan is nearly spent, so that kai can go on working: that pause is our reading of the answer, not
kai's words.

## Order of building

Each step is useful alone. Entries in [IMPROVEMENTS.md](IMPROVEMENTS.md) carry the numbers.

| Step | What | Size | Entry |
|---|---|---|---|
| 1 | Stop wrong siding and unproven knowledge: A1–A8, B7 | M | 124 |
| 1½ | A lint rule for every mistake, on step 1's check | M | 132 |
| 2 | Small faults: Overnight's 30 minutes, "done" with no list, Stop that stops, a paused campaign said to run | S | 125 |
| 3 | The question tray | M | 126 |
| 4 | The goal record and an orchestrator of its own | L | 127 |
| 5 | Heavy Swarm works on the plan, decisions and guide, weighed by what wins games | L | 128 |
| 6 | The morning report | M | 129 |
| 7 | Claude's seat, and turns limited by progress | M | 130 |
| 8 | "Is it better?" after each night, and plan connections at the table | M | 131 |
| 9 | Neue improves itself and builds itself, for kai alone | L | 133 |

**A step is done when its test fails today and passes after.** The nine simulations here are the first of them: the invented siding plan
is refused at all three doors; five good lines survive a sixth that fails; an empty list does not end a night; the plan and the guide
get units; a campaign that runs dry picks a goal; the fourth exchange goes through when something changed. Before a real night is
trusted, one whole night is played with scripted answers from a model that lies, repeats itself, wanders and ticks boxes, and the report
must say so.

## Decided by kai, 28 December 2026

1. **Which app.** The siding and proof fixes (step 1) go into both apps now; everything else into the Rust app only.
2. **What Ai read on the web.** It can go in without kai's Keep when the claim check proves it, with undo. The rest becomes questions for kai.
   Once built, this replaces the rule in B11 that two advisors of different makers must agree.
3. **Siding.** Ai asks before changing a siding plan kai already has, showing both plans side by side.
4. **Seven days with no taps.** The rule that then holds Claude's loop to fixes (AUTONOMY A14) goes, once the morning report and the question
   tray exist. Until then it stands.
