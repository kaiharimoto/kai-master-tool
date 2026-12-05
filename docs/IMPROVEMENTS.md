# Improvements — the running list

Claude keeps this list. Whenever Claude notices something in the app that could work better, it adds an entry here: while
building, while watching a run through Claude at your desk, or after reading a log. kai picks what gets built. Nothing
here ships until kai says so.

Claude at your desk's own instructions (`OperatorTools.INSTRUCTIONS`) ask for this on every connection, so the list
grows whenever Claude is working on kai's desk, not only while building.

**How an entry is written**
- **What happened**: what was seen, and where.
- **Change**: the change proposed.
- **Size**: S (an hour), M (a day), L (more).
- **Release**: whether it needs one. Any change to `app/` does, on its track.

Entries move to **Done** with the release that shipped them. An entry that turns out wrong is struck through with a
word on why, never deleted.

## Open

### 1. A crew keeps going until its work is done, not until the orchestrator says so
- **What happened** (2026-12-04 overnight run, crew `5ff4ccb0`): the orchestrator wrote all 11 chapters, graded its own
  work 7.5/10 and answered. That ended the run after 37 minutes of an 8-hour budget.
  - `CrewEngine.rootDone` ends a run when the root's answer is done and no task works, by design (O.2a).
  - An overnight brief has nothing to hold it to.
- **Change**: a run profile may carry a checklist of parts (from the brief, or the start dialog). While budget remains
  and a part is not marked done, the engine cues the root again ("Part N is not done: carry on"). It stops after K cues
  that changed nothing, so it never loops for ever. Show the parts in the crew's panel.
- **Size**: M. **Release**: yes, desktop and APK.

### 2. Claude at your desk can choose a connection's model (not its address)
- **What happened** (2026-12-04): kai asked for Fable as the overnight orchestrator. The orchestrator is the panel's
  connection, and its model is `ai.connections[].model`. `OperatorReach.REFUSED_AI_PREFS` refuses all of
  `ai.connections`, because the list holds addresses keys are sent to. Changing the model needed kai's own click.
- **Change**: a narrow exception. A patch that changes only `model` (and `effort`) of an existing connection, with every
  other field byte-identical, is allowed. Held by `OperatorLawTest`. kai should agree to the boundary first: it widens
  the operator.
- **Size**: S. **Release**: yes.

### 3. An orchestrator that survives a plan limit
- **What happened**: kai is at 98% of the weekly plan. A root on Claude Code that hits the limit ends the whole crew;
  only the agents have routes.
- **Change**:
  - The orchestrator gets a fallback route. When the root's connection refuses for a usage limit (a typed signal, never
    the model's words), the run carries on with the root on the fallback connection, and says so in the log.
  - First read what `CliBackend` reports on a limit, from a real capture.
- **Size**: M. **Release**: yes.

### 4. Seminar audio that heard nothing is said at once
- **What happened** (seminar `s1796368540242`, 2026-12-03): Whisper turned 130 lines of silence into "Thanks for
  watching!". Ai found out only overnight and learned from the actions alone.
- **Change**:
  - Check the microphone's level during a seminar and warn while recording ("no sound for 30 s").
  - Mark segments Whisper is known to invent over silence as noise, not words (`CommandClip` has the list).
- **Size**: S–M. **Release**: yes.

### 5. Ai's own computed odds pass the playbook's number check
- **What happened** (overnight run): "the playbook's number checker won't take my computed odds, so I'm writing the
  entry without the number". A number Ai computed with a tool was refused.
- **Change**:
  - Find why `Evidence.judge` missed the proof: the wrong conversation scope, rounding, or a percentage written
    differently from the tool's output.
  - Add the case to the evidence tests.
- **Size**: S. **Release**: yes.

### 6. The field reader skips spam lists
- **What happened** (overnight run): the field scout reported YGOPRODeck's recent lists for the format as unusable
  (spam). The field web had to be built from names.
- **Change**:
  - Filter tournament lists that are not real decks (fewer than 40 Main Deck cards, repeated junk, no tournament
    placement).
  - Say how many were dropped and why.
- **Size**: S. **Release**: yes.

### 7. "Always allow" for Claude at your desk, set from the app
- **What happened** (2026-12-04): kai wanted Claude's calls into the app to stop asking. Every operate tool is marked
  destructive, so the Claude app asks each time. Claude cannot change its own permission settings, and should not.
- **Change**:
  - Settings › Claude at your desk explains the one place kai allows it (the Claude app's prompt: "Always allow").
  - Consider marking the safe operate tools (`desk_note`) as not destructive.
- **Size**: S. **Release**: yes.

### 8. A crew's chapters are read back before they count
- **What happened**: a guide written fast is not checked as a whole. kai: "not coherent or intelligent, just a bunch of
  stuff".
- **Change**: a `guide_review` step the engine runs before a writing crew ends. It reads the book whole and checks it
  against the deck's editorial spine, saved with the guide. It reports repetition, chapters about cards the deck's
  groups mark as minor, and lines longer than two cards, as a list the root must answer.
- **Size**: M. **Release**: yes.

## Done

(none yet)
