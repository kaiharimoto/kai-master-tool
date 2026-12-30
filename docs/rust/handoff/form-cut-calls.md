# The form of LATER 39, first piece: a call that is cut off counts against the budget

30 December, `hunt/pages`. No code yet: reviewer A reads this first.

**The fault.** A call to a model that is stopped, called off or ended with the app is paid for as far as the provider got, and the crew's log has
nothing of it. A budget in dollars or tokens may so be passed by one call an agent each time. A budget by the clock is not touched by this.

**What a person sees.** In the swarm's block, under its tokens: "2 calls were cut off: counted at the most they can have cost." Its budget line and a
campaign's spend have them in. Nothing asks anything of anybody.

## Where the count is heard

A model of its own round the backend, `Counted`, for an agent (`crews/agent.rs`) and for the root of a crew with a budget (`talk.rs`). It
stands between the wire and whoever may have let go, so it hears all the wire says, whether or not its words are still taken.

- At `turn` it knows what is sent. `Finished`, `Spent` and `Lost` with a usage close the call: they are counted as today, by the way they go today.
- `Failed` with nothing begun closes it too, at nothing: a refused request costs nothing, as today.
- `turn` returns with the call open, or with a `Lost` nobody took: it is a **cut-off call**. `Counted` writes it in the crew's log itself.

The wire helps in one line: `anthropic.rs`, where it is stopped, says what `message_start` had told (`so_far.lost()`), as it does for a line that
breaks. The OpenAI-compatible wire tells its usage at the end alone, so there it is never known.

The log takes it by one new way into the engine, `CrewEngine::cut_call(from, usage, words)`: a `spent` entry, with no gate and no answer, taken also
from a task that was cancelled (`spent` refuses that one) and without making a root that rests busy (`root_spent` does). It is written before the
task's own `ended`, since the thread is still in `turn`. The budget is read at the next call, tool or tick, as ever.

## How much, where the provider does not say

The most it can fairly have been, by the first of these there is:

1. **`message_start` was heard**: what it read, as told; and written, the larger of what is told and the letters heard so far, by `compaction::estimate`'s measure.
2. **This agent had an answer before, on this connection**: that call's usage again, with what it wrote then and what its tools said since added to what
   is read anew. An agent's calls grow by just that. What the cache had is still taken for cached.
3. **Its first call**: the request's own estimate, all of it read anew at full price; and written, the letters heard.

Thinking that is not shown is not heard, so *written* may be under in 1 and 3. A margin for it would be a guess, and I would leave it out and say so.
A call stopped before its request had left is counted as well: nothing here can tell.

**It is marked**: the entry's `text` says "A call was cut off: counted at the most it can have cost." `text` is a field every `CrewEntry` has, and the folds
pass over it on `spent`. Where the model has no price it is unpriced, as its other calls are. A plan's command-line app runs many calls in one `turn`:
its cut-off run is counted by 3, and that is **not** a most. The words say "at the least" there. Its budget is the plan's own meter.

## Where the app ended under it

Nothing ran to write it. As a crew is read again (`Crews::restore`), for each task this very start marked stopped, and for a root that was cut off:
its transcript says where it stood. Its last turn asks for tools: it was in its tools, and nothing is owed. Else it waited for its model: one cut-off
call, by 2 from the log's last `spent` of that task, else by 3 from the transcript. Written there and then, so the next start finds the crew
stopped already and counts nothing twice. An app that closes in order ends its agents first, and `Counted` has written it; then a `spent` with these words is
that task's last entry before its end, and `restore` leaves it.

## Out of Kotlin's recordings

- No new field and no new kind: Kotlin reads the entry as one more call. Nothing stored is refused by it.
- `cut_call` is asked by no recorded case, so `crew-engine`'s answers stand. It is named in `OWN` of `neue-lanes/tests/coverage.rs`, with a test of its own.
- `BackendEvent`, `AgentLoop`, the traces and the conversation's own usage are not touched: they are the second piece. So a trace still reads
  "stopped" with no tokens, and says less than the crew's log until then.
- `anthropic.rs` says one event more after a stop. `fixtures/ai/` holds what is said to somebody who listens, and after a stop nobody does.
  Should a case move all the same, I stop and tell you.

## Files

| File | What | Whose too |
|---|---|---|
| `neue-ai/src/crews/cut_calls.rs` | New: `Counted`, the three ways to count, the words | nobody's |
| `neue-core/src/ai/crew/crew_engine.rs` | `cut_call`, about ten lines, beside `spent` | r68a has seven lines elsewhere in it |
| `neue-ai/src/crews/hosted.rs` | Its two callers' way in, about ten lines | r68a, six lines |
| `neue-ai/src/crews/asked.rs` | `restore`: one call to `cut_calls`, after the stopped tasks are read | hunt/ai and r68a, elsewhere in it |
| `neue-ai/src/crews/agent.rs`, `src/talk.rs` | The model wrapped, a line each | nobody's now |
| `neue-ai/src/anthropic.rs` | Where it is stopped | nobody's |
| `neue-pages/src/ai/crews/block.rs` | The line a person reads | nobody's now |

Not touched: `carry_on.rs` and `running.rs` (hunt/ai's), and `swarm/` (r68a's). A campaign reads its unit's spend from the crew's log as the unit ends, so
a stopped unit's cut-off calls are in it with no change there. A unit the app ended under stays *unpriced*, as now (`queue_again`): its crew's log could
say what it spent, and that is r68a's to take up if you want it.

## Tests, each to fall first

An agent called off in the middle of its second call; Stop on a root; a `message_start` heard and then a stop; a first call; the app killed at every line of a
crew's log (`the_app_may_be_cut_off_after_any_line` goes on to hold that nothing is counted twice); a dollar budget that is passed by a cut-off call
and stops the next one; a call refused, and a tool stopped, which count nothing.

## Asked of the reader

1. Is 2 a fair most, or is the whole request at full price wanted there too? That is up to ten times as much with a warm cache, and would end a night's
   budget early.
2. Is a stop pressed by the person, on a crew that is then over, worth a line at all? I say yes: its total is read later, and a campaign adds it up.
