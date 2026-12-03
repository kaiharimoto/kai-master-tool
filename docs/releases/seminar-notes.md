# Release notes: Seminars

*To be merged with Heavy Swarm's into one file for the joint release (kai, 2026-12).* From `claude/seminar`, built on `main`
at c2ee923a (neue-v1.2.13 / v1.4.90). **On the desk; the APK gains nothing you can see but the start step being settled.**

## New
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

## Stored data
- **New, synced and backed up:** `ai/seminars/<deck>/<id>.json` (`docs/formats/SEMINAR.md`) and the `ai.seminar` preference
  (language, keep sound).
- **New, this device only, never synced or backed up:** `seminar-audio/<deck>/` (the sound, a working copy while recording, the
  duels' logs).
- Deleting a deck deletes its seminars, text and sound.
- No schema change. No change to the deck-file payload.

## Fixed along the way
- A seminar or its deck deleted while it was being written out is never written back.
