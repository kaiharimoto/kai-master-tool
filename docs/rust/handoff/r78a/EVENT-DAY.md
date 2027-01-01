# A day at an event on a phone: three questions for kai

What is left of LATER 76 (r78a, 1 January 2027). Nothing here is built: the pictures are drawn by the app at 360 × 740, with a made-up event, and what is new in
them was a change made for the picture and thrown away. The rest of 76 is in the joined tree: the rounds first, the siding plan from a round, its clock, the list alone.

## 1. On the event's day, where does the app open?

Between rounds a phone often ends an app that is out of sight. Opened again, Neue stands on the Builder, and The day is a tap on *Prep* away.

![Now, A and B](event-opened-again.png)

- **A, my advice:** on the day of the event you prepare for, a phone opens on The day. On every other day it opens on the Builder, as now.
- **B:** it opens on the Builder and says once, with a way there, that the event is today.
- **Or as now.**

Nothing is stored for any of them. A computer and a tablet stay as they are.

## 2. Who the round is against: kept when the phone ends the app?

Chosen before the round, for the siding plan, it is gone if the phone ends the app during it. Then the round is written down against "Unknown", unless you choose again.

![Chosen, and after](event-opponent.png)

- **Yes, my advice:** it is there again until the round is written down. Nothing new is seen.
- It would be kept in a small file of its own, on this phone alone, so Prep's stored list and your other devices do not change.

## 3. A bye?

There is no way to say one. Written down as 2–0 with nobody chosen, it reads *Unknown*, and it is counted as a round the odds had called at 50 %.

![Now, and with Bye](event-bye.png)

- **Yes, my advice:** *Bye* stands after *Time*. It counts as a win in the record and as a round, and in nothing else: not in the odds' score, not in a win rate, not in
  the ledger.
- On a phone 360 wide it takes a line of its own, so *Siding plan* and *Round clock* go 48 lower and, on the smallest phones, below the edge.
- It is stored with the fields there are: a win whose reason is a bye. Today's app would show it and count it as a win everywhere. So it waits until the way back to
  that app is closed.

## For whoever builds it

1. `Shell` begins at `PageId::Builder` (`neue-pages/src/shell/mod.rs`). Prep chooses The day by itself on the day already.
2. `Prep::against` lives in memory alone (`neue-pages/src/prep.rs`). Held by a case in `neue-host/tests/killed.rs`.
3. `RESULTS` and `record` in `pages/prep/day.rs`. To be left out of: `backtest::rounds`, `test_stats`, `matchup_ledger`, and what Ai reads of the games
   (`matchup_check`, `proposals`, `tools/prep.rs`). That list is from a search by name, not followed to its end. How Kotlin's app shows a reason it does not know was
   not looked at. A debrief in Present lists the rounds too.
