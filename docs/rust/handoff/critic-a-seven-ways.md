# The seven ways of a stranger, once more

1 January 2027, critic A, on `7d3ab1a037`: a new home with sixty made-up cards, a window of 1440 × 900 and one of 360 × 800 laid out as a phone,
no way out to the internet. A *press* is a click, a tap, a key or something typed. I know the app, so a count is the shortest way somebody would find
by reading the screen, not what a real stranger needs; the counts beside it (*before*) are a stranger's, from
[the laid tree](../../usability/strangers-on-the-laid-tree.md) and [the joined one](../../usability/strangers-on-the-joined-tree.md). So a small
difference says nothing. What stops somebody does.

## At a desk

| | Before | Now | | What still stops somebody |
| --- | ---: | ---: | --- | --- |
| 1. First launch, a friend's list in, its name | 10 | 5 to 6 | better | The line of greeting is reported as a card "Not found". *Next* stands at another place on each page |
| 2. Opening hands, one played to the next draw | 10 | 7 | better | On an empty page *Replays…* stands first and the press one wants last |
| 3. A duel of both sides | two presses did nothing | plays through | better | **After *Concede the duel* the next game is not offered** (below) |
| 4. An event, its opponent and siding | 30 | 13, and 6 for two cards out and two in | better | **A date typed on a click goes behind the one that is there**: "2027-01-1523 January 2027" |
| 5. A guide written by oneself and shared | 2 with Ai, 4 to share | 4 to write, 2 to share | the same | A link asks for "a place of your own at GitHub" and nobody says how to make one. *Edit paragraph* opens with no caret in the text |
| 6. Ai, to a first answer | 9 | 7 | better | Nothing. Undo is one press. After it *Cost…* reads "28k", for a model that costs nothing |
| 7. A friend in the Lounge, host | never walked | 9 to a Lounge that is open, 7 more to the dice | works | **Three things**, below |
| 7. The same, the friend | never walked | 10 to the dice | works | A list of cards from a message is refused |

## On a phone

| | Before | Now | | What still stops somebody |
| --- | ---: | ---: | --- | --- |
| 1. First launch and a friend's list in | 5 | 4 | the same, good | |
| 1. A deck from nothing | 40 | about 44 (14 cards, three double taps each; I did four and counted the rest) | the same | The pool is half a row high until *Pool* is pressed, and there nothing says how many cards the deck has |
| 2. Opening hands | 19 | 6 | much better | |
| 3. A duel of both sides | not counted | 9 to the first turn | plays through | The same as at the desk, and here the menu is the way to concede |
| 4. An event | 23 | 16 | better | The date, as at the desk. **After the number of players the rounds come and push the field's box away from under the finger**: "Heron" went nowhere, the second time in two walks. "Count long matches as losse" is still cut |
| 4. Siding, one out and one in | not counted | 4 | good | |
| 5. A guide | 8 with Ai, 7 to share | 4 to write, 2 to the choices of Share | better | |
| 6. Ai, to a first answer | 19 | 8 | better | It stood on a computer, so the page on another computer's server, the worst of the day in December, was **not** tried. The chat goes as the deck is changed; what changed and *Undo* stand there, for four seconds |
| 7. A friend, in a phone's browser | never walked | 10 to the dice | works | As at the desk |
| Dark | 4 | 2 | better | |

Nothing closed, froze or was lost. A duel of one's own was there again after the Lounge and after the app was closed.

## What wants a number

1. **The next game is not offered after *Table… › Concede the duel*.** New duel, Both sides, throw the dice, choose; *Table…*, *Concede the duel*. "Player 1 conceded" stands
   there, and "1–0 to Player 2, game 2 of 3", *Side first…* and *Next game* do not, however long one waits, until something else is pressed. Typed as `/concede` they are there at
   once. By reading: the row in `pages/duel/bar.rs` runs the line and the page's `after` is not asked. The tests press *Table* once more after the loss, which hides it.
2. **Nobody can come in, and it says friends can.** With no tunnel and *Local network* off, which is how it is set at first, the Lounge says "No tunnel token yet: friends can only come in
   on this network". They cannot: the door answers this computer alone. `lounge/center.rs`, `start_tunnel`, does not look at the setting. Words: "Only this computer can open it yet. For friends in
   the same house turn on Local network; for everyone else set up the tunnel." And the setting takes effect only when the Lounge is closed and opened, so a press that does both would be right there.
3. **A friend's list of cards as text is refused in the Lounge** ("Paste a code that starts ydke://"). The app itself takes it in one press, and the friend's message is where most decks come from. The host has the cards.

## What only wants a word or a small mend

| | Owner |
| --- | --- |
| The date's box takes its text on a click, as the event's name does | usability |
| The rounds keep their line before there is anything to say, so the field does not move | usability |
| *Edit paragraph* opens with the caret in the text, as the first chapter does | r62-book |
| "28k" in the place of *Cost…*: for a model of one's own say nothing until it is nearly full, and then "Nearly full" | hunt/ai |
| Ai's *Undo* on a phone stands eight seconds, not four: nobody's finger was on it when it came | hunt/ai |
| "**Your move** · Catch up · Say something to Ai" at a table where no Ai is set up | improve-a |
| *Settings →* in the Lounge's window opens Settings at Display; it is meant for Lounge hosting | r712 |
| "No decks here yet: bring one in Your decks", said to the host, who has no *Your decks*: theirs is *Bring a deck* above | r712 |
| "End it in the room's page (Lobby) to play again", said to the host, who has no *Lobby* | r712 |
| "Host (host)" for somebody who has given no name | r712 |
| In a low window of the friend's the chain says "1 M…" and not that Q resolves it: after the host's Pass nobody says what comes next | r712 |
| "The page could not be opened: xdg-open: No such file or directory (os error 2)": say the address, to copy | r712 |
| The count of the deck beside *Pool* on a phone | improve-a |

**Good**: pasting a message; the day's six presses to a second hand; "Which of these is you?"; "What it costs: Nothing."; *Share the guide*; both people at the Lounge's table without being told where to go, and "Robin waits: respond, or pass" in the same words on both sides.

**Not tried**: a real phone, its keyboard and its clipboard; Ai on another computer from a phone; the tunnel; Google's key; the docs in `docs/help`, which improve-a walks.
