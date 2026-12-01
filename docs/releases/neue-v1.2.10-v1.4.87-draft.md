# Draft release notes — neue-v1.2.10 (desktop) and v1.4.87 (APK)

*A draft for kai to approve. Not released: `main` stays at f9e6d604 until kai says so.* Since neue-v1.2.9 / v1.4.86
(74 commits on `claude/deck-brain-design`). Phases O (crews) and W (a deck's brain), up to Dec 7's regional rule: nothing
here changes table play, the search seat or the matchup study path; new behaviour is additive or off.

## Ai's crews — a harness, not only a chat
- **Profiles and budgets** you set when you start a crew: time, dollars, or plan; held by the app in code. Stops at the
  budget, asks once at four fifths.
- **The Questions tray**: an agent's call that needs your yes waits there; an agent's yes never counts.
- **Resume after a restart**, from the crew's own log; **standing schedules** with your yes on every card.
- **Advisors** (`consult`): a second model's opinion on one question, always marked as an opinion.
- **Routes**: which model each kind of agent runs on, the panel's by default.
- **Workers** that write only what they claimed at their start, only inside the crew's scope, never the screen; a deck's
  cards under a crew are always your Apply (`deck_propose`).
- **The crew-wide review**: each write an agent made, Keep or Undo one by one; an undo never overwrites a later change.
- **Taint**: an agent that read anything from outside the app (the web, lists, videos, courses) has every write wait for
  your own Keep.
- **Sleep and Shootout's judging run as crew tasks** you can see and stop; **finished crews sync** to your other devices as
  read-only history.

## A deck's brain
- **Line checks on real hands**, card roles from the Mapper, matchups from your own games (`brain_check`).
- **Sleep**: a light sleep tidies the playbook into a changeset you keep op by op; **Sleep with Ai** and **Deep** let a
  model propose merges and rewords, held by the same gate (your words carried verbatim, numbers and sources never lost).
- **Ai's code**: per-deck packages with tests, admitted on each device by code (tests twice, real tests, mutants, a
  second way, the output's shape) and a critic that can only veto; numbers from it say "computed by Ai's code", never
  "checked". Targets feed the goldfish and Mapper as Ai's; classifiers show on Prep as their own reading, never in your odds.
- **The brain measured** (Test scores' last section): the exam against its control, predictions split by the brain,
  Ai vs Ai with and without the brain when played (off until you choose it).
- **Insights** (off by default): patterns in your games, tested only on games logged after.

## The remote (APK)
- Pair your phone with the desk on your Wi-Fi; see and steer the desk's crews; every grant shows its own prompt.
- **New permission: `USE_BIOMETRIC`** — the phone signs a grant only after your fingerprint or device credential.

## Stored data
- New, device-only: `ai/brain/<deck>/` (checks, sleeps, admissions, hypotheses), `ai/crews/`, `ai/remote/`.
- New, synced: `ai/code/<deck>/` (Ai's code library), `ai/crewhistory/` (finished crews).
- New fields with defaults (older builds read them unchanged): `AiPrefs.codeProofs`, `AiPrefs.brainInsights`, `AiPrefs.routes`,
  `Prediction.brainChecked`, duel records' `ResultSeat.noBrain`, the evidence ledger's `Proof.code`, ladder games' and
  series runs' `pairing` (older ones are kept, shown apart, and never counted with new ones).
- No SQLite schema change (still 4); no deck-file payload change.

## After Dec 7 (not in this release)
O.3b, O.4e, O.5c, W.4 `prior`, W.5c/W.5d, W.6b's runs, the study side of claims, self-study as a crew, cue cooling.
