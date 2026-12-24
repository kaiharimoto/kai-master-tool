## R6.7d: crews, schedules, Sleep and Heavy Swarm, running

What starts agents and keeps them going, in Rust (`neue-ai/src/crews/`, `sleep/`, `swarm/`): a crew and its supervisor, the person's review
of what it wrote, schedules, the light and the Deep Sleep, and a Heavy Swarm campaign from its start card to a Keep. The phone's side answers
from the same crews. The crews are not joined to the window yet, so nothing here can be started from the app.

**How it was checked**
- **Read whole by critic A** at `5c6765315`, and the changes since at `2f27f5653`. `neue-ai`'s tests pass there.
- **Kotlin's own tests by name**: Sleep's three files, and Heavy Swarm's for its path, its switches and its mix of providers. Whole campaigns are
  played against a made-up model, and cut off at every line of their log.
- **A disk that fails**: files that do not read and writes that are refused, under crews, reviews, schedules, Sleep and campaigns.
- **Mistakes planted**: critic A's 24 over `crews/`: 13 caught the first time, and the other 11 once they had tests. Its builder's own: 126 there,
  of which 11 are left that nothing outside shows, and 94 over Sleep and Heavy Swarm, with a few left for the reasons its note gives.
- **Who may press**: `person_law.rs` names every caller of Start, Keep, Undo, an answer and a schedule's yes.

**Found in review and mended**

Five faults with one root: a file that did not read was taken for none, or a write that failed was noted, and the work went on.
- An Undo could empty the guide it was to put back, and the review's own list could be begun again over the old one.
- A daily schedule that could not be written down as run was run again every minute, each time a paid crew.
- A Keep could land in the playbook with no line of it in the journal. A Pause that was not kept said nothing.
- Sleep could tidy a deck without having read all of its marks and its archive.

Now each of them is an error that somebody answers, and a failed step waits longer each time. The table in
`docs/rust/handoff/rust-work-r64b-studying.md` has every place, and where Kotlin differs. Two more came of it: forgetting everything could leave
an agent's transcript behind, and an open draft could write over a decided one.

**What waits**
- **One small must before the crews are wired.** Its builder has it.
- **For whoever joins the crews to Ai's tools (R6.7c)**: a tool whose snapshot failed must not run, and an answer that brought words from outside
  must not be given when that could not be written down.
- With a full disk a campaign's planner is asked, and paid, again at each try: an hour apart at most, as in Kotlin.
- **Not run**: whole crews played by both languages with equal logs, which wait for `:neue`'s tests; three of Kotlin's test files whose hosts
  are elsewhere; anything with a real model. Three-way drafting and the weekly exam are off in Kotlin's release and are not here.
