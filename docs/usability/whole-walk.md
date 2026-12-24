# From the first launch to Ai, on the rewrite

The rewrite as it stood at `fe9810249`, a release build, 24 December 2026. One walk from an empty profile on the desk (1600 × 1000), then the
same jobs in the app's own phone preview (390 × 780). **I walked it, not a stranger**: this session knows the app, so the actions counted are
the shortest I found, and a newcomer takes more. What strangers did is in [the first hour](first-deck.md), [the test hand](test-hand.md) and
[the event](event-field.md), and none of it is repeated here unless it is still so.

## The jobs

| Job | Desk | Phone | What happened |
| --- | ---: | ---: | --- |
| First launch, a deck file in, on to the builder | 5, and the file window | not walked: the preview opens past the setup | Later is at the top right, on a step 3 of 11. "Imported 70 cards" is said in the far corner |
| A deck begun: four cards in, a name | 9 | 1 a card | Right to the first press. The name was still there in Decks |
| A test hand | 3 | not walked | "Test hand" stands on the empty page |
| A practice game: two decks, the roll, a summon, the turn passed | 11 | 5 to the hand, on a duel dealt at the desk | It plays. **The hand was missing, see 1** |
| An event: name, tier, players, deck | 8 | read only | The rounds and the record the cut needs came at once |
| A practice game logged | 3 | found, not logged | Undo is offered |
| A guide's first chapter | 1 | 2 | Opened where the desk had stopped reading. Writing one is not in this version, and it says so |
| Ai with a model on this computer | 9, on `1d886ee9e` | 10 | A sentence written and answered on both |
| Ai without a key | 2, on `776410b75` | not walked | Ctrl I, then Esc: back to the page, and the setup keeps its step |

The guide was the repository's made-up one, put in the profile by hand. No real key was used.

## Where someone gets stuck

**Stops** means they give up or lose work. **Slows** means they go the wrong way first. **Puzzles** means they carry on without understanding.

| # | Where | How bad | The least that mends it |
| --- | --- | --- | --- |
| 1 | A duel for two dealt over another: some or all of the hand is not drawn until the pointer moves. Eight times out of eight over another duel for two, once out of two over a test hand | Stops: it looks as if no cards were drawn | A fault of the rewrite's. A frame is asked for when the last duel's glides are forgotten |
| 2 | On a phone, Ai covers the page and the tabs, and nothing on it says how to leave. Close is the last part of its More… | Slows | "Close" beside More…. The phone's own Back does it |
| 3 | On a phone, the setup's last step says "the Ai button in the bar", which a phone has not. ("or Ctrl I" is the preview's; a real phone is not told it) | Puzzles | "in More…" |
| 4 | On the desk the bar has no Ai button to be seen | Slows | It comes with Ai's face (R7.8e). Until then only Ctrl I, Search and the setup lead there |
| 5 | A deck with no guide says "On this device. Connect both devices in Settings › Sync." | Puzzles | Say it only when sync is on, or not on an empty guide |
| 6 | On a phone, the opening roll says "Throw with a drag, a click, or Shift R" | Puzzles | "Throw with a drag or a tap" |
| 7 | On a phone, "Log a game" stands under everything the games say, and moves down as they grow | Slows | Over the tables, as on the desk |
| 8 | Test scores with no connection begin at "09" | Puzzles | Number what is shown |

1 is the rewrite's own, and 4 is until the face is in. 3, 5 and 6 are the same words in Kotlin, read in its code; 2, 7 and 8 are built as Kotlin builds them. Those
six wait for both apps.

| Before the pointer moves | After |
| --- | --- |
| ![The table for two, with no cards in either hand](pictures/walk-hand-missing.png) | ![The same table, five cards in each hand](pictures/walk-hand-there.png) |

| 2 and 3 | 5 | 6 |
| --- | --- | --- |
| ![Ai on a phone, with no way out shown, and the setup's last step](pictures/walk-phone-ai.png) | ![No guide yet](pictures/walk-no-guide.png) | ![The opening roll on a phone](pictures/walk-phone-roll.png) |

What stops a newcomer at Ai's setup is in [the first connection](first-connection.md); [its second step on a phone](pictures/walk-phone-connect.png) reads the
same as on the desk.

## The four left out the first time

Walked afterwards on the same `fe9810249`. For a phone's window the app was opened at that size with the mouse as its one finger, by a change to
the window alone that is on no branch (it is `4967c571d` of `usability/first-deck`, its `main.rs`).

| Job | Actions | What happened |
| --- | ---: | --- |
| First launch on a phone, 390 × 800, from nothing | 7 to the builder | Seven steps, each whole on the screen, Next at another height each time |
| A search, three cards in, the deck named | 9 | A double-tap on the name takes a word of it. The name was there after a restart |
| Siding for a match, on the desk: one opponent, 3 for 3 going second, 1 for 1 going first | 14 | The best page of the walk: the counts and "even" stand over each plan |
| The same plans drilled, from memory | 4 | "Exactly the plan." |
| Playing the match | not possible | See 11 |
| A phone lying down, 800 × 390 | | Decks, Siding and Prep can be used. The Duel page cannot, see 10 |
| First launch at the desk, the keyboard alone | Esc, or 36 presses of Tab | See 9. After Esc all of it goes by keys: `/`, a word, Enter for a card, Ctrl K for a page |

| # | Where | How bad | The least that mends it |
| --- | --- | --- | --- |
| 9 | In the setup, Tab walks the Builder that lies unseen under it. Next is the 36th stop. **Enter presses what cannot be seen**: it opened the update's window and made the app full screen, with the mark standing beside "Later" | Stops | A fault of the rewrite's. The setup is not known to the keys as something that lies over the page |
| 10 | On a phone lying down, the Duel page gives half its width to a card's words and a list headed "Keys", which speak of clicks. For two players the cards are about 25 dp wide, and hiding that half makes them no larger | Stops | On a phone the rail is a drawer, and one side of the table is shown |
| 11 | A match has siding between its games, and the table has none: "New duel starts another", with the deck as it was. Only the Lounge asks to side | Stops a practice match | "Next game" where a duel ends, which offers the plan for that opponent |
| 12 | The setup's step for Ai says "Not in this version yet", and it is | Puzzles | A fault of the rewrite's: the step is not told that its part has come |
| 13 | A duel against oneself on one screen is logged in Prep as a loss "against my-deck". Undo is offered | Puzzles | Do not log a duel of a deck against itself |
| 14 | New opponent opens with the keys in no field, and Enter after the name adds nobody | Slows | The keys in Name, and Enter adds |
| 15 | On a phone the setup says "Present (Ctrl 6)" and "every click" | Puzzles | Leave the key out, and say "every tap" |

9 and 12 are the rewrite's own. 10 comes from sums both apps share, and 11 from both; neither was tried in Kotlin. 13 to 15 were not looked up in Kotlin.
The first fault, a hand not drawn, came on the phone lying down as well.

| 9, the mark beside "Later" is on another button | 9, after Enter |
| --- | --- |
| ![The setup, with the keys' mark on something unseen](pictures/walk-keys-hidden.png) | ![The update's window over the setup](pictures/walk-keys-update.png) |

| 10 | 12 |
| --- | --- |
| ![The Duel page on a phone lying down](pictures/walk-lying-duel.png) | ![The setup says Ai is not in this version](pictures/walk-phone-ai-absent.png) |

## Not walked

A real phone, a duel across two devices, a phone lying down for a whole duel, and anything that needs a real key.
