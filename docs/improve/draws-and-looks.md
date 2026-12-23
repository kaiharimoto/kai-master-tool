# A question can count a draw and a look at the top cards (entry 22)

**Now.** A hand's question deals the opening hand and stops. "Do I hold a trap, or the card that digs three deep and a trap
in those three?" is worked out by hand from several answers, and that goes wrong unseen. On a deck of 40 with 9 traps and
3 diggers, multiplying the parts gives 78.9%. The exact answer is 80.7% (the critic's oracle, `tools/improve/look_oracle.py`).

**What will happen.** One word more in a condition, the critic's idea, instead of new parameters:
- `next(3, Traps)>=1`: at least one trap in the three cards on top of the Deck after the opening hand is dealt.
- `next(3 after 1, Traps)>=1`: in the three after the first, which a draw took.
- What stands after the comma is anything a condition counts already: a group, a card, `any(…)`, `reach(…)`.
- So the question above is `Traps>=1 | Digger>=1 & next(3, Traps)>=1`, going first and second in one answer.

**How it is counted.** The hand and every look are counted together, exactly, never multiplied. The looks cut the cards on
top of the Deck into stretches that do not overlap, and each kind of card is dealt over the hand and those stretches.
- Looks may overlap, and a set may be asked of several.
- A look past the end of the Deck sees the cards that are there, or none.
- A question with too many looks is refused in words, after 50,000 steps. **Measured** in a release build over 3,600 questions
  (1 to 10 sets, 1 to 4 looks of 1 to 5 cards, 60 cards, one hand size): the slowest that was answered took 20 ms. All of the 216 with up to two
  sets and two looks of three were answered, the slowest in 0.4 ms. The first build let through one of 79 ms, which the critic found.
- A question with no `next(…)` takes the present path, untouched, to the last bit.

**What the answer must say.** It counts the Deck as it was shuffled: a search, or a shuffle, before the look changes what lies
there. `hand::look` has that sentence and says which questions look. Both that sentence and how a look is written (`look::HOW`)
belong once where a question is written. **Owed:** Rust has no page that writes one yet, so whoever ports the question's dialog (`GoalDialog`) puts both under its
condition. Until then nobody is told that `next(…)` exists.

**A question that cannot be counted says why** where its number would stand: in Siding's line of what a plan does, and in Prep's of the bricks. Kotlin leaves it out.

**Touches.** `hand/look.rs`, new; `hand/goal_count.rs`. Siding shows such a question's number. Prep's "no starter" line reads the
deck's first question, whatever it asks, as today.

**The Kotlin app refuses such a question**, in words, if one reaches it by sync or in a shared deck. The question itself is kept as
it was written.

**Proof.** The critic's eight answers to ten digits; every order of small decks dealt out one by one, for eleven questions of mine and for the
critic's random ones (`hand_looks_oracle.rs`); the edges above.

**Lanes that move.** None now. When `hand_odds` is answered in Rust (R6.7c), its description must name `next(…)`, which moves
`ai-catalogue`, and its answer must carry the sentence above.

**What it does not do.** Follow a card's effect, put searched cards back, or look in the World's instruments: `openings`
also deals hands at random as a check, and that needs a second method of its own.
