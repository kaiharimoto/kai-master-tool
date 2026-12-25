# The Lounge's page on a phone: five points of design

Found on 24 and 25 December 2026, as the Rust page was walked by touch ([LOUNGE-PAGE](../rust/LOUNGE-PAGE.md), `tools/lounge/walk-phones.sh`).
Nothing here is broken: each is a choice for kai, to be made once the rewrite is done, on a branch of its own. The pictures are
Chromium's with a phone's size and touch, not a real phone's; the cards and names in them are made up.

## 1. On its side, two rows of words take the height the table needs

![A phone on its side: the page's row, then Concede on a row of its own](lounge-phone/on-its-side.png)

The page's own row is 48 dp and the second one 40: 88 of the 343 dp that an iPhone 15 leaves a page on its side. The second holds
*Concede…* alone, or whose hands a watcher sees. The cards are the smallest anywhere in the app there.

- **Suggested**: one row on its side. *Concede…* stands beside the name, where there is room for it.
- Where: `rust/crates/neue-pages/src/lounge/guest.rs`, `rows` (`ROW`, `SECOND`).

## 2. A phone is shown the list of keys

The picture above, at the left. The list is as long as the rail and pushes the card that is read out of it. It names what each key
does and not the key, so on a phone it says nothing at all. *Hide* puts it away, and the page remembers that.

- **Suggested**: not shown where there is no keyboard; shown again at the first key pressed.
- Where: `rust/crates/neue-pages/src/pages/duel/rails.rs`, `key_cheat`. The app has the same list on a phone on its side.

## 3. Dice come to rest on the roll's own words

![The roll's panel with two dice lying over its numbers](lounge-phone/dice-on-the-roll.png)

The panel looks for a place clear of the dice. Between the rail and the edge of a phone on its side there may be none, and the dice
then lie over the numbers they are to be read by.

- **Suggested**: once the dice rest, the panel is drawn over them there; or the numbers stand in the rail, which has room.
- Where: `rust/crates/neue-pages/src/pages/duel/around.rs`, `opening`; Kotlin's `duel/dice/OpeningDice.kt`.

## 4. The opening roll names a key that a phone has not (B863)

![The roll's panel upright: Throw with a drag, a click, or Shift R](lounge-phone/shift-r.png)

*Throw with a drag, a click, or Shift R.*

- **Suggested**: *Throw with a drag or a tap* for a finger, in both apps. A sentence, and a test for each.
- Where: the same two files.

## 5. Larger text, chosen in the phone's settings, changes nothing (B864)

![The room's page upright, at the one size its words have](lounge-phone/text-size.png)

The page is one picture that the app draws, so neither the phone's text size nor the browser's reaches it, and a pinch does not
make it larger either. Whoever needs larger words has no way to them. Read from the code; not tried on a phone.

- **Suggested**: *Larger words* on the page itself, kept in the browser, which raises the pixels a dp (`density` in `web/page.js`); or
  that read from the size of a hidden line of the browser's own text, so that the phone's choice is followed without asking.
- To look at first: at one and a half times the table of a phone on its side no longer fits, so perhaps for the lobby, the decks and
  the log alone.
