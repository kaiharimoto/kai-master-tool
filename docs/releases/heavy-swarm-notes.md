# Release notes — Heavy Swarm (Phase X), for the coordinator to merge with the seminar's

From `claude/heavy-swarm`. The design is `docs/phases/X.md`; where the build differs from it, the spec says so under "As
built". **Heavy Swarm is off by default, and while it is off no campaign runs.** It runs on the desk only; the phone supervises it.
A few things change for everyone, switch on or off:
- An exam sitting stops if its connection or model changes partway through.
- The reader's guide tool refuses to write over a guide book it cannot read.
- A crew task's failure words begin with what went wrong ("The connection refused its key: …").
- Restoring a backup can bring Heavy Swarm's records back into its folder. It never turns the switch on: the switch, keep
  awake and start at login stay as this device has them.

## How to turn it on

Settings › Ai › **Heavy Swarm** (desktop only). The switch is this computer's alone and yours alone: Ai never sets it, and it
never syncs. While it is off, nothing of Heavy Swarm is built, nothing is written under `ai/swarm/`, and the phone is shown
nothing of it.

With it on, Settings › Ai offers:
- **Study a line**: one unit on the open deck, started by hand.
- **Campaigns**: start one on the open deck from its start card, then pause, go on or stop it.
- **Keep the computer awake** and **Start when you log in**: both this computer's own switches.
- **The advisor's journal**: every decision, with why.

## New

- **The advisor's Keep.** A Heavy Swarm unit is an agent working on the deck's playbook. What it writes is a *draft*, kept
  beside the playbook and never in it. Your table, the search, Teach Ai and your other devices never see a draft. When the
  unit ends, the app's own gates check the draft:
  - numbers with no proof;
  - a check or "verified" it typed itself;
  - anything held out for the exam;
  - an entry too thin to play from;
  - anything that drops a source or a proof;
  - an edit of your own words;
  - an entry that changed meanwhile;
  - anything outside the deck;
  - instruction-shaped text in something read from outside;
  - a line whose engine run did not pass;
  - a seminar quote that is not what you said.

  A gate's refusal is final. What passes goes to **the advisor**, a second model on another provider when you have one. It
  answers keep, undo or hold, with its reasons, in one fixed-shape answer; anything else is a hold. A kept line is checked
  again on the playbook as stored, so "kept" and "checked" stay two facts.

- **The journal.** Every decision is one line, kept on this desk and in its backups: kept, undone, held or refused, by whom,
  and why. At the desk, Undo takes back a Keep and Keep restores what was undone. The gates run again first, and your word
  never lifts one. When the advisor is the model that wrote the draft, the journal says "judged by the model that wrote it".
  An outside-sourced draft needs two advisors of different makers; if one of them fails, it is held for you.

- **Campaigns** (Settings › Ai › Heavy Swarm › Campaigns). A campaign studies a deck and its web until you stop it, through
  restarts, a provider running out, and the night.
  - **Lanes.** It keeps its lanes full of units: lines, how each field deck plays, the matchups, and your seminar first.
    The app also checks the playbook's lines as it goes.
  - **Providers.** When a connection runs out, the unit moves to the next one in your order, carrying what it saved.
  - **Back-pressure.** Writing waits while the advisor has 40 drafts to judge. Nothing is ever kept just because time passed.
  - **Spending.** A day's spend is shown against a line ($150 by default), with one notice a day past it. **The line only
    warns; nothing stops on it.** A call the app cannot price is named, never guessed.
  - **Effort follows a rating.** Each part of the deck and field gets a rating from what the app measured: kept entries,
    engine checks, and how the advisor's keeps held up. The weakest, most important parts get the work.
  - **Steering.** Your marks (priority, deeper, question, wrong, enough) move where the work goes and never change a rating.
    Wrong with words is kept as your own words in the playbook.
  - **The planner.** Once a cycle it proposes work; the app admits or refuses each item.
  - **Each cycle's end** writes two chapters into the deck's guide, by code alone:
    - **Winning the regional**, the guide's front page: readiness by part, what to read first, and what is still weak.
    - **Progress**: what was kept, undone, held and refused, what waits for you, the advisor's calibration, and spending.

    Every number in them names its source.
  - **The cycle's re-check.** Stale lines are run again by the app at each cycle's start. This is not a Sleep: it changes no
    words. A Sleep is still never scheduled.
  - **Your seminar comes first.** Its parts are read before anything else. What a unit learns from your seminar cites the
    moment and quotes your words, and a quote that is not what you said is refused.
  - **Gates.** When five new lines are kept, a gate is declared before it runs: "does the kept playbook make the search seat
    play better?" The declaration fixes the deals and the deck and playbook it asks about, and the series plays exactly those
    deals. Its verdict counts only for the deck and playbook it was declared on. The ledger is the deck's, so the same
    question of the same playbook is never asked again, by any campaign.
  - **Your exam sitting comes first.** While you sit a deck's exam by hand, the swarm keeps nothing in that deck's playbook and
    starts no new writing on it. A sitting stops if its connection changes partway, so no part of it runs on another model.

- **On your phone** (paired with the desk, Your desk › Heavy Swarm). Four tabs:
  - **Now**: state, lanes, today's spend against the line, Pause, Stop, and a provider order saved on the desk.
  - **Guide**: the drafts waiting, marked "Draft · not kept", and your steer marks.
  - **Decisions**: today's spot check first, then everything else, with Agree, Undo or Keep and your why.
  - **Held**: up to twenty decisions at once under one signature.

  Every decision is signed after you unlock, over what your phone showed; the desk checks it again before acting. A class of
  decisions you reverse twice in ten, or agree with less than 85 % of the time after ten spot checks, is held for you until
  you let the advisor decide it again.

- **Safety for your guide book.** Heavy Swarm does not write over a guide book it cannot read, whether the disk would not read
  it or it holds things a newer version wrote: the chapter waits and the diagnostic log says why. A chapter is written only when it changed. While a campaign runs
  on the desk, a phone or tablet does not write that deck's book. Exports (PDF, page, JSON) leave both of Heavy
  Swarm's chapters out.
- **One copy runs campaigns.** A second copy of Neue on the same computer runs none and says so in Settings. A campaign
  from another computer, or from a restored backup, waits paused until you press Go on.
- **Switching off stops everything.** Turning Heavy Swarm or Ai off ends every unit, lets the computer sleep and takes
  out the start at login.

## Built, switched off this release, coming in the next patch

- **Three drafts for what matters most**: three writers on one matchup, with the advisor picking one blind.
- **The weekly sealed exam**: a sitting a week, with two falls in a row flagged for you.

Both are in the app's code and switched off. While off, a campaign never uses them and nothing on screen mentions them.

## What is designed and not built yet

- Units for decisions, rulings, book chapters, Mapper runs, series, teach-backs and field effects. Their logic is in the
  app's core and tested, but a campaign does not start them yet.
- The regional view's match-win rows: your games and simulated series.
- The league (X.6).

`docs/phases/X.md` says why for each.

## Stored data

- **New fields with defaults**, this device's only and yours alone (`AiSettings.INTERNAL`): `AiPrefs.heavySwarm`,
  `AiPrefs.swarmKeepAwake`, `AiPrefs.swarmLoginStart`.
- **New folder** `ai/swarm/<campaign>/`, this desk's own and never synced. It holds the campaign, its log, the journal,
  gates, drafts and ratings. A backup carries the campaign, its log, the journal and its gates by name, and restores them;
  drafts and ratings never leave the desk.
- **The deck's guide book** gains two chapters written by code while a campaign runs (`swarm-regional`, `swarm-progress`).
  The desk is the book's only writer then.
- **The remote's feed** gains `swarm` (absent while Heavy Swarm is off), and the phone sends six new kinds of signed
  message. An older desk refuses them as a message it does not read. In practice it never offers them: an older desk sends
  no Heavy Swarm feed, so the phone shows nothing to sign.
- Every shape written is held in `OldDataTest`.

## Devices on different versions

- A phone on an older build sees nothing of Heavy Swarm. A desk on an older build refuses its messages in words.
- The journal, drafts and verdicts never sync, so another desk never decides anything from them.
