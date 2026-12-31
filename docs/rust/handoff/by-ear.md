# Using Neue Master Tool by ear

For people who use the app with a screen reader and a keyboard. It says what was heard, by which reader, and what does not work yet. Everything here was
done on made-up decks on 31 December 2026, on the version of `rust-work/r713`; much of it is in no release yet. Where a line has no reader named, NVDA and Orca
both said it; VoiceOver was walked less far.

| Reader | On | What was done with it |
|---|---|---|
| NVDA 2026.1 | Windows 11 | The first start, a deck, siding, a game logged, a turn played, Ai asked, Settings, the guide |
| Orca 46.1 | Linux | The same, and a friend's duel in Chromium |
| VoiceOver | macOS 15 | The first start, a deck changed, moving between pages. The rest is not walked |
| TalkBack, Narrator, VoiceOver on an iPhone | | Not tried |

Nothing has to be turned on. The app hears that a reader is there. On a Mac, Command takes the place of Ctrl.

## Getting about

| To | Press |
|---|---|
| go from one control to the next, or back | Tab, Shift Tab |
| press what you are on | Enter or Space |
| close whatever is open | Escape |
| reach anything by its name | Ctrl K, then a word of it, the arrows, Enter |
| hear every key | F1; the arrows, Page Up and Down, Home and End go through it |
| go to a page | Ctrl 1 Builder, 2 Decks, 3 Siding, 4 Format, 5 Prep, 6 Present, 7 Duel, 8 World, 9 Shootout, Ctrl Shift M Mapper, Ctrl comma Settings |

A page says its name as it opens. A menu goes by its arrows. What happens by itself is said without being gone to: a card added, a deck saved, Ai's answer, a move.

## What you can do

**Build a deck.** `/` goes to the search. Type, and hear the first card found and how many there are; Down goes through them, each with how many the deck holds.
Enter adds one. Escape, then Right goes through the deck, card by card, each with its place. Delete takes a card out and Ctrl Z puts it back. Space reads the card: its kind,
its numbers, its text, how many you have. Ctrl S saves.

**Side it.** Ctrl 3. Tab to a matchup or to New opponent. The deck's cards say "Side out" and "Bring in"; Enter marks one. Ctrl Z takes the last thing back and says what
it was.

**Log your games.** Ctrl 5. New event makes one. In Practice, choose who you played and who went first, then Won or Lost: it says what was logged.

**Play a hand or a turn.** Ctrl 7, then Test hand. D draws, N is the next phase, Shift N ends the turn. The arrows walk the table and say each card and place, "Made-up Ferry, in hand,
2 of 6". Enter opens what a card can do. `/` takes a move in words: "summon Made-up Ferry". Each move is said, and Ctrl Z takes one back.

**Duel a friend in a browser.** On the Lounge's page the first Tab comes to "Have the page read by a screen reader". Press Enter there, or F2 at any time; the browser remembers it. From then on
it is the same table by the same keys. The cards of the other hand are "A hidden card", as they are to someone who sees. Heard with Orca in Chromium alone.

**Ask Ai.** Ctrl I, type, Enter. The answer is said when it is there. Ctrl I closes the panel.

**Read a guide.** On the builder, Tab to Guide. It is laid out for a reader in the book's order, with headings, tables a row at a time and charts by their values. The app's
own tests hold that; no reader has been heard reading a whole one.

## What does not work yet

- **On a Mac**, `/` did not open the search, and once the window filled the screen no key reached it. Neither is explained yet. Command K reaches the search by name.
- **From heading to heading** in a guide there is no key; use its contents.
- **A button that is off** is passed over by Tab, and so is why it is off. A reader's own way of going through the page finds both.
- **Tables in Ai's answers** are read cell by cell, without the names of their columns.
- **A choice taken with Enter** is not said by Orca. NVDA says "checked".
- **On the Lounge's page** Ctrl Enter, which writes in the log, is the browser's own. Escape, then Enter goes to the log's line instead.
- **Not tried by ear at all**: making slides and recording in Present, the World's windows, drawing up groups of cards, judging hands in Shootout, the Mapper, and the app on an Android phone or tablet.

## If something is not said

Say which reader, which page, what you pressed and what you heard. That is enough to find it: every walk above is a script that can be played again
(`tools/ear/`), and what each reader said is kept beside it.
