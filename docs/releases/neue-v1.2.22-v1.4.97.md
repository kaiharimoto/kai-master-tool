# Release notes — neue-v1.2.22 / v1.4.97

*After neue-v1.2.21 / v1.4.96.* Four things: **the reader's guide as a textbook**, **your word on what the loop made, and
what each release measured**, **the harness lab** (off until you allow it), and **more of the windows that would not
rest**. The guide, the phone's Good and Not good, and the rest fixes reach the APK; the lab and the measures are the
desktop's alone.

## The reader's guide can argue, derive and show

kai, 2026-12-08: the guide is to read "like a scientific paper or a textbook". The plan is `docs/guide/TEXTBOOK.md`.

- **Charts** in ink: the chance to open a card or a role by copies run, how many of a role a hand holds, the chance by
  cards seen, worked out from the deck as it is with every value written; and bars or lines of the writer's own numbers,
  each checked. A chart of one card stops at three copies, or at its limit on the list in force.
- **Formulas and worked examples**: drawing without replacement set as a formula, and the app's own working step by step,
  with whole hands counted ("98,280 of 658,008"), ending on the result.
- **Simultaneous Equation Cannons, taught**: a table worked out from the deck's Extra Deck (for each total of cards in both
  hands and on the field, which Rank and which Fusion Level resolve and what the pair can then clear, and "No pair makes
  it." where none does), and one board walked through a step at a time. **Small World**: every route to each card the guide
  names, worked out from the main deck.
- **The argument**: strengths and weaknesses as claims (how it works, the evidence, what follows), and each card's choice
  with why that count and what one copy fewer or more changes, by the app's numbers.
- **The apparatus**: an abstract on a chapter's opener, what you should now be able to do (ticked in the reader), terms
  defined where first needed and gathered in a glossary, figures and tables numbered by chapter with captions, notes for
  sources, and references by number that stay right when chapters move. Each is a link in the PDF, on the web page and in
  the reader.
- **A prose pass**: Ai may reword a written chapter for how it reads; the app keeps the rewrite only when every number,
  card, reference, quote and block is as it was.
- **The review, a chapter at a time**: what a run changed in the guide is listed chapter by chapter, and Undo on one puts
  back that chapter alone.
- **Running heads read whole**: a long chapter title is cut at its first clause or whole words, never mid-phrase.
- **Ai plans an upgrade before it writes one**: for chapters written before these blocks, it lists what each would gain and
  shows the plan before writing.
- The reader lands below its sticky head when a link is followed, and the contents wrap.

**Needs these versions on every synced device.** A guide with any of the new kinds needs neue-v1.2.15 or later on the
desktop and v1.4.92 or later on a phone or tablet, on every device it syncs to: those are the first that keep a kind of
block they do not know. An older build would read the whole book as nothing.

## Your word on what the loop made, and what each release measured

- **Good or Not good, one tap.** Each change a crew made has Good and Not good beside Keep and Undo in the chat's crew
  review. So does each Heavy Swarm decision in the advisor's journal, and each review on your paired phone.
- **Your taps are yours alone.** Nothing of Ai's, no action and nothing of Claude's can make one. Claude at your desk reads
  them and never taps them.
- **Silence is an answer too.** With no tap for seven days, or none yet, Claude's daily digest says to hold the loop to
  fixes and measurement: no new directions.
- **Each release measured on your machine** (desktop). Claude can compare each version with the one before, from records it
  never writes: crashes per launch; Ai's failed runs, refusals and spend per run; each deck's exam beside its playbook's
  size; your games by deck version. Every number carries its count and range, and says "unmeasured" until there are enough.
- To count runs, Neue notes how long each version ran on this computer (desktop only).
- **Claude at your desk may set Keep Neue running** either way, on kai's word of 8 December; it says so in a note. It still
  cannot touch its own door, port, hostname, Only Claude, or turn itself on.

## The harness lab (desktop; off until you allow it)

- Changes to how Ai writes your reader's guide are tested side by side on your own DeepSeek connection before any becomes
  Ai's default: one change at a time, against the shipped way.
- Every trial writes a chapter your guide still needs, on a copy of your book. Your guide, notes, playbook and site are
  never written by a trial.
- You pick between two unlabelled versions (Settings › The harness lab). Your pick outranks every measure. The versions
  are also read blind by a model judge and by Claude at your desk.
- **Keep in my guide** puts a trial's chapter into your real guide through the same checks as Ai's own writing; Undo puts
  it back as it was, as long as you have not changed it since.
- **Spending is capped in code**: $2 a run, $10 a day, $20 in all. Only you change the caps, in Settings. Claude at your
  desk cannot raise them, and Ai cannot start, read or grade a trial.
- **Nothing runs or spends until you turn on Allow trials** (Settings › The harness lab). There is no Start button in the
  app: with Allow trials on, a trial is started by Claude at your desk.
- **Ai's writing style is part of its instructions** in every conversation, on every device: varied rhythm, no filler, no
  stock phrases. Short answers stay short.
- **The fact-check says when it ran out of steps** (a "?" on its line) and lists what it did not check.

## Quieter when nobody is looking

`docs/PERFORMANCE.md` §2. Measured on the build machines; your own PC's log is the proof.

- **Chessy's room rests while she dozes.** In her room her thoughts still ticked while she dozed, typing a line and
  drawing about two frames a second with nobody there. They now wait with her.
- **Chessy's takeover lets the window rest once it has played**, while Ai's question (Keep Chessy or Switch back) waits.
- **A new install's art download lets the window rest**: the download carries on, and the cards show what arrived as soon
  as you are back.
- **World's taskbar clock keeps time at rest** on one frame a minute.
- **Not in this release: the class archive.** A faster start on Windows was built and measured, and left out: it saved
  about 2.5 s on an ordinary start and cost about 16.5 s on the first start after every update and about 140 MB more on
  every run.
- The memory question of 1.2.20 (the app growing overnight) is still being read on kai's PC on 1.2.21; this release does
  not claim it fixed.

## Stored data

- **New preference** `lab` in Neue's settings (the lab's caps and Allow trials, off): this device only, never synced, not
  readable or settable by Ai, refused to Claude at your desk. Older builds ignore it.
- **New folder** `<data>/lab/` (trials, their drafts, spend): this device only; never synced, backed up or restored.
- **New file** `<data>/ai/feedback.jsonl`, a line a tap: synced (merged by id) and backed up with Ai's folder. Older builds
  never read or write it, and sync it as an ordinary file where the newer copy wins whole: until every synced device is on
  this version, taps made on two devices between syncs can lose the older file's lines.
- **New file** `<data>/operator/hours.json` (how long each version ran): desktop only, this device only.
- **Conversations**: a fact-check keeps whether it finished (`complete`, `checked`, both defaulting to true). Older builds
  ignore them.
- **Guides**: only the new block kinds in `guides/<deck>.book.json` (see the versions above).
- **Unchanged**: the SQLite schema (4), the deck-file payload, every existing sync rule.
- A paired phone on an older build shows no Good or Not good; an older desk refuses a phone's tap and records nothing.
