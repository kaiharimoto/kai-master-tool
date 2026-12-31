# The form of LATER 39, first piece: a call that is cut off counts against the budget

30 December, `hunt/pages`. Reviewer A read it before any code, and it stands here as it was built, with what they settled in it.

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

The wire helps in one place: `ModelBackend::told_so_far()`, what the turn that was stopped had cost as far as the provider told. After a stop nothing
is said to anybody, so it is asked for and not sent. `anthropic.rs` answers with what `message_start` told; the others with nothing. The
OpenAI-compatible wire tells its usage at the end alone, so there it is never known.

The log takes it by one new way into the engine, `CrewEngine::cut_call(from, usage, words)`: a `spent` entry, with no gate and no answer, taken also
from a task that was cancelled (`spent` refuses that one) and without making a root that rests busy (`root_spent` does). The task's `ended` is in the log already
where it was called off, and the folds take the entry all the same. The budget is read at the next call, tool or tick, as ever.

**By whether the log took it, not by what was heard.** An answer that came whole as its task was called off was refused by `spent` without a line, and
nobody counted it. `Task::spent` and the root's now write it as it is, with no words, since all of it is known. Nothing is written once the crew is
closed (`close`, which a conversation deleted and *Forget everything* come to first), so no folder comes back (B1409).

**Not in this piece**: a model asked inside a tool, a second opinion or a helper. Those have ways of their own into the budget and none for a cut-off call.

## How much, where the provider does not say

The most it can fairly have been, by the first of these there is:

1. **`message_start` was heard**: what it read, as told.
2. **This agent had an answer before**, five minutes before this call began or less: that call's usage again, and what came since read anew. What the
   cache had is taken for cached. Not where this request begins otherwise than that one did, its old results cut short: that is 3.
3. **Its cache is cold**, or nobody knows when the call began: all of that again, and what came since, at the price of putting it into the cache; for a
   provider that takes no more for that, at its full price.
4. **Its first call**: the request's own estimate, its tools too, at that same price.

*Written* is always the largest of what is told, the letters heard, and what the call before it wrote, since thinking that is not shown is not heard. A
call stopped before its request had left is counted as well: nothing here can tell.

**It is marked**: the entry's `text` says "A call was cut off: counted at the most it can have cost." `text` is a field every `CrewEntry` has, and the folds
pass over it on `spent`. Where a model has no list price it is unpriced, as its other calls are,
and a budget in dollars had stopped at the first of those. A plan's command-line app runs many calls in one `turn`:
its cut-off run is counted by 4, and that is **not** a most. The words say "at the least" there. Its price is its model's on its maker's own API, and
nothing where the table has none: an entry with tokens and no price would make a budget in dollars unreadable, and one agent called off end the night.

## Where the app ended under it

Nothing ran to write it. As a crew is read again (`Crews::engine`), before anything is marked, each task that worked and a root that was busy is looked at:

- Its transcript ends in an answer: it was in its tools, or done, and nothing is owed.
- Else it waited for its model. The loop says `Round` before `Appended`, so the log may have the call though the transcript has no answer: it is owed
  unless the log has a `spent` of its own since it last began (`started`, `resumed`, `root_busy`) and later than the transcript's last turn.
  Taken up again and ended once more before any answer, it is another call, and it began no sooner than it was taken up.
- Its transcript was past its cap: the log alone is gone by, and it is counted as cold.

They are stamped with the log's last sign of life and not with the hour the app opens, or the night it was closed would count as worked
(`crew_clock::last_alive`). The entries go in **before** the marks that say "The app closed while it worked." An end between the two finds the cut-off call the last thing in the log
and writes no second one; an end after them finds nothing at work. A crash before what a tool said reached the disk leaves an answer last, and
that call is not counted: none had begun by the files.

## Out of Kotlin's recordings

- No new field and no new kind: Kotlin reads the entry as one more call. Nothing stored is refused by it.
- `fixtures/crews` stands as Kotlin wrote it. In four of its scenes an agent is cut off in the middle of a call; `crews_played_tests.rs` takes just those
  entries, and what they count, out of ours before it compares, and names the four and whose they are, so that one cut off anywhere else is red.
- `cut_call` is asked by no recorded case, so `crew-engine`'s answers stand. It is named in `neue-lanes/tests/coverage.rs` with its tests.
- `BackendEvent`, the loop's own run, the traces and the conversation's own usage are not touched: they are the second piece. So a trace still reads
  "stopped" with no tokens, and says less than the crew's log until then.

## Files

| File | What | Whose too |
|---|---|---|
| `neue-ai/src/crews/cut_calls.rs` | New: `Counted`, the three ways to count, the words | nobody's |
| `neue-core/src/ai/crew/crew_engine.rs` | `cut_call` beside `spent`; `again`, which is `new` with what is owed | r68a has seven lines elsewhere in it |
| `neue-ai/src/crews/hosted.rs` | Its two callers' way in, about ten lines | r68a, six lines |
| `neue-ai/src/crews/asked.rs` | `root_cut`, the root's way in, five lines | hunt/ai and r68a, elsewhere in it |
| `neue-ai/src/crews/running.rs` | `engine`: two lines, what is owed asked for and handed on | hunt/ai and r68a, elsewhere in it |
| `neue-ai/src/crews/agent.rs`, `src/talk.rs` | The model wrapped, a line each | nobody's now |
| `neue-ai/src/anthropic.rs`, `neue-core/src/ai/agent_loop.rs`, `held.rs`, `withheld.rs`, `wire/anthropic_stream.rs` | `told_so_far` | nobody's |
| `neue-pages/src/ai/crews/`, `neue-runs/src/crews.rs` | The line a person reads | nobody's now |

Not touched: `carry_on.rs` (hunt/ai's) and `swarm/` (r68a's). A campaign reads its unit's spend from the crew's log as the unit ends, so
a stopped unit's cut-off calls are in it with no change there. A unit the app ended under stays *unpriced*, as now (`queue_again`): its crew's log could
say what it spent, and that is r68a's to take up if you want it.

## Tests

`neue-ai/tests/crew_cut_calls.rs`, with a line each in `hosted.rs`, `anthropic.rs` and `neue-pages/tests/ai_crews.rs`. Thirteen mistakes were planted, one at a time, and each
fell to the test that is for it: nothing written for an agent, for a root, or for an answer that came as its task was called off; a cache warm for ever; the
transcript not held against the log; the mark missed after a second end; a plan's app with no price; a refusal counted; a closed crew written to; the
tools left out of a first call; the letters not heard; what was told kept from one turn to the next.

## What reviewer A settled

1. A warm cache is taken for warm for five minutes from that agent's last `spent`; past it, or where the time is not known, the whole at the price of a cache write.
2. A stop on a crew that is then over is written down; not once the crew is gone.
3. On the code: the stamp and the second end above; a call whose answer came as its task or root was stopped, in the moment before it was written,
   is written all the same; a request that begins otherwise than the one before it is not warm. Nine more mistakes were planted, and all fall.

**What is still not seen**: where the app ended under an agent, nobody can tell from its transcript, which is kept whole, that the request had
its old results cut short for the first time. That one call may be counted as warm.
