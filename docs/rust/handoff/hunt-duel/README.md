# A match, in pictures

Drawn by the app itself, with made-up cards, decks and names. Two tests draw them again:
`NEUE_SHOTS_OUT=<folder> cargo test -p neue-pages --test duel_net --test duel_own_match as_it_is_seen`.

## A match between two devices, between two games (B176)

`match-between-desk.png` (Ash, who won the first game) and `match-between-phone.png` (Robin, who lost it)

- The end of a game says who won it, the score and which game is next; the same score stands beside the other player's name.
- Who lost chooses to go first or second. Either may side first, each on their own device, and neither is told what was sided.
- The next game is dealt once both have pressed Next game; until then each sees that the other is not ready yet.

## Where Prep shows them (B176)

`match-prep-desk.png` (Ash) and `match-prep-phone.png` (Robin), under Prep, Practice, after two games

- Each device counts its own games: two won at the desk, the same two lost on the phone, each with its turn and its game number.
- They count as games between people, for the deck each player brought; a card sided in does not make another version of it.
- The other is written by their name, or by their deck once they choose to say it: Robin has, so Ash reads Lantern Parade.

## A match at one table (105)

`one-table-between-desk.png` and `one-table-between-phone.png`: both players at one screen

- The end of a game says who won it, the score and which game is next. Undo takes the ending back.
- The player who lost chooses who goes first, and the other may be put first instead.
- Side first opens both decks to side; where a deck has a plan for this opponent and turn, the line says so and it is laid out.
