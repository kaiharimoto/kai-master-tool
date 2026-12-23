# A card whose name holds a comma can be asked about (entry 19)

All names here are made up.

**Before.** `any(…)` in a hand's condition was cut at every comma, quoted or not.
- With a card named "Lamp, Keeper of Tin", `any(Lamp, Keeper of Tin, Bell)>=1` was refused: "“Keeper of Tin” is neither a group … nor a card".
- Worse, a wrong number with no warning: a deck of 40 with three each of "Fern, Moss", "Fern" and "Moss" answered 57.7% for `any("Fern, Moss")>=1`.
  The answer is 33.8% (the critic's probe, `probe_hand_odds.rs` on `improve/a-critic`).
- The World's instruments kept a quoted name whole, but refused the same name without quotes.

**After.** One reader, `hand/name_list.rs`, for the questions kept with a deck, the instruments and `optimize`'s roles:
- **In quotes is one name**, never cut. One the deck does not have is refused.
- **Without quotes**, the pieces between commas are joined into the names the deck has, so that every piece is used.
- **Two such readings that count different cards are refused**: "“Fern, Moss” can be read two ways. Put each name in quotes."
- A refusal of a list says to put a name with a comma in quotes, if the deck has such a name and the piece had none.
- A list may stand in a list, and quotes and brackets inside a name are the name's.
- A word of digits that is no name is a passcode, and counts every artwork of its card. In a deck's questions only: the
  instruments' conditions still take names alone.

**What kai sees.** Siding and Prep count a deck's questions the same way. One that was refused for its comma now shows its
number, and one that can be read two ways shows none, where it showed a number that might be wrong.

**How long it takes.** The reader walks the pieces once forward and once back. 200 pieces with 2^100 readings are answered at once.

**Proof.** `neue-core/tests/hand_names.rs` (12 tests) and two in `world_studies.rs`. Every expected count is worked out by another formula.

**Lanes that move.** One case of `world-hands`: a refused `any(x, x, …)` on a deck that has a name with a comma now ends with
the words about quotes. Every other written case answers as before. A new case with a comma, a list in a list or a passcode
would differ from Kotlin on purpose, in `goal-count` and in the lanes of the World's instruments. One wrong port of `goal-count`
("quotes inside any() kept") moved to the line as it now reads.

**What it does not do.** Read curly quotes, suggest a name for a misspelt one, or join a name of the card pool that the deck
does not hold: the instruments take those in quotes.
