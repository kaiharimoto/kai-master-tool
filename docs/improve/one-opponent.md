# One opponent, wherever it was named

Rows C, E and F of [the event and its field](../usability/event-field.md). Built on `usability/practice`, which already writes the
event's field by name and lists it on Siding.

**Built** on `improve/one-opponent`. Read twice by critic A and tried once by a stranger, and mended
after each ([below](#what-its-critic-and-a-stranger-found)). A fresh stranger is asked for.

## Now

Two kinds of opponent look alike and are not:

- **A deck of the field**, named on Prep or brought to Format. Every deck of yours sides against it, it has a share, and its
  games count.
- **An opponent made on Siding**: a name and three cards, kept inside the one deck being sided. Open another of your decks and it
  is gone. It has no share, Prep never offers it, and the odds leave it out.

To have one of the second kind on another page, it is typed again there: a name and a share on Prep, **four entries**, and its three
cards and its plans stay behind. And a share read in Format's event table can only be changed on another tab, by a right-click on a
tile, a menu and a second menu: **four presses**.

## Then

![Siding on an opponent made by name: Put in the field is its first action](pictures/one-opponent-siding.png)

![The event: a share pressed where it is read, and River Clock among the decks of the field](pictures/one-opponent-share.png)

1. **New opponent, on Siding, joins the field** where the deck has one. It is what Prep's own line makes: a deck with no cards yet,
   by that name, known by its three cards. Where the field has a deck by that name already, it is that deck, and it takes the three
   cards if it had none.
2. **One made before offers `Put in the field`**, one press. Its plans, its notes and its three cards go with it, and a decklist
   linked to it is copied into the field as Format's own Add does.
3. **`Name and cards…` on Siding works for a deck known only by its name**, so one named on Prep in a hurry gets its three cards later.
4. **A share is pressed where it is read**, in Format's event table: the shares open under it. **Two presses, from four.**
5. A tile, and the event's lines, show the three cards of a deck that has only those; the tile says `Name only` for `0 · 0 · 0`.

6. **The field of the event prepared for is every deck's that is in no web**, not only the one taken there. Siding then says
   "The field of Winter Regional" over the matchups, and "The event is set to …" when it is another deck. Before, a second deck still
   opened on "No matchups yet". Once the event's day is past, its field is only the deck's that was taken there.

With no event and no web a deck keeps its opponents as it does today, and nothing on the page changes for it.

## What it touches

- `pages/siding/opponent.rs` and `mod.rs`, `pages/format/event.rs` and `mod.rs`, `parts.rs` (`known_by`), `webs.rs`.
- **Nothing new is stored.** An empty deck in a web, a deck's covers and a plan's `deckId` all exist, and the Kotlin app reads all
  three. It shows such a deck without its three cards, since there a cover must be in the deck.
- No lane. The compared pictures move where a share is read in the event's table (`30%…` for `30%`, and `Share…` on a phone), and
  on Siding only where an opponent made by hand is on show for a deck with a field.

## How it is proved

- An opponent made on Siding for one deck is there for another deck of the same field, on Prep's line and in the odds, with
  no plan of the first deck's.
- Put in the field: the plans both ways, the notes and the reasons are the same after as before, and pressing it twice makes one deck.
- The same name twice, in other capitals, is one deck.
- A `.ydkw` written with such decks and opened again has them, their shares and the plans against them.
- A deck in no field is as it was.

  All of these are in `tests/one_opponent.rs`, but Prep's line, which is `usability/practice`'s own test of the same list. The
  tests of Siding's own opponents now stand on a deck in no field.
- Thirteen mistakes were planted. Six got through at first. Four have a test now; one was caught already by Siding's own
  tests; one changed nothing, and the needless line it was in is gone.

- The pictures held to Kotlin's differ by this only at the event's shares and by the first action on Siding's `by-name`. What else
  differs there is `usability/practice`'s own work.

## What its critic and a stranger found

| | Found | Now |
| --- | --- | --- |
| Critic | A second River Clock put in the field left two plans against one deck, and only the first in the file was read | It is refused, and says why. One with nothing written gives its place |
| Critic | An opponent named as one's own deck, a mirror, was linked to the deck being sided | A mirror is a deck of its own |
| Critic | An unrelated deck's opponent joined the field of an event long past | Not once its day is past |
| Critic | A game against a deck known by its cards alone could miss it | The ledger knows it by the cards chosen for it |
| Stranger | Written on Siding first, then the event, then the name on Prep: the plan came, the three cards did not | Both come, and the plan is linked to that deck |
| Stranger | "Siding as" offered the opponents, two of them empty, and never their own other decks | Their own decks first, then those of the field that have cards |
| Stranger | Prep said "name only" of one with two cards, and a press there did nothing | "2 cards…", and it opens where they are chosen |
| Stranger | Siding the other deck, they feared the event had been switched | "The event is set to …" |
| Critic, second round | Its three cards changed alone wrote to every deck that knew it by its name | Only a new name is written |
| Critic, second round | Of two opponents by one name, the press put in the other | The one pressed goes in |
| Second stranger | An opponent's tile opened an empty deck on the builder, and Siding then sided that empty deck, with an empty "Siding as" menu | Its tile opens its name and cards. Siding sides the deck taken to the event, against it. The person's own decks are always in that menu, and a menu with nothing in it never opens |
| Second stranger | The event and Matchups asked which deck was theirs, when the event already said | They are read from the deck taken to the event |
| Second stranger | A share on a tile did nothing; on Prep, 30 typed over 20 made 100 | It is pressed where it is read, and one typed on Prep is written over the old, which `usability/practice` mended for every figure there |
| Second stranger | Every card to pick was captioned "Add" | "Add" and its name |
| Critic, third round | A deck of the person's own with no cards yet was taken for an opponent | It opens on the builder, and its tile says "No cards yet" |
| Third stranger, on a phone | With another deck sided, nothing in sight said which the event is set to | It stands beside "Siding as" there |
| Third stranger | The deck in use came first in "Siding as", so the others moved | One order, whichever is sided |
| Third stranger | An empty Out or In said "Nothing yet", with the cards below the screen | On a phone it says "tap a card below" |
| Third stranger | "Name only" on a tile that shows cards | "Known by 3 cards" |
| Newcomer with the guide | Another deck sided, then the first opened from Decks: Siding still sided the other, since the builder had had the first all along | A deck opened, by whatever way, is the one sided |
| Newcomer with the guide | An opponent given another name kept the old one in Drills | It is called what its deck is called |
| Newcomer with the guide | A name typed as New opponent opened went nowhere | At a desk its field has the keys. On a phone it is asked for, or the keyboard would lie over the suggestions |

Seven mistakes were planted in the second stranger's round. Three got through and have a test now.

Met on the way: a deck of the field given another name would have lost the plans that knew it by the old one. They are linked first.
**So a new name writes to each deck that has such a plan**: it moves up the Decks page, and is a change to sync.

**Left as they are:** Siding's list shows no shares, where the stranger would have changed one; Prep's line suggests nothing as a name is
typed; the New opponent dialog grows by a row at the first card; on a phone
Siding can come back scrolled past its opponent, and "Mine" is cut short beside a long row of faces. The first two are worth a design of their own.

## The second look at a deck with no cards

Asked for by `usability/practice`:

- **In a `.ydkw`** it is a block with three empty sections, and comes back with its name, its share and the plans against it. Tested.
- **In sync** decks go by id as whole files, and nothing asks how many cards one has. Read in the code, not run between two devices.
  Its file can reach another device before the web does, and until then that device lists it among its Decks.
- **On a tile** it said `0 · 0 · 0` and showed no cards, even chosen ones. Mended here.

## What it does not do

- It does not put every old opponent in the field by itself: whether one belongs at the next event is the person's to say.
- The three cards do not travel in a `.ydkw`, which has no place for a deck's covers.
- It leaves one doubt about words: the group's name on Siding is still "Not in this web", since that page is kept word for word
  to Kotlin's until the rewrite is complete. "Yours alone" would say it better.
