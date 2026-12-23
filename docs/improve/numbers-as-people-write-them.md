# A computed number may be written as people write it (entry 5)

**What is known.** On 4 December Ai wrote an entry "without the number", since the check "won't take my computed odds". Which number it was,
and how it was written, is in a log on kai's PC, so **the cause of that night is not known**. What is known is what the check
refuses today after `hand_odds` said 74.2% (the critic's `probe_evidence.rs`):

| Written | Now | After |
| --- | --- | --- |
| "74.2%", "74%" | proved | proved |
| "3 in 4 games" for 74.2%, "1 in 13 hands" for 7.5% | refused | proved |
| "You miss it 25.8% of the time" | refused | proved, as the rest of 74.2% |
| "74.2 percent" | **not seen as a number, so never checked** | checked like "74.2%" |
| "Going second adds 6.6%" | refused | refused: two numbers that differ by any amount can be found by chance |
| "This line goes off 74.2% of the time" | refused | refused: a line is held to the goldfish, on purpose |

**The rules.** Each is a way to read what is written. None lets a number through that no tool computed.
1. **"a in b"** is proved by a value `v` no further from `a/b` than the least of three things: one point, a twentieth of `v`, and half of
   `1/b`. So 74.2% is "3 in 4" and 7.5% is "1 in 13", but 72.9% is not "3 in 4", nor 7.0% "1 in 13". "a **out of** b" stays exact,
   as today: it is how a count is written, and "7 out of 13" must never be made of 54.5%.
2. **The rest to 100%** proves a percentage only if its own sentence says so: miss, without, fail, not, never, no, none, brick. One value alone, as
   written by a tool that computed it: never one that was quoted, reread or printed bare by `calculate`. The proof kept in the ledger is
   that tool's answer.
3. **"percent" and "per cent"** are read as "%", in what Ai writes and in what a tool or the person said.

**How much looser it is, measured before it is kept.** For the answers of every tool in the evidence lane's cases, a thousand invented claims of each
kind are tried, before and after. The page will carry both rates. If invented claims pass more than one time in fifty oftener than now, for
one answer of `hand_odds`, the rule that lets them through is dropped, not the measure.

**Touches.** `ai/evidence/numbers.rs` and `evidence.rs`. The guide book's writer, its freshness and the lab's measures read numbers
through the same functions, so they change with it: a chapter that says "74.2 percent" unproved is refused from then on, unless
the chapter held it already.

**Lanes that move.** `ai-evidence` for certain. Those of the book's writer and the lab, to be counted when it is built.

**An entry already kept** is not touched: the check runs when something is written. A playbook or guide entry that says "74.2 percent" stays,
and is judged like "74.2%" when it is next rewritten. A chapter's own numbers pass while they stand in it, as now.

**The hole beside it.** A number Ai wrote itself and then read back through `world_read`, `brain_read` or `reader_guide` counts as checked today
(B403 on `hunt/ai`; Kotlin does the same). Each rule above would let more through it. So this waits for the lead's word: either B403 is
mended here, in Rust alone, or the rules come after it.

**What it does not do.** Take a number from an agent's report: the root must see the agent's own tool answers, which are the desk's to hand in (R6.7d).
Change what a line needs. Prove a difference, a sum or a product: `calculate` does that in one call.

**For the critic.** Is rule 2 worth its words? "You see it 74.2% of the time" says the same, and the refusal could ask for that instead.
