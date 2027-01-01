# Three forms, not built: 56, 57 and 111

What each would be, what I advise, and what kai has to say. Read on the second joined tree; nothing of them is in the app.

## 56. The takeover waits for somebody to watch it

**Now.** After the fifth answer she breaks in a second and a half later, whoever is there (`Takeovers::answered` and `tick`, `chessy/takeover.rs`). It happens once
in the life of an installation, so whoever was in the kitchen has missed it: they come back to her question with no idea what it is about.

**Advice: it waits, and somebody is there when the window is looked at and was touched in the last minute** (`Ambient::awake`, the minute after which her face rests). I had written ten, for
whoever reads without a touch; critic A showed that whoever asks and goes away is then still counted as there, which is the fault itself. Otherwise what is due stays due, and she comes a second
and a half after the first touch of whoever is back, not at the touch itself, so that their press is theirs.

- **What ends the wait** is what ends it today: something asked of Ai (`asked`), and she is counted again at the next answer. Closing the app loses nothing either:
  the count is stored, so the next answer brings her.
- **While it waits nothing wakes the app.** `wakes` gives the due time only while somebody is there; the next input asks again. That is the one thing easy to get wrong.
- `/takeover`, typed by a person, plays at once as it does.

**Proof.** With a hand clock: nobody there, an hour passes, nothing is drawn and nothing is due; a touch, and she begins 1.5 s later; a window minimised; a question asked first; an answer of four minutes
to somebody who left. **Size** S: one file and its tests, no kept picture, nothing stored. **kai says** only yes or no: it changes when she comes.

## 57. A tablet held upright takes the phone's pool dock

![A tablet held upright, today and with the dock, its rail where it was; and a folding phone opened out, the same two](pictures/tablet-upright.png)

**Now** (left, 800 × 1280 dp): the deck ends at two fifths of the height and the rest is empty, while the pool is a layer behind *Show cards* that lies over the deck. So a deck
is built by going back and forth, on the screen with the most room for both. Beside it the same
window with the dock and with its own rail and bar, as it should be: the whole deck as large as today, and three rows of the pool under it. The smaller two are a folding phone opened out, 673 × 841 dp: there the deck gives up a fifth of its size,
and one row of the pool is in sight. It is a trial drawn from a scratch copy of the code, and nothing of it is in the app.

**Advice: yes, in the builder alone.** The dock takes a tablet that is taller than wide and whose pool would be a layer (`pool_layer`, `layout/pane_budget.rs`). Everything else
stays the tablet's.

- **Not by calling the tablet a phone.** `Form` is asked in some two hundred places: a phone has tabs at the bottom, a sheet for Ai, no crews. The frame of the builder alone
  (`Frame::of`) chooses the dock, and the builder's own questions, now "is it an upright phone", become "has it a dock".
- **The rail stays** at the left, and the bar at the top with its own words, as drawn.
- **The cards** in the dock are as large as in the tablet's pool, not a phone's five or twelve across.
- **The card read** goes into the dock's *Details*, as on a phone. *Groups* too.
- **Ai's panel** stays where the tablet has it. While it is open the deck has the room it has today.
- **Where the dock stops is the device's own** and is stored already (`phoneDockStop`). Nothing new is stored.
- **A folding phone opened out** is a tablet here, nearly square. Taller than wide and too narrow for the pool beside the deck, it gets the dock too. Drawn now: it is worth it there as well, and less than on a tablet.

**Proof.** The dock's tests asked of 800 × 1280 and 673 × 841 as well; turning the tablet with a card in the hand, a search written and the dock pulled; letters at 200 %; and
new pictures, for no kept picture shows the builder on a tablet upright. **Size** M. **kai sees it first**, in this picture, and best on a tablet.

## 111. From an empty builder to a first game

**Now.** An empty deck says how a card is put in, and "1 issue". It does not say that a deck need not be begun from nothing, a finished deck has no word for playing it, and at the
table nothing says that cards are moved by hand. Those are the places where the two strangers of 25 December hung.

**Advice: three small things, each able to come alone, in this order.**

1. **The sentence at the table.** "You move the cards yourself. Neue keeps the zones and the count, not the effects." As the first line beside a table for one, until the first
   move of a card, then gone. It comes at every such table and needs nothing remembered: a field that says "seen" would be one more thing to store and to sync. It is not said
   where *Cards you've used play themselves* is on, for there it would be untrue.
2. **_Test hand_ beside the deck.** From the fortieth card of the Main Deck on, after the word on its legality, legal or not: who tries a deck out does not ask that first. It does what *Test hand* on the Duel page does, and comes back to the same deck. On a phone the bar has no room for it at 360 dp: there it is the first row of *More…*. At
   a desk it is the first to go into *More* when the bar is narrow.
3. **Words over an empty deck**, in the Main Deck's place, under how a card is put in: *Import…* always, and *Start from a deck…* where the library holds one; it opens a copy, never the deck itself. They go with the first
   card.

**What I do not advise: decks of our own to start from.** For somebody with nothing *Start from a deck…* has nothing to offer, and that is who the entry is about. A list shipped with
the app names real cards, grows old with every banlist, and is a choice of somebody's taste. Tournament lists are fetched by Ai's tools alone, and a stranger has no model on the first day.
So the empty library gets *Import…* and beside it *From nothing…*, which opens the help's page of that name: whoever has no deck at all is helped by that one, and not by *Import…*.

**Proof.** The words at 360 dp and at 200 %; *Test hand* at 39, 40 and 61 cards; the sentence gone after one move, and back after undo to the start; then the walk again with somebody who has not
seen the app, which is the only proof that counts. **Size** S, S and S to M. **kai says**: whether the sentence may stand at every table for one, and whether a beginner is ever offered a deck that we chose.

## In which order

56, then 111's first two, then 57. The first is the smallest and mends something that happens once and cannot be had again; 57 is the largest and helps the fewest people.
