# A logged round mended in its place, and what the record still asks

Two lines left by [the event and its field](../usability/event-field.md), from its strangers. Built on `improve/round-mended`, on
`usability/practice`.

## Now

- **A round logged wrong** can only be taken out and logged again. It comes back as the last round, whatever round it was: a wrong
  round 2 mended after round 3 is round 4. The way round that is to take out every later one too: for round 2 of five,
  **four rounds out and four in**, sixteen presses, between matches. And what the odds said before each, which the page scores,
  is worked out again from another order.
- **After a loss** the page still says "8-0 or better makes Top 8". Someone at 0–1 has to work out what is left.

## Then

![The day: round 2 pressed, and mended below the rounds](pictures/round-mended.png)

1. **A round is pressed to mend it.** It stands in medium; the lines below, where the next round is written, say "Round 2" and hold its
   deck. A result pressed there keeps the round with it. `Keep it at 1–2` keeps the result and mends only who it was. **Two presses for
   a wrong result, three for a wrong deck.** The round pressed again is left as it was.
   Its number, its time and everything else said of it stay. The note's Undo puts it back whole.
   "Press a round to mend it." stands under the rounds until one is pressed.
2. **In the place of the line of the cut, what the record asks of the rounds left**: "Win all 4 left for Top 8." It is worked out by the
   same sum as "6-1 or better makes Top 8", which stands there until the first round is logged: "Win 5 of the 6 left", "Win all 3 left, and tie-breakers decide Top 8", "This record should make Top 8", "Play on, though this
   record will probably miss Top 8". A draw is counted as a loss, and that is said when there is one.

## What it touches

- `pages/prep/day.rs`, `pages/prep/mod.rs`, and a file of Rust's own, `neue-core/src/prep/still_asks.rs`.
- Nothing stored, and no lane. `neue-lanes/tests/coverage.rs` takes in pair A's law for files that are Rust's own, word for word, so
  the two branches meet without a clash but for the list itself.
- The day's compared pictures change one line and gain another, and what is under it moves down by it.

## How it is proved

- `neue-pages/tests/rounds.rs`: the round mended in its place with nothing else of it changed; another deck brings that deck's
  list and no other; pressed again or kept as it was, nothing is written; a round taken out while it is being mended is let go; Undo.
- `neue-core/tests/still_asks.rs`: the words at every step of seven rounds; and for 56 sizes of event and every record of each, what
  is asked can be won, and winning it is enough.
- Nine mistakes planted. One got through, a deck keeping the last one's list, and is tested now.

## What a stranger found

- With both lines on show, the cut had two answers: "6-1 or better makes Top 8, and some 5-2s on tie-breakers" over "Win all 4 left".
  After a round is logged there is the second alone. Tie-breakers are named only once they are what the record is down to.
- "Mend this round" showed only under a pointer, and they took the round out instead. The page says it now.

**Its critic** played whole events against the line, paired by score, tie-breakers as a coin (`tools/improve/cut_oracle.py` on
`improve/a-critic`). At the smallest sizes "makes Top 4 already" was wrong up to 11% of the time and "is short of" up to 7%, which could
send home someone who got in. The line is an estimate, so both sentences now say so, and neither tells anyone to leave.

## What it does not do

- A practice game cannot be pressed to mend it. The same way would do for it.
- It does not say what the odds are of the rounds still to come, only what they must be.
