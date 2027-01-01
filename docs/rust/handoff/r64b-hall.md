# A guide, a playbook, drills and a lesson in a hall with no network

1 January 2027, r64b, on `rust-work/r64b-studying`, in a phone's form (360 dp wide), everything made up, and no card's picture on the device: each card was told to the app as one nobody could fetch.
The guide, the brain, the deck's notes, a course and Prep were drawn and looked at, and the drill was sided and checked. Read from the code alone: a seminar, a report, a mistake's drill and what a lesson with a model says. Not walked: a real phone.

| What | What stands | What is empty | Does the app say why |
| --- | --- | --- | --- |
| **The guide** | Every word, the steps of a line with their cards by name, how the deck fits together, the odds, notes and marks. The deck list, card by card, with names | The deck in its groups: squares with no name. The board after a play: "Ma de…" on each card. The cover's picture and a maxim's are blank room | No |
| **The playbook** and Ai's notes | All of it; the key cards have their names under them | Nothing | It need not |
| **Drills, siding** | The plan's name, the turn, the clock, how each plan is going | **The board: 55 grey squares and no name.** Nobody could side on it, and the answer was squares too | No. **Both now** |
| **Drills, mistakes** | All of it is words. *Show* opens the duel from this device | | It need not |
| **A lesson read again** (a seminar written out, a course's notes, a report) | Words, and the sound where it was kept here | | It need not |
| **A lesson begun or gone on with** | What was said so far | Ai cannot answer | Yes: "This device could not look up … It may be offline for a moment", and what was typed stays |

## Must, done here

**The siding drill stands by name** while a picture of the board could not be fetched and a card is under 80 dp wide: a row a card, a tap sides out or brings in a copy, "1 out" and *Take back* beside it, and over it "Some pictures are not here
and could not be fetched, so the cards stand by name." The plan it is checked against is by name too. It is the Siding page's own board (`pages/board.rs`, `stacked`), so that page's deck stands by name as well: the lower half of B1888. The pictures are still asked for,
and the board turns back when they come. A card that has no picture anywhere does not turn it. With larger letters the copies out and *Take back* stand under the name, which then has the whole width (`--test large_letters`, to twice the size, with a name of fifty letters). Held by `neue-pages --test prep a_drill_with_no_network_is_sided_by_name`. New to look at: kai has not seen it. [How it stands, with a card out, and the answer](r64b-hall/drill-by-name.png).

## Left, for who has the guide and B1888

- *Out* and *In* of a plan on the Siding page (`siding/plans.rs`), by *List* where a picture is not here. `Faces::nameless` answers when.
- The guide's board after a play: the names in words under it, where its cards cannot carry them. A press on one opens the card, which nobody knows.
- The guide's deck in its groups: each group's cards by name, or the picture left out, as the list under it has them all.
- Fetching the pictures of an event's decks in the days before mends all of these at once, and the guide of the deck in it is worth counting in.
