# A duel with a friend on another device, and practising a matchup

**The goal in a player's words:** "Let me play my friend, each on our own machine. Best of three, and I want to know how the
matchup is going."

**Start here.** Three faults stop two friends from practising a matchup on two devices, in 1.3.0:

1. **There is no game 2.** Both leave the table, one opens it again, reads out a code and the other types it: about nine presses
   between them (four and five), after every game. A best of three needs that twice.
2. **Nobody can side.** Games 2 and 3 are most of a match, and here they are played with game 1's decks, unless each player
   changes their deck in the Builder by hand and changes it back afterwards.
3. **The finished game is not counted.** Prep said 0 games. Each player has to log every game by hand, or their chances at the
   event never learn from it.

Walked in Neue 1.3.0 for Linux by me, with two copies on one machine joined through its network, from the code to the end of
one game. Then one game at one screen, to its end.
A stranger, an agent that saw only the two windows, then played a friend on the Rust version of this branch.

| | Steps |
| --- | --- |
| The one who opens the table | 5: the title, Duel, New duel…, Host on the network, Open the table |
| The one who joins | 6: the title, Duel, New duel…, Join a table, the code, Join the table |

It connected the first time. The code is short, can be read aloud, and is taken without its dashes and in small letters.

## Where someone gets stuck

| | What happens | How bad |
| --- | --- | --- |
| A | **It works only on the same Wi-Fi**, and that is said after the table is open, in the third line beside the code. A friend at home needs The Lounge, which asks its host for an address of their own on the internet | Stops them |
| B | **Both are "Player 1".** The opening roll reads "Player 1, to throw. Player 1, to throw" | Slows them |
| C | The box for the code holds an example that looks like a code already typed | Small |
| D | "Response windows" and "Pass by myself after" stand before the code, for both players | Slows them |
| E | New duel says there "Both decks are shuffled and five cards drawn each…", and nothing about two devices | Small |
| F | **There is no second game.** When one ends, nothing offers another. New duel shows the old table's code and Close. For game 2 both leave the table, and it is opened and joined again | Stops a match |
| G | **Nobody can side** between games at such a table. Each would change their deck in the Builder by hand and change it back after | Stops a match |
| H | **The game is not counted.** It ended with a winner and a record was kept, but Prep's Practice said 0 games. It has to be logged there by hand, as if it had been played with paper cards | Work done twice |
| I | At a table for two devices nobody draws for the turn. At one screen the card is drawn for you. Nothing says which it is | Slows them |
| K | **When the host leaves, the other player is not told.** Their table still says Online. They learn it from "Not connected to the table" when they next press a card | Slows them |
| J | With B, the end reads "Player 1 conceded: Player 1 wins the duel" | Small |

### The stranger, in Rust

| | Actions, both players | |
| --- | --- | --- |
| Open a table, join it, and throw for who goes first | 16 | **No wrong turn.** "Told me exactly what to do" |
| Two turns, a move taken back, and giving up | 15 | |
| The second game | **26**, and "I would have given up" | Eleven at the shortest, to the new deal |
| Ending it | 2 | The friend is told nothing |

So the way in holds up. What comes after it does not. New from this walk:

- **The friend types the old code again, presses Join, and nothing seems to happen.** It did work: they were back in their seat at the
  game that had just ended, and nothing said so. **Mended in Rust, with a test**: a note now says that this game is over, and that
  the host opens a new table for the next.
- The friend is told to "Join again with the same code", but a table opened again has a new one.
- **A take-back is asked for before it is known to be possible.** The other player is asked, says yes, and only then the app says "The
  last move is not theirs to take back". The one who asked is told nothing. **Mended in Rust, with a test**: the word is quiet, with
  its reason, until the last move is yours. The question should also name the move.
- After a mid-game leave the friend's table still says Online, with the other's turn running.
- Concede stands beside Leave the table, and neither asks first.
- The code's `C000` cannot be read aloud: nought or the letter?

### At one screen

It does better. When the game ends, a line says "New duel starts another; Undo takes it back", and a note says "Logged to Prep: a
loss against …" with Undo. What was wrong:

- The game was logged against "… (the builder)", the words New duel tells the open deck by. Mended in Rust, with a test.
- **The app played the other seat without a word**, since it had been told to in an earlier duel. New duel should say who sits
  there each time ("Who you play", [a game against the app](duel-against-the-app.md)).
- Game 2 is New duel again, two presses. Nothing asks whether either side wants to side first, and every game is logged as game 1.

## The least change

**Built in Rust on this branch**: A is said first ("A duel on two devices on the same Wi-Fi…"), the one who joins is "Player 2"
unless they typed a name (B), the empty box says "The code on the other device" (C), and E.

Left as a design, and the one that matters most for practising:

- **When a game ends, its line offers what comes next**: `Next game  Side first  Leave the table`. Next game deals the same two
  decks again at the same table, and the loser chooses who goes first. Side first opens the Side Deck board against this
  opponent, with the plan already laid out where there is one, and the count and the three minutes of a real match.
- **The match is counted by itself**: "1–0 to you" stands beside the names. At the end a note says "Logged to Prep: 2–1 against
  Made-up Herons" with Undo, where the friend's deck is one of the event's field. Where it is not, it asks who they were.
- **The draw is the same at every table**, and the phase says "Draw a card" until it is done.

This is a slice of its own: the two devices need a message for "another game" and one for "I am siding". The rounds of the
Lounge already know a match, and what they use may serve.

Still to do:

- **D**: both settings under "More…", with what they are now in a line: "The table waits for you when they activate a card."
- **A friend at home.** Nothing a stranger can set up does this today. The rooms of the Lounge do it once a table can be reached
  from outside, which needs a service in the middle, paid for by someone. **That is for kai**: until it is decided, A friend
  says plainly that it is for the same Wi-Fi.
