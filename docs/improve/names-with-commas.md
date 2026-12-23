# A card whose name holds a comma can be asked about (entry 19)

**Now.** `any(…)` in a hand's condition is cut at every comma. A deck with a card named "Lamp, Keeper of Tin" (a made-up
name) refuses `any(Lamp, Keeper of Tin, Bell)>=1`, quoted or not: "“Lamp” is neither a group … nor a card". Alone,
`Lamp, Keeper of Tin>=1` works. A passcode is never read. So the question is worked out outside the app, unchecked.

**What will happen.** `any(…)` in `hand::goal_count` is read against the deck:
- The pieces between commas are joined into the names the deck really has, the longest first, so that every piece is
  used. If no reading uses them all, it is refused as now, and the refusal names the piece that failed.
- Quotes keep a name whole and apart from its neighbours: `any("A", "B, C")` is never read as `A, B` and `C`.
  A quoted text the deck does not have is still cut at its commas, as now.
- A word of digits that is no name is a passcode, and counts the card's every artwork in the Main Deck.

**Touches.** `rust/crates/neue-core/src/hand/goal_count.rs`: Shootout's, Siding's and Prep's questions, and `hand_odds` when
its answer is ported (R6.7c). Whether the World's instruments, which read lists by a splitter of their own, follow is the
next commit's question.

**Proof.** Tests that fail without it: the name first, last, alone, twice, quoted, and in both spellings of quotes; two readings where only
one uses every piece; a name that is also the start of a longer one; a passcode and its other artwork; and counts equal to
the same question asked through a group. Every existing case of the lane `goal-count` must answer as before.

**Lanes that move.** None of the present cases of `goal-count`. A case with a comma or a passcode would differ from Kotlin on purpose.

**What it does not do.** Suggest a name for a misspelt one, or read `any` inside `any`.
