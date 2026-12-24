# Practising, preparing and opening a deck, by what is spoken alone

R7.11's screen reader (`rust-work/r710a-sync`, f4137606a), read for the lead. I walked its spoken page (`Placed::said`) and pressed only what
it says can be pressed, on the desktop and an upright phone, and read the code that hands it to each system. **No real reader was run:**
not TalkBack, NVDA, Narrator, VoiceOver or Orca. The walk is `patches/spoken_walk.rs`.

## It holds, at 431080b57

The four below are mended there and were walked: "Read it" opens a dialog called "The card" with the card's words in it and nothing of the table
under it, Close gives the reader back "Read it", and the log's drawer does the same by Esc. Every walk in the table can now be made by ear on the
desktop and an upright phone, on the page's own words. What is still not known is how a real reader says them: none has been run.

Left, small: with a keyboard on a phone, Tab inside the card's drawer goes to nothing, so Close is reached by swiping or by Esc. Lying down, the
other hand is not told while it is folded away.

## Walked again at 953c83eed

The builder answered all twelve (708cc7931, b16c4a5ac), and the same four walks were made again: on the page's own words, still with no real
reader. **Eleven are mended or gone; one new fault stands in the way on an upright phone.** Android's Enter (12) is in `hunt/pages`.

| Walk | By ear now |
| --- | --- |
| Open a saved deck, side against an opponent | Yes, as before |
| New event, and log a practice game | Yes. Fields are called by the words over them |
| Read and play a test hand, desktop | Yes, by the arrows or by pressing. Setting a card leaves the reader on it, where it now lies |
| Read and play a test hand, phone | Playing: yes. Reading a card: **only by hunting for it**, below |

1. **On an upright phone "Read it" opens the card's words behind the reader's back.** The drawer is no dialog: the reader stays on "Read it",
   the table under the drawer is still told, and the card's name and words come some twenty steps later, after a button with no name (the veil,
   `duel:drawer:veil`). The log's drawer is the same. Told as a dialog called "The card" or "Log", as the others are, it would hold.
2. Small: the list of keys on a phone, and lying down, is now what the keys do with no key said ("Walk the table", "Default"). A phone could
   leave the list out, as this branch does lying down.
3. Small: on the day, each thing to bring is still told three times, as words, as a picture and as the list with its choices.
4. Small: "Remove W · Marsh Choir": the letter is the result.

**Hidden cards stay hidden, checked again** over a real socket from both ends and with one seat's eyes: the other hand is "A hidden card, in
their hand, 1 of 5", a card Set is "A hidden card, face-down", their right-click is always "Target", whatever the card is, and pressing or
asking for each names nothing.

The rest of this page is what was found first, at f4137606a.

## Can it be done?

| Walk | By ear |
| --- | --- |
| Open a saved deck | Yes. A row says its name, counts, age and "Open"; its menu can be asked for |
| Side against an opponent | Yes. Each card says "Side out", "Take back" or "Bring in", and the count is said |
| New event, and log a practice game | Hardly. The fields are called by their examples |
| Read and play a test hand | **No on a phone.** On a desktop only with the arrow keys, which say nothing |

## Where a person is lost, worst first

1. **The table's cards cannot be pressed or read.** Each is a picture with a name and no action, on every form. After Test hand a phone's
   listener hears five names and can do nothing with them: no words of a card, no Summon, no Set. Kotlin's table is the same, but the
   brief asks that a reader's action be the press it names. The verbs that open on Enter are proper buttons, so what is missing is the card.
2. **The arrows on the table are silent.** Down, Right and Enter move the table's own focus and open the verbs, and the reader is still told
   that the keys are on nothing.
3. **The hand is read out of order.** The card the keys are on goes last, being painted last, so "h2" is the fifth heard. With both hands
   shown, the two are read mixed, a card of each in turn, with nothing to say whose.
4. **Where a card lies is not said.** "15" and "35" are the Extra Deck and the Deck, nameless; a card in a zone is its name and then "Set",
   with no zone; the other player's hidden hand is not mentioned, not even how many.
5. **A field on Prep is called by its example.** Date is called "2026-10-17" and holds 2027-01-06; Players is "64"; the share is "0", the match
   win "50". The word for it stands before it as loose words, which Tab and a list of controls leave out.
6. **A dialog opens and closes with the reader left behind.** Opened, the keys are on nothing, so the focus told is the window and not the
   dialog. Closed, they are still on the dialog's own field, which is gone, so it is the window again and not New opponent, where it was.
7. **"Remove", twelve times**, with nothing to say which game; the same for the rounds of the day.
8. **On the day, "On" and "Off", ten times.** The thing's name is said twice before them, as words and as a picture, and is not theirs.
   Settings has it right: a list called by the setting, with its choices in it.
9. **On a phone nothing says which page one is on.** The title is no heading, and the tab of the page on show has no state; it only
   lacks its hint. On the desktop the title is a heading. Within a page no section is one, so Prep's forty lines have no stops.
10. **Signs are read as signs.** "Decks →" and "← Winter Regional" (Kotlin's `anActionIsNamedByItsWordsAloneNotItsEllipsisOrArrow` keeps arrows
    out of a name); "Marsh Choir • ·", where the marks are the plan's whole state; "★"; "h2 m3 /" in the command's name; "Summon S", its key;
    "Versions…" in a menu.
11. **A note has no name of its own**: a status with words and a button in it. Whether a reader says it as it comes wants trying on each.
12. **On Android a page's own field is still taken for the search** (`Keys` in `neue-android/src/shell.rs`), so the soft keyboard's Enter does
    nothing there. It is mended in f9304091 and on `hunt/pages`.

## What holds

- **Hidden cards are not told.** With one seat's eyes, and as host and as guest of a table of two, only one's own hand is named.
- What is disabled says so and why, and cannot be asked for. Switches and choices say their state. A menu and a dialog keep the reader in.
- The pool, the decks and the search, with places in the list, scrolling, and a right-click by its name.
- A reader's press is the press itself, and a thing that has gone answers nothing.
- The deck's name in the bar: called "Deck name", holds what it says, is written by a reader and by a phone's keyboard, its letters are no
  shortcuts, and another deck opened meanwhile keeps its own name.
- Nothing is built while no reader listens, and Android's asks are kept for the app's own thread.
