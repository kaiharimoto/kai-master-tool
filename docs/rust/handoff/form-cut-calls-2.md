# The form of LATER 39, second piece: a call that is cut off is in the traces and in its conversation's own count

30 December, `hunt/pages`. For reviewer A to read before any code. The first piece is [form-cut-calls.md](form-cut-calls.md).

**The fault.** A call that was cut off is now in its crew's log and nowhere else. The run's trace says "stopped" with no tokens, so *Usage*, the digest,
the measures and the day's ceiling on what passes between Ai and Claude all read too little. The conversation's own count ("… read · … written · $…")
leaves it out too.

**What a person sees.** The same lines as now, with the cut-off call in them. No new line, no question.

## What is counted, and how much

As in the first piece: the same `Counted`, the same reckoning, the same numbers. Nothing is reckoned a second way.

## The one hard place: a Stop on a conversation

`Talk::stop` ends the run at once, under the lock: the trace is written and the conversation handed back to the panel, whose it is from then on. The
model's thread hears of it later. So what is counted must be known *as Stop is pressed*, not when the call returns.

- `Counted` keeps what it knows of the call under way in a small cell that it shares: when it was asked, how much, the letters heard, what was told.
- `settled` and `leave` take from that cell, under the lock they hold: in flight, it is reckoned there and then; answered in full and not yet taken by the
  loop's `Round`, it is counted as it is.
- `Round` empties the cell under the same lock, so a call is in the count by one way only. What the thread writes later finds the run over and adds nothing.
- The crew's log goes on as in the first piece. It is written a moment later, so it may have a few more letters, or the whole answer, where the conversation
  has the reckoning. Two records, each with the call once.

**What the provider told** (`message_start`) is known today only once the call has returned (`told_so_far`). I would send it as it comes instead: a
`BackendEvent::Begun(Usage)`, which the loop and everyone else pass by, and take `told_so_far` out of the trait and its five files. The lane that holds the
wire to Kotlin's events leaves `Begun` out by name.

## Everywhere else

An agent, a second opinion (`asking.rs`), a helper (`helper.rs`, `helping.rs`) and a test score (`scores.rs`) end on the thread their call runs on. There the
model is wrapped in `Counted`, and what it writes goes into the trace before that is ended. *Fresh start* and *Compact now* are wrapped as well.

**Not touched**: a second opinion or a helper cut off inside a crew is in its trace from now on, and still not in the crew's budget, as the first piece says.

## The price

- A trace prices all its tokens at its end where no call of it told a cost. So a reckoned call goes in **without** one on an API, or the trace would
  read that one call's cost as the whole run's. On a plan's app every run tells its cost, and there it goes in with one, as in the crew's log.
- A conversation's count goes by the rule it has for a summary (`talk.rs`, `priced`).
- `context`, how full the window is, stays what the last answer said.

## What is left out, and said so

- **Killed or crashed**: no trace is written for that run today, and none will be. The conversation's count lacks the call; only the crew's log is mended
  as the app opens.
- **No mark.** A trace's round and a conversation have no place for words, and I would add no field. The crew's log is where it says "at the most".

## Stored shapes and lanes

No new field, no new kind, no new file. `ai-trace`'s answers stand. A scene of Kotlin's recordings that stops a run has a round more in its trace here, if it
compares traces: set aside by name, as the four scenes of the first piece are.

## Tests

One each: Stop in flight, with and without `message_start`; Stop between the answer and its `Round`; the app closed under a root; a call that broke off and
is not stopped, once; Stop right after that, still once; an agent, a second opinion, a helper, a score; *Fresh start*; a trace of three calls and a cut one, priced
as four; a plan's app. Then a planted mistake for each.

## Asked of reviewer A

1. `Begun` in place of `told_so_far`: yes, or leave the trait as it is and let a Stop reckon without what was told?
2. No mark in the trace or the conversation: enough?
