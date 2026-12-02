# Release notes — neue-v1.2.11 (desktop) and v1.4.88 (APK)

*After the regional, on kai's word.* Since neue-v1.2.10 / v1.4.87 (`main` at 86a52aac). The rest of Phases O (crews) and
W (a deck's brain), the card pool's memory fix, and two independent reviews' fixes. **Everything that would change play at
the table, the search seat or a study is behind a switch that is off**, or behind a gate that has not passed: this release
changes nothing there until you turn it on.

## Fixed
- **The card pool no longer runs a tablet out of memory.** The download (tens of megabytes, and growing) was read whole into
  one string; it is now read a card at a time, never holding more than one card's few kilobytes. A download cut short is an
  error and leaves the pool you have untouched — never a part of a pool written over a whole one. The problem is in
  v1.4.87, which tablets run today; kai chose to ship the fix with this release rather than as a hotfix.
- **A crew's study is no longer stopped at ten minutes** and read as done (it was ended by the crews' stall watch).
- **The table's playbook matched cards by name only**, though it was meant to match by card: fixed, with the brain at the
  table on.
- **An Ai vs Ai seat's conversation is never read back** by `session_search` or `recall` (only `recall` was held back).
- **Advisor costs**: every round is priced, the advisor called or not; its reading is never counted as the conversation's
  context; it is offered only from a conversation's start (adding it mid-way could break the conversation on some models).
- The app's own crew tasks (a seat's move, a sleep, a Shootout request) run off the window's thread.

## New, all off until you choose them
| Switch (Settings › Ai) | Default | What it does |
|---|---|---|
| Studies as crews (desk) | off | A course study, or a Fine Tuning self-study, runs as a crew of its own: held to its deck (and course), kept from writing beside a sleep, an exam or another crew on that deck. Proved to write the same guide, notes and playbook as before, byte for byte. |
| The brain at the table | off | At the duel table, the playbook is read by card and by how well each entry was checked; a contradicted entry is never shown. |
| Cooled items at the table | off | With the brain at the table on, entries a sleep cooled come last, only where room is left. Nothing is deleted. |
| The advisor (per connection) | none | Anthropic's advisor tool beside the model you chose, on a priced pair only; never in a course study, first principles, a match, the table or a crew's task. |
| Overnight (a crew preset) | not chosen | **Now offered** (kai's choice; v1.4.87 had it built, not offered): unattended runs, where anything that needs your yes is answered "no" and listed in the crew's outcome. |
| Card effects under a crew | Ask | A crew may write effects only within the budget you set in its start dialog; Ask waits for you. |
| Search seats from the playbook, a prior | off | Ai vs Ai's search seat ordered by the deck's checked lines, or guessing hands by Ai's admitted prior: each a new player, used at the table only after a paired series on your deck passes. |

- **Insights** (already off by default since v1.4.87) can now add a hypothesis your later games supported to the playbook —
  **by your click only**, measured by its own counts, never twice.
- **The playbook series' bar** is now **2.5 % on the first attempt** on a version of the deck, then ⅙, ¹⁄₁₂ … of 5 % on the
  next ones. Before, each attempt got 5 % ÷ its number, which over four tries gave about a 10 % chance of a lucky pass;
  now every attempt together stays within 5 %, so trying again never buys a pass. The plan says the bar as a percentage.
- **The Mapper training's network gate is tightened the same way** (kai's choice): it gave each candidate since the last
  promotion 5 % ÷ its number, which let luck through more often the more candidates were tried; it now spends the same
  ½, ⅙, ¹⁄₁₂ … of one 5 %, one sequence for both gates. A network's first try after a promotion now needs p below 2.5 %, and
  **future promotions get harder**. The gate's verdict says its bar as a percentage. Nothing stored changes.
- **Search, canonical ties**: a candidate version that breaks the search's ties by card, not by position, was played on the
  ladder and **did not pass its gate**: the version in use is unchanged.
- **Crews ask as their profile says** on every path, card effects included: wait in the Questions tray, ask the agent that
  started it, or assume no and say so.

## Stored data
- **New fields with defaults** (older builds read them unchanged; each held by `OldDataTest`):
  - `AiPrefs.studyAsCrew`, `AiPrefs.sleepCueCooling`, `AiPrefs.brainRetrieval` — **synced**;
  - `AiConnection.advisor`, `AiSession.advisor` — synced with the connection and the conversation;
  - `Usage.advisorRead` (inside every saved conversation's usage) — synced with the conversation;
  - `RunProfile.effectsBudget`, and `FxAsk.asker` in `effects/asked.json` (who asked: the person, or a crew's profile) — synced;
  - `Check.cards` on playbook entries — synced with the playbook;
  - `SearchVersion.ties` in `duel/search/value-<n>.json` — kept with the ladder's files;
  - `Hypothesis.promoted`, `BrainCheck.cards` — device-only, under `ai/brain/`.
- **New files, device-only** (under `ai/brain/` and `ai/crews/`, never synced or backed up): `brain/<deck>/playbook-series.json`
  (the series' verdict and every attempt on each version of the deck) and `playbook-series.txt` (its words); the crews of
  studies (`crews/study-<course>/`) and of matches (`crews/match-<id>/`, never shown as crew history on another device).
- A seat's conversation stays on the device that played it, as before.
- No SQLite schema change (still 4); no deck-file payload change.

## Devices on different versions
A device still on neue-v1.2.10 or v1.4.87 reads every new field and file as absent and writes them back as it found them.
**Update every device before keeping a sleep's merges**, as before: an older device's edit to an entry a sleep merged away is
dropped.

## Known, not fixed
- **The app keeps a closed screen in memory** — fixed in the next release, on its own. On the CI emulators, every finished activity stayed reachable (one more per
  walk; memory roughly doubled over six). It predates this release. It needs Android to destroy the screen while the app
  lives on: rare on Android 12 and later (rotation and the rest are handled in place, and Back no longer finishes the app),
  but "Don't keep activities", the system reclaiming the screen alone, and Back on Android 11 and earlier each leak one whole
  set of the app's state, card pool included.

## What has not run live yet
Only scripted models and the CI emulators have run these:
- a crew on kai's own connection;
- a sleep on kai's deck;
- pairing kai's phone with the desk;
- a study or self-study as a crew;
- the advisor on a real conversation (`NEUE_LIVE_ADVISOR=1`).

## Still waiting on kai
- Delete the branch `claude/deck-brain-design-hold`.
- The exam's baseline, and a capture of the plan's usage (the plan-share budget waits on it).
- Starting the playbook series from Test scores, when wanted.
