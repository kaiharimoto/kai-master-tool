# Release notes — neue-v1.2.14 (desktop) and v1.4.91 (APK)

*After neue-v1.2.13 / v1.4.90, on kai's word: Seminars and Heavy Swarm ship together.* Since `main` at c2ee923a. **Heavy
Swarm is off by default: until you turn it on it runs nothing and writes nothing of its own**, and the few changes it
needed that reach everyone are under *Changed for everyone*. Seminars are recorded on the desk, and the APK gains
Heavy Swarm's phone screens and the settled start step.

## New: seminars

- **Record a seminar** (Ctrl Shift ., the palette, Ai's panel, Settings › Assistant › Seminars), of a saved deck. It is for teaching Ai a deck
  the way you would teach a friend. Talk through your card choices in the builder, then play test hands on the Duel page.
  Everything you do and say is written down on one clock:
  - the pages you open;
  - every card added or taken out, and a card tried and taken straight back;
  - the cards you open and select, and your groups;
  - on the Duel page, each deal, your opening hand, every move in the duel log's own words and your notes. Nothing hidden from
    your seat is named, and never the duel's seed.

  A bar at the foot of every page shows `REC mm:ss` with Pause, Mark (Ctrl Shift B: "this matters") and Stop. While it records, the
  microphone is the seminar's: Ai's voice, talk mode and the duel's push-to-talk say so and wait. If no microphone can be
  opened, it says so at once and records what you do without your voice. If the app closes during a seminar, it is kept and
  recovered the next time the app opens. A seminar of a deck you delete, even one being recorded, goes with it.
- **Written out on your computer.** After Stop, Whisper writes what you said with each line's start and end. The speech model
  is the one Ai's voice uses: a start step offers it, and Settings has the language. It runs in the background on half the
  cores, gives way to push-to-talk between windows (a window in hand finishes first, a few seconds), and can be stopped and
  resumed. Your sound never leaves the computer, and a seminar deleted on another device takes its sound here with it.
- **Seminars** (Ai's panel › More, the palette, Settings): the ones you kept, each with its length and state.
  - **Read** opens the timeline as Ai reads it. Its duels open on the Duel page as replays that are not saved.
  - **Write out again** reads the sound afresh, with another model or language; stopped early, what it has not reached yet
    keeps the reading before.
  - **Delete sound** keeps the text. **Delete** removes it all.
- **Learn from a seminar** (Fine Tuning, or Teach Ai from it in the reader): Ai reads the seminar a part at a time. It writes
  the deck's guide and playbook as it goes, every entry citing its moment (`seminar:<id>@mm:ss`), and checks the lines you
  played with the engine. It ends with its report, and you Keep or Undo each change. What you said counts as your own words
  when a number is checked; what was done or noted at the table never does.
- **Ai finds what you said**: `seminar_search` and `seminar_read`, in any conversation about the deck. They are never offered
  when learning from the card text alone, or where your answers are held out (Shootout's judging, Sleep).

## New: Heavy Swarm

Your desk studies a deck for you, around the clock, with every change judged before it reaches the playbook and every
decision written down.

### How to turn it on

Settings › Ai › **Heavy Swarm** (desktop only). The switch is this computer's alone and yours alone: Ai never sets it, and it
never syncs. While it is off, nothing of Heavy Swarm runs, nothing is written under `ai/swarm/` (but a restored
backup that holds a campaign puts it back, paused), and the phone is shown nothing of it.

With it on, Settings › Ai offers:
- **Study a line**: one unit on the open deck, started by hand.
- **Campaigns**: start one on the open deck from its start card, then pause, go on or stop it.
- **Keep the computer awake** and **Start when you log in**: both this computer's own switches.
- **The advisor's journal**: every decision, with why.

### What it does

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

### Built, switched off this release, coming in the next patch

- **Three drafts for what matters most**: three writers on one matchup, with the advisor picking one blind.
- **The weekly sealed exam**: a sitting a week, with two falls in a row flagged for you.

Both are in the app's code and switched off. While off, a campaign never uses them and nothing on screen mentions them.

### Designed and not built yet

- Units for decisions, rulings, book chapters, Mapper runs, series, teach-backs and field effects. Their logic is in the
  app's core and tested, but a campaign does not start them yet.
- The regional view's match-win rows: your games and simulated series.
- The league (X.6).

`docs/phases/X.md` says why for each.

## Changed for everyone, Heavy Swarm on or off

- An exam sitting stops if its connection or model changes partway, so no part of it runs on another model.
- Ai's reader's guide never writes over a guide book it cannot read (one the disk would not read, or one a newer version
  wrote): it says why and leaves the book as it was.
- A crew task that fails because its connection refused its key, or stayed busy past its retries, now says so first: "The
  connection refused its key: …" or "The connection stayed busy: …".
- A backup that holds a Heavy Swarm campaign restores it on any desk, Heavy Swarm on or off; it waits paused.

## Reviewed before release

- **Seminars**, reviewed slice by slice and then as a whole:
  - Only your own speech is ever taken as your words. Nothing you did on screen, and no number on it or in a note, counts as
    proof for Ai.
  - A deck deleted while one of its seminars records takes the seminar with it, sound and all.
  - A save that fails keeps the working copy and says so; it is recovered the next time the app opens.
  - One sound is converted at a time, and Write out waits while it is prepared.
  - Sound left behind by a seminar that is gone is swept away. The one recording, and one with a working copy, are never
    touched.
  - Ai cannot turn the kept sound off: that setting is yours alone.
  - A seminar needs a saved deck, and the dialog says so.
  - The microphone opens once the window has settled, is tried twice, and says at once when it cannot.
- **Heavy Swarm**, reviewed slice by slice, then on its working path, then again as a whole by a reviewer who had not built it:
  - Turning Heavy Swarm off stops everything it started, a gate's series too. Nothing it started writes anything afterwards.
  - A Keep the app stopped partway lands when the app opens again: once, never twice, and only while nothing else is writing
    the playbook.
  - You cannot withdraw a Keep while it is landing. A hold that kept its undo can be undone from the desk.
  - Your "wrong" marks are always put before the advisor, as what a draft must not contradict.
  - Addresses Heavy Swarm read from outside reach the advisor by site only, marked as outside text.
  - A line whose check keeps failing waits half an hour before it is tried again, doubling up to half a day.
  - The journal is read off the window's thread. Keeping the computer awake and starting at login are asked of the system one
    at a time, in order. A paused campaign no longer keeps the computer awake, and turning the switch off takes out the start
    at login even if Heavy Swarm never ran.
  - A campaign whose file cannot be read holds its drafts for you, rather than refusing them for good.

## Fixed along the way

- A seminar or its deck deleted while it was being written out is never written back.

## Stored data

- **New, synced and backed up:** `ai/seminars/<deck>/<id>.json` (`docs/formats/SEMINAR.md`) and the `ai.seminar` preference
  (language, keep sound).
- **New, this device only, never synced or backed up:** `seminar-audio/<deck>/` (the sound, a working copy while recording, the
  duels' logs).
- Deleting a deck deletes its seminars, text and sound.
- No schema change. No change to the deck-file payload.

- **New fields with defaults**, this device's only and yours alone (`AiSettings.INTERNAL`): `AiPrefs.heavySwarm`,
  `AiPrefs.swarmKeepAwake`, `AiPrefs.swarmLoginStart`.
- **New folder** `ai/swarm/<campaign>/`, this desk's own and never synced. It holds the campaign, its log, the journal,
  gates, drafts and ratings. A backup carries the campaign, its log, the journal and its gates by name, and restores them;
  drafts and ratings never leave the desk.
- **The deck's guide book** gains two chapters written by code while a campaign runs (`swarm-regional`, `swarm-progress`).
  The desk is the book's only writer then.
- **The remote's feed** gains `swarm` (absent while Heavy Swarm is off), and the phone sends six new kinds of signed
  message, only to a desk whose feed carries `swarm`. An older desk is never sent one; if one reaches it anyway, it refuses
  it as "not a message the desk reads".
- Every shape written is held in `OldDataTest`.

## Devices on different versions

- A phone on an older build sees nothing of Heavy Swarm. A desk on an older build is never sent its messages, and refuses
  one in words if it comes.
- The journal, drafts and verdicts never sync, so another desk never decides anything from them.
- A seminar syncs as text; its sound stays on the computer that recorded it.
