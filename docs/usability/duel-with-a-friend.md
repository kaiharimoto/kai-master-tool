# A duel with a friend on another device

**The goal in a player's words:** "Let me play my friend, each on our own machine."

Walked in Neue 1.3.0 for Linux by me, with two copies on one machine joined through its network.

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

## The least change

**Built in Rust on this branch**: A is said first ("A duel on two devices on the same Wi-Fi…"), the one who joins is "Player 2"
unless they typed a name (B), the empty box says "The code on the other device" (C), and E.

Still to do:

- **D**: both settings under "More…", with what they are now in a line: "The table waits for you when they activate a card."
- **A friend at home.** Nothing a stranger can set up does this today. The rooms of the Lounge do it once a table can be reached
  from outside, which needs a service in the middle, paid for by someone. **That is for kai**: until it is decided, A friend
  says plainly that it is for the same Wi-Fi.
