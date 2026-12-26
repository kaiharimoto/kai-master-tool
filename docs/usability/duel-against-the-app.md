# A game against the app

**The goal in a player's words:** "I have a deck and nobody to play. Let me play the computer." No account, no money.

Walked in Neue 1.3.0 for Linux, 1600 by 1000, from the Builder with a deck open. **A stranger does not get through.**

## The steps today

| # | Step | What a stranger sees |
| --- | --- | --- |
| 1 | Press `01 Builder` | Nothing says that the title is the menu |
| 2 | Duel | |
| 3 | New duel… | "Where: On this screen, Host on the network, Join a table, The Lounge". The computer is not among them |
| 4 | Shuffle and draw | The other seat already has your own deck |
| 5 | Table… | Twenty rows, most of them about how the table looks |
| 6 | Ai and combos… | |
| 7 | Player: Search | The other choice is Ai, which needs an account. "Search" does not say "an opponent" |
| 8 | Takes its seat's turns by itself: On | Off at first, so the opponent sits still |
| 9 | Esc | |
| 10 | Table…, Only this seat's eyes (two presses) | Until then the opponent's hand is face-up |
| 11 | Throw the dice | |

Twelve presses for someone who knows all of it. My own first walk took about twenty-five, and I knew there was an answer.

## Where someone gets stuck

| | What happens | How bad |
| --- | --- | --- |
| A | New duel never offers the computer. It offers "Or watch Ai play Ai", which is another thing | Stops them |
| B | The setting is on the table, after the duel has begun, under a name about combos. At a one-player table the row for it is not there at all | Stops them |
| C | "Search" names how it works, not what it is. The words under it (engine moves, guesses, a decision) are for its maker | Stops them |
| D | **The opponent's hand is face-up**, because one screen starts as two people sharing it | Spoils the game |
| E | **With a modern deck it hardly plays.** Only cards whose effects have been written as code are used, and writing them needs Ai. In a deck of mostly effect cards it passed both turns I watched. With a deck of plain monsters it summoned, and attacked directly when I had nothing in the way | Spoils the game |
| F | Nothing says E before the duel or during it. A passed turn looks like a fault | Stops them |
| H | Once set, it stays set: a later duel meant for two people had the app in the other seat, and nothing said so | Slows them |
| G | Its moves are logged with "(Shortcut, unverified)" | Small |

E is not a matter of layout. **It decides whether this can be offered to the public at all**, so it goes to kai (below).

## The least change

1. **New duel asks who you play, first.** Four words in one row: `Test hand  Both sides  The app  A friend`.
2. **The app** shows two decks and one more line, worked out from the deck chosen for it:
   - every card can be used: "The app can play every card in this deck."
   - some can: "The app can use 12 of the 40 cards in this deck. It summons and attacks with the other monsters, and leaves
     the other Spells and Traps alone."
   - none can: "The app can only summon and attack with this deck. For a real game, pick another one."
3. **Choosing it sets what it needs**: the app sits across from you, takes its own turns, throws its own dice, and its hand
   is face-down. Nothing on the table has to be found.
4. **At the table** the seat is named "The app". When it ends a turn without a move, the log says "The app has nothing it can
   play", never nothing.
5. *Ai and combos* keeps its settings for the person who wants them. "Search" there becomes "The app itself, no account".

```
New duel

Who you play
Test hand   Both sides   The app   A friend

Your deck                                Its deck
Made-up Lanterns…                        Made-up Herons…

The app can use 12 of the 40 cards in this deck. It summons and
attacks with the other monsters, and leaves the other Spells and
Traps alone.

How hard it thinks
Quick   Strong

                                         Cancel   Shuffle and draw
```

Steps then: title, Duel, New duel…, The app, Shuffle and draw, the dice. **Six, from twelve.**

**For the person who knows the app:** hosting and joining stand one press deeper, under A friend. The last choice is
remembered, so someone who always hosts finds it as they left it.

## For kai to decide

**Should the public version offer a game against the app before it can play real decks?** Recommended: offer it only with
the line in 2, and ship two or three simple decks whose every card is written, so that a newcomer's first game is a real
one. The other way is to leave it out until the library of effects is larger. It should not ship as it is: a stranger's first
game would be against an opponent that passes.

## Where it stands

- The four words, the test hand, both sides and a friend can be built in Rust now ([a test hand](test-hand.md)).
- The app's own seat is not in Rust yet (R7.8). Until it is, "The app" is left out of the row there.
- Not yet tried by a second stranger.

## A stranger's duel, 25 December

The Rust app over the base 330065ae5, on the desk, with no network and no account. Someone who plays at a kitchen table and never on a computer. A friend's deck of made-up
cards was open. They were told only that "you can play against it too".

**16 presses until the app was the other player, 56 to the end, won 8000 to 0 on turn 8. The app drew and passed on all four of its turns.** "It never played a card, so there was
nothing to beat."

| | What happened | How bad |
| --- | --- | --- |
| A, B, C | As above, still so. The first try was *Across the table*, then *Or watch Ai play Ai*. *Search* was tried only because the page for two of them says "the app's own, no key" | Nearly stopped them |
| New | *Takes its seat's turns by itself: On* opened *Setting up Ai*, which asks for an account and never says that a player without one is there. "I was close to giving up" | Nearly stopped them |
| New | *Not now* there leaves the setting On | Small |
| D | The app's hand lay face-up all game, and the log named each card it drew | Spoils the game |
| E, F | No card of the deck has its effect written. The app's monsters were ones it could not summon by the rules, so it did nothing, and said nothing. At *Strong*, "it plays its best" | Spoils the game |
| New | ATK, DEF, level and type are not beside a card in the hand: only its name, its text and its picture. "I summoned blind" | Slowed them |
| New | *Write its effect … 30,000 tokens … your provider's pricing* stands under every card. "It looks as if it wants money" | Slowed them |
| New | A direct attack is three presses and then *Apply*. They did not expect the last | Slowed them |
| New | "Q resolves", "you hold priority", "Player 2 passes — (Shortcut, unverified)" | Slowed them |
| New | Nobody is told which of Player 1 and Player 2 is the app | Small |
| New | The arrow of an attack covers the life points it changes, and stays | Small |
| New | *Cancel* on the page for two of them closes the whole of New duel | Small |

**What went well:** Undo, the log, the table drawing for them, "their life points for a direct attack", and how fast the app answers.

**About this walk:** the made-up deck was harder on the app than a simple real one. Its monsters have the levels of their numbers, and none of its Spells and Traps does
anything. A deck of plain monsters was summoned with, above. A modern deck whose effects nobody has written is as this one was.

## The app as one of the four, and a stranger on a phone

Built in Rust on `usability/practice` (277ad705f and after), from *The least change* above. New duel asks who you play. **The app** hides its hand, takes its own turns
at a pace that can be watched, and says when it can play nothing. Its deck is counted: every card, some, or none. The engine never touches a card whose effect nobody has
written, so where that is most of the deck the app is given **Plain monsters**: forty Normal Monsters, the strongest the pool has that need no Tribute, and two that need one.
Nothing new is stored, and nothing is shipped: the deck is made from the person's own pool. *Both sides* puts it away again.

**A second stranger, 25 December**, on the desktop's window made a phone's (360 by 800), with no network and no account:

| | Before (desk) | Now (phone) |
| --- | --- | --- |
| Presses until the app is the other player | 16, and nearly gave up | 7, no wrong turn |
| What the app did | drew and passed, four turns | summoned, attacked where it paid, tributed for a stronger monster |
| How it ended | won 8000 to 0 | lost on turn 16, after 105 presses |
| Again tomorrow? | "Not against the program" | "Yes, probably one more" |
| A second duel | not tried | began at once, with every choice remembered |

What they met, and what came of it:

| | How bad | |
| --- | --- | --- |
| No ATK, DEF or level anywhere on a phone's table | Slowed them most | Mended here: a line in *Read it*. The desk's panel stays without, which kai asked for |
| The app's turn was over within a second. "I only see the result" | Slowed them | Mended here: *Slow*, 900 ms a move. Not seen by a stranger yet |
| *Read it* left the card's menu open behind it, and the next tap banished a card | A shock; Undo mended it | A fault, B1034, both apps |
| The end of a card's text could not be reached | Small here, and worse with a real card | A fault, B1033, both apps |
| The app never attacks a face-down monster | "You could stall it for ever" | B1035, open: it cannot see the card, and guesses nothing about it |
| *Both hands face-up* in the Table menu shows the app's hand | Said as wrong | Left: it is the person's own table |
| The app's cards can be moved by hand | Said as wrong | Left: the table is played by hand, for both seats |
| "Shortcut, unverified" after each of its summons | Small | Open |
| "Turn 17", "End turn" and "Your move" after the duel is lost | Small | Open |
| The first screen says nothing of playing: Duel is under *More…* | Small | Open |

**About this walk:** the friend's deck was given ordinary levels this time, and the pool fourteen plain monsters. The app's cards had no pictures, so five of them looked alike.

## A stranger at *Slow*

25 December, on the desk, after the walk above. *Slow* waits 900 ms before each of the app's moves, and its turn begins with a pause of its own. The gaps in the
duel's log were read first, to be sure the build had it (908 ms).

**7 turns, won 7800 to 0.** They could say after each of the app's turns what it had summoned and which card had attacked which. That was what the stranger on the phone
could not do.

| | How bad | |
| --- | --- | --- |
| A second attack declared before *Apply* drops the damage of the first, and nothing says so | Cost them a battle's damage | Open. The table is played by hand, so nothing is owed until *Apply* is pressed; the words for it are missing |
| *End turn* pressed twice loses a turn, and Undo could not bring it back | Spoils a turn | B1160 |
| The app summons a 1050 in Attack Position before an 1800, never Sets a monster, and trades its best card for nothing | "Again tomorrow? No, not against this opponent" | B1035 |

So the pace is right, and what is left is how well the app plays. That is the search's own, and waits for its mends after the switch.

## On a phone, in the app as it is (base bc39cd54b)

26 December: the same stranger, upright, without the redesign above. They had the guide to a duel at one screen, and a friend's word that the app can play and "is called Search".

**23 taps and 5 scrolls until the app was the other player**, nine of them wrong turns; 7 taps with the redesign. "Without the word *Search* I would have given up at New duel."
They stopped on turn 10, ahead 7250 to 3850, and would play again.

| | How bad |
| --- | --- |
| **Longest halt:** New duel never says that the app can play. The way is an ordinary duel for two, then *Table…*, *Ai and combos…*, *Search*, and *Takes its seat's turns by itself*, a screen further down and Off | Nearly stopped them |
| *Ai and combos* fills the phone and has no word to close it. Android's Back does, but my window had none to press: they left by *More…* | Slowed them |
| *Cancel* on the page for *Ai plays Ai* closes New duel, and the deck chosen is forgotten | Slowed them |
| **After Undo into the app's turn it stood still, and nothing said why** (B1160): "Search waits for you" is at the foot of the log, and on a phone the log is shut | They thought it had stopped |
| The app's turn is over within a second at *Watchable*. The log tells it well | Slowed them |
| The app's hand lies face up until *Only this seat's eyes* | Spoils the game |
| No ATK or DEF on the table or in *Read it* | They attacked blind |
| "About 30,000 tokens … your provider's pricing" under a card | It frightened them |

**Went well:** Undo of one's own move, the box that applies an attack, the log. All but the fourth row are answered by the redesign or by the first two walks.
