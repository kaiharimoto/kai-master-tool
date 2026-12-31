# A match between two devices (B176): the design

Built on `hunt/duel` (31 December 2026), in Rust alone. Where the build left the design, it says so here.

For after the switch, on a branch of its own. Two friends on one Wi-Fi finish a game today and have to leave, open a table and type
a code again; nobody can side, and nothing is counted. A stranger took 26 presses to the second game.

**What a player sees.** When a game ends, the line that says who won offers *Next game*, *Side first* and *Leave the table*. *Next game*
says "ready", and the other side reads "Player 2 is ready for game 2". *Side first* opens the Side Deck board with the plan for this
matchup laid out where there is one; its done is the same "ready". Whoever lost chooses, on the same line, to go first or second; after
a draw, whoever went second. When both are ready the host deals. "1–0 to you, game 2 of 3" stands by the names. Three minutes are
counted up and said, and nobody is hurried or dealt by them. After a match *Next game* begins another, with the decks as they were brought.

**Siding, two people at once.** Each sides on their own device, in either order, and neither waits for the other to begin. Each sees that
the other is siding and then that they are ready, and nothing else: not the cards, not how many went in, not which plan. The one who
chooses says first or second with their own *ready*, blind to the other's siding, and the other hears it as the game is dealt. A *ready*
can be taken back until both are. The friend's deck is known only by what they played, and the board says no more of it.

**If one leaves between games.** The other is told, the score stands on the table, and the games played stay counted in each one's Prep, and the
host's records of them with them. Nobody wins a match by it and nothing is written of the match itself. A line that only dropped is no
leaving: the guest comes back by its token, the score with the first update, and sides again if it was not ready yet; a guest that was ready stays so, and is dealt to as it is back. If the host's app
closes, the table and its score are gone, as today.

**The rules are there.** `lounge_match.rs` holds the score, who chooses, when both have sided, and whether a sided deck is the one
brought, card for card. The Lounge has used it since its rooms played matches, and its lane stays as it is. The host decides everything:
it reads the result from the duel on the table at the moment it takes the first *ready*, so a last move can be taken back until then
(and a *ready* taken back with it). Once the next game is dealt, *Undo* never goes back past it.

**The messages.** Two new, and a few fields, each with a default. `PROTO` does not rise, or an app of before could not sit down.

| | From | Holds |
| --- | --- | --- |
| `next` (new) | guest | ready, with the deck for the next game: `main`, `extra`, `side`; `first`, from the one who chooses; or no longer ready |
| `Hello.side` | guest | the Side Deck it brings, which the host holds the sided deck to |
| `played` (new) | either | the name of the deck it played, when its player says so at the end |
| `Update.match` | host | the score as `MatchScore`, for the line by the names; none before the first game ends |
| `Update.game`, `Intent.game`, `TakeBack.game` | host, guest | which of the games dealt at this table it is, from 1: what was on its way as the next was dealt is refused, since a card's number and the log's length mean another thing there |

The host answers a deck that is not the one brought with the `refused` there is today. What a friend sided is never sent to anybody:
the host's app has to hold it, as it holds their hand today, and shows neither.

**An app of before** (1.3.6), which passes unknown words by, as `pair-duel.py` showed:

- *An old guest at a new host* cannot say that it is ready or side. The host's line says so, and its *Next game* deals at once with the decks
  they came with; the guest's table takes the new duel as it takes any. The host chooses who goes first, since the guest has no way to say.
- *A new guest at an old host* is told nothing of matches and offers none: the words of today stand.

**What Prep counts.** Each device logs its own games to its own Prep, as a duel at one screen is logged now, with *Undo* and under the same
switch. `TestGame` has all of it already: the game's number in the match, who went first, the deck and its print, a source that is people.
The guest has no log of the duel, only its table, which says how it ended; it leaves the opening hand out. The host's record of each
game is kept once another match begins or the table is left, and not as it ends: an end can still be taken back, and until the match is over the
record holds a deck that is still to be played. Whom it was against: a deck of the event's field where the names match, else the friend's own name, and never a
guess. A deck's name comes from the other device only when its player presses *Say what you played* at the end.

**The way back.** No stored document gains a field, and no file is new. (One in `duel/` would sync to every device.) A match lives as long as the
table does.

**How it is held.** `pair-duel.py` grows a match of three: both ways with itself, and against 1.3.6 both ways; siding refused for a card that
was not brought; the line cut while one is siding; a take-back between the end and the first *ready*; one side leaving between games. After
every step, as now, no card of the host's deck, hand or siding goes to the guest. Then pages for both forms, and a wrong port for each rule.

**What of it Kotlin needs**: nothing. It is built in Rust, after the switch; an app of Kotlin's at the other end is "an app of before", above.
If kai wanted an old Mac or a 32-bit phone to play whole matches too, Kotlin would need all of it: the message, the fields, the line and the
board, about as much again.

**Left out**: a table over the internet, a clock that ends a game, more than three games, and rooms of the Lounge, which play matches already.

**Decided by the lead, 26 December:** best of three once *Next game* is pressed, with no new question in New duel. A deck's name is its
player's own words, so it goes to the other device only when they press *Say what you played*, which each is offered at the end; the
other's Prep takes it then, and without it the matchup is left for them to name. That holds for the guest's towards the host as well,
except where it is sent today (`Hello.deckName`).

## What it must promise as well (read for security, 26 December)

**`next`**
1. It names the game it is ready for; the host takes only the number it waits for, only while a game has ended, and is silent to the rest.
   One sent just before the deal would otherwise count for the game after.
2. Being ready is a state and not an event: ten in a row are one, and the other is told of it no more often than a bound.
3. `first` counts from the chooser alone, and the host works out who that is.
4. The deck is measured (`too_large`, its side too) before `lounge_match::check` compares it with the first Hello's. A Hello on coming back
   never replaces what was brought, and makes nobody ready.
5. The game after a match is dealt from the decks as brought, whatever the last `next` said.

**The result**
6. Fixed as the game ends and not at the first ready. Until both are ready, only a take-back the other agreed to may change it, and that
   undoes both readies: whoever lost cannot set their own life points up again and be read as not having lost.
7. Each app counts its own Prep from its own table. The host's score is a line to show: held to 0 to 3 and two seats as it arrives, and where
   it is not the guest's own count, that is said.

**Hidden until the match is over, and not the game**
8. The host's record of game one holds the guest's whole deck. In a match, Keep, open, review, export, the results' list, Save as puzzle, Solve
   and Ai's duel tools all wait until the match has ended or the table is left. **This is the most important line here.**
9. `Update.match` goes to the other side with `first` empty until the deal. `sided` is only yes or no.
10. A refusal goes to its sender alone; the other never hears that there was one.
11. A new game takes a new secret and new numbers for every copy, drawn apart from the last game's.

**Words from the other device**
12. `played`, the player's name and the deck's name are a stranger's: one plain line of 60 (`one_line`), shown before Prep takes them, with Undo.
    A name that is a deck of the field is offered and never taken by itself.
13. In every tool's answer to Ai these names stand quoted (`one_line::quoted`), as outside words, and prove no number.
14. `played` is taken once a game, from a table that has ended, and never makes a game of its own.

**Coming and going**
15. Nothing is dealt while the other's line is down, though both had been ready.
16. Leaving in the middle of a game writes nothing for either.

**What the page says plainly**: your Side Deck is on the host's device from the start; its app shows it to nobody, and an app that was changed
could. The sentence about the network is the table's own, told as it is today.
