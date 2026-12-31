# The form of LATER 39, second piece: a call that is cut off is in the traces and in its conversation's own count

30 December, `hunt/pages`. Reviewer A read it before any code, and it stands here as it was built, with what they settled in it. The first piece is [form-cut-calls.md](form-cut-calls.md).

**The fault.** A call that was cut off is now in its crew's log and nowhere else. The run's trace says "stopped" with no tokens, so *Usage*, the digest,
the measures and the day's ceiling on what passes between Ai and Claude all read too little. The conversation's own count ("… read · … written · $…")
leaves it out too.

**What a person sees.** The same lines as now, with the cut-off call in them. No new line, no question.

## What is counted, and how much

As in the first piece: the same `Counted`, the same reckoning, the same numbers. Nothing is reckoned a second way. Both live in
`neue-ai/src/counted.rs` now, since more than crews ask it; `crews/cut_calls.rs` keeps what is a crew's.

## The one hard place: a Stop on a conversation

`Talk::stop` ends the run at once, under the lock: the trace is written and the conversation handed back to the panel, whose it is from then on. The
model's thread hears of it later. So what is counted must be known *as Stop is pressed*, not when the call returns.

- `Counted` keeps what it knows of the call under way in a small cell that it shares, `Calls`: when it was asked, how much, the letters heard, what was
  told. `Calls::left` hands it out a single time.
- `settled` and `leave` take from that cell, under the lock they hold: in flight, it is reckoned there and then; answered in full and not yet taken by the
  loop's `Round`, it is counted as it is.
- What takes a use empties the cell under the same lock, so a call is in the count by one way only: the trace does it, as it is told of a `Round`, or, for a
  summary and a draft that have no loop, of the `Finished`, `Spent` or `Lost` itself. What the thread writes later finds the cell empty.
- A call stopped before its first word changes the count and nothing else, and is kept then too.
- **The locks**: the conversation's first, the cell's second, and the cell is never held while an event is told.
- The crew's log goes on as in the first piece. It is written a moment later, so it may have a few more letters, or the whole answer, where the conversation
  has the reckoning. Two records, each with the call once.

**What the provider told** comes as it is told: `BackendEvent::Begun(Usage)`, at `message_start` and again at `message_delta`, whose count of what was
written has the thinking that is not shown. The last one stands. The loop passes it by, `told_so_far` is gone from the trait and its files, and the lane that
holds the wire to Kotlin's events leaves `Begun` out by name.

A `Failed` after it, from the wire itself with nothing begun, still costs nothing. `HeldBackend` cuts the call itself, so there `Begun` sets `began`, and a `Lost`
goes before the `Failed`.

## Everywhere else

An agent, a second opinion (`asking.rs`), a helper (`helper.rs`, `helping.rs`) and a test score (`scores.rs`) end on the thread their call runs on. There the
model is wrapped in `Counted`, and what nobody took goes into the trace before that is ended. *Fresh start* and *Compact now* are wrapped as well. So are the
two of `neue-runs` that trace: a seat of a match (`seats.rs`, each request of a cue) and a model of a study's, an exam's or the lab's own (`apart.rs`).
`neue-ai/tests/traced_law.rs` holds whoever begins a trace to it.

**Not touched**: a second opinion or a helper cut off inside a crew is in its trace from now on, and still not in the crew's budget, as the first piece says.

## The price

- A trace prices all its tokens at its end where no call of it told a cost. So a reckoned call goes in **without** one on an API, or the trace would
  read that one call's cost as the whole run's. Where another call of it has a cost, and on a plan's app, it goes in with its list price.
- A conversation's count goes by the same rule, which is the one it has for a summary (`talk.rs`, `priced`).
- A plan's app with no list price costs 0 in the crew's log, for the budget's sake. In a trace and a conversation its cost is left out: an unknown price is not
  nothing spent.
- `context`, how full the window is, stays what the last answer said.

## What is left out, and said so

- **Killed or crashed**: no trace is written for that run today, and none will be. The conversation's count lacks the call; only the crew's log is mended
  as the app opens.
- **No mark.** A trace's round and a conversation have no place for words, and I would add no field. The crew's log is where it says "at the most"; a conversation with no crew
  says it nowhere, and a trace says "stopped", which is mark enough for its last round.
- **The first call of an answer**, stopped before the provider told anything, is counted as if nothing of it was cached, however long the conversation: at
  the most. Anthropic tells as it begins, so there it is a matter of the first moment.

## For the release's notes

Ai's spend a run rises with this release though nothing costs more: `desk_measures` sets each release against the one before, and the day's ceiling between Ai and
Claude is reached sooner.

## Stored shapes and lanes

No new field, no new kind, no new file. `ai-trace`'s answers stand.

Of Kotlin's `bad-days-told.json`, eight days say "0 0" for an answer that was cut off with nothing told of its cost. `bad_days_tests.rs` names the eight and
passes their count by, and nothing else of them. "What it cost is not known." stands after such a failure as before: what is counted is reckoned.

## Tests

In `neue-ai/tests/talk.rs`, `crew_cut_calls.rs`, `helper.rs`, `helping.rs`, `sleep.rs`, `anthropic.rs` and `traced_law.rs`, `neue-core/tests/held.rs` and `neue-runs/src/seats.rs`: a Stop
in flight, with and without what the provider told, before a first word; a Stop between the answer and its `Round`; the app closed under a root; a call that broke
off with nobody stopping it; an agent, a second opinion, a helper, a draft, a seat; *Fresh start* and *Compact now*, answered and not; three calls and a cut one
priced as four; a plan's app with no price.
