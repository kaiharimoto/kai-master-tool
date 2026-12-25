# The event and its field

**The goal in a player's words:** "I have a regional in three weeks. About a quarter of the room will be on one deck and some
on two others. What are my chances, and what should I practise?"

Walked in Neue 1.3.0 for Linux at 1600 by 1000 by me and by one stranger, and seen by me on the phone preview. The stranger
was an agent that saw only the window; the text its session starts with had named the app and its assistant.

**The stranger got through in sixty-six actions, and said they would have quit half way.** They found one trick for themselves:
they saved three empty decks named for what they expected, and put those in the field.

> **The one mistake here that costs a game: 1.3.0 prints a judge's decklist with a Forbidden card on it and says nothing.** Plan
> knows the deck is not legal. The Decklist page, where the sheet is made, and the note after it do not say so. The stranger made
> the sheet with a Forbidden card on it. In Rust, on this branch, both now say it.

## The steps today

| # | Step | What a stranger sees |
| --- | --- | --- |
| 1–2 | `01 Builder`, Prep | |
| 3 | New event | An event is made at once, for two weeks from today, at Tier 1 |
| 4–6 | Name, date, tier | The date is typed as year, month, day |
| 7 | The field: None… | The list holds "None" and nothing else, for someone new |
| 8–9 | Out of Prep: the title, Format | Its page says "No webs yet" |
| 10 | New web → | It is named for them, "Spring Regional" |
| 11– | For each deck: Import deck…, the file, Open | **Each deck needs a whole decklist.** A name is not enough |
| | For your own deck: Mine | The page says "Star the decks you play". No tile shows a star |
| | For each deck: right-click, Share of the field…, the number, Enter | Only the next tab says that a tile has a menu |
| | Back to Prep, The field, the web | |

**With three decks to face and your own, forty presses and entries, across two pages.** Without the decklists it cannot
be done at all.

## Where someone gets stuck

| | What happens | How bad |
| --- | --- | --- |
| A | "A web on Format" explains the field with two words nobody outside the app uses | Stops them |
| B | A deck cannot join the field by name. A player knows what people play long before they have the lists | Stops them |
| C | A deck's share is behind a right-click. The Event table shows "Share 0%", and pressing it does nothing | Stops them |
| D | "Star the decks you play" beside a button that says "Mine" | Slows them |
| E | **Three places hold "the decks I expect", and none knows of the others**: opponents on Siding (a name and three cards), the web on Format (a list and a share), and the name typed in Prep's Practice | Slows them, and work is done twice |
| F | **An opponent made on Siding belongs to the deck being sided.** Open another deck and the page says "No matchups yet" | Reads as lost work |
| G | "Decklist due" shows a date in the past, in grey, as its example. It reads as a real date | Slows them |
| H | Thirteen fields at once, with a page of rules beside them. Nothing says which three matter | Slows them |
| I | The day's checklist is worded On and Off: "Photo ID. Off." | Small |
| J | On the phone the rounds and the odds stand below the whole form ([the phone](phone.md)) | Slows them |

## The change

**Built in Rust on this branch.** The stranger's trick showed that nothing stored has to change: a deck with no cards already
stands in a field, with its share and its games.

1. **The field is written on Plan, a deck a line**: a name, Enter, its share, Enter, and on to the next. The page says how much
   of the room is still unsaid. A line says "name only" or "with its list". A name can be taken out again with its `×`. A deck
   that has its list can only be removed on Format, since that deletes it.
2. **The first name begins the field**, kept on Format under the event's name. "Kept on Format as" is shown only to someone who
   has a field there.
3. **Siding lists the event's field** for the deck taken to the event.
4. "Practise next" says a deck by its name. In 1.3.0 a deck with no games yet is said by a long code.
5. The example for "Decklist due" is a form of words, the checklist says Done and To do, and Format says "Press Mine".
6. **The Decklist page says when the deck is not legal on the day**, and says it again when the sheet is made. In 1.3.0 only Plan
   says so, and the stranger printed a judge's list with a Forbidden card on it.
7. A round or a game taken out can be put back from its note.

Steps then: title, Prep, New event, its name, its date, and four entries a deck (name, Enter, share, Enter). **Seventeen for
three decks, on one page.** My first draft said eleven; it did not count Enter.

## The fourth stranger

A fresh one tried it in Rust with the same goals as the third. The text its session starts with had named the app too.

| | Third stranger, 1.3.0 | Fourth, this branch |
| --- | --- | --- |
| The event, its rounds and its record | 13 | 21, eight of them lost to names that could not be selected and written over |
| The field and the chances | 66, and would have quit | **15, no wrong turn** |
| Two siding plans and their drills | 31 | 32 |
| Three practice games | 7 | 7 |
| The judge's list | 5, with a Forbidden card and no word about it | 6 for the first sheet, "the program told me so clearly"; 29 with mending the deck |
| The day, and mending round 1 | 8 | 7 |

It got through all seven of its goals, the test hand among them, and never came close to quitting. **The field holds up.** So do
the drills and logging games, which needed no change.

Mended after it, with tests, and not yet seen by a stranger: a new event's name is written over instead of after; the odds say
"too early to say" with no games, and "under 1%" where they said 0%; a round just logged can be undone from its note; the way back
from Siding goes to the event it came from; a hand says "Hand 2 of 3".

**A fault of this design, found by the fifth stranger and mended.** A new event took the last event's field, so a deck written on the
one was on the other too: they added a deck to their locals, and their regional had it. A new event now begins with a field of its
own, and another's can still be chosen by name. With tests.

What the fourth found that is still so:

- Text in a field cannot be selected in Rust, by Ctrl A or a double-click (bug 12 in the note).
- The warning of an illegal deck names the card, and offers no way to it.
- The range narrows when "Everyone else" is given a share, with no game played: from 10–91% to 34–66%. Neither the fourth nor the
  fifth stranger believed it. Their share is reckoned as if its 50% were known.
- The large "50%" reads as the chance of doing well at the event. It is one match, and should say so.
- "83% sure" stands on three games, beside a line saying that under five games say little.

Left as designs:

- An opponent made on Siding by name and three cards joins the field, and is shared by all of your decks.
- "Web" goes from what a newcomer reads on Format.
- Shares pressed where they are read, in Format's event table.
- Three fields first (name, date, your deck), the others under "More about the event…".
- A round logged can be pressed to mend it. After a loss the page says what record is needed now: at 0–1 it still says
  "8-0 or better makes Top 8".

**One opponent, wherever it is named** is improvement pair B's, on `improve/one-opponent`. A sixth stranger reached every goal there,
but it has not held up yet: an opponent made on Siding first, and typed on Plan afterwards, kept its plan and lost its three cards.
What they found went to pair B. "Siding as" was where they looked for their own other decks.

**A ninth stranger** tried it mended (27d982fc), with rounds that can be mended (`improve/round-mended`), on the desktop. All nine
goals were reached with no help:

| Goal | Actions | Shortest now |
| --- | --- | --- |
| Plan two out, two in against a deck they keep meeting | 10 | 6 |
| Put the event in | 28 | 12 |
| Two decks in its field, with shares; the plan is still there | 11 | 9 |
| Another share | 8 | 5 |
| Show an opponent by two of its cards | 6 | 4 |
| Side another deck against the same field | 8 | 2 |
| The same field on Format, and a share changed there | 10 | 5 |
| Three rounds written down | 9 | 9 |
| Round 2 put right, and what the cut still asks | 2 | 2 |

It has not held up yet, for one trap. On Format they pressed a share to change it. That opened the opponent, a deck of no cards, in the
Builder. Siding then sided *that* deck, so their plan seemed gone, and the list to choose their own deck opened empty and unseen
and took the next press. It is with pair B, with five smaller points. Nine of the twenty-eight actions for the event went on a date that could
not be selected (bug 12); once it was typed into Players, unseen: 12,020 of them.

Two things weaken this run, both mine: the library still held an old plan against that deck, so making a first opponent was not tried,
and a second opponent of one name was left from a deck I had taken out.

**Checked by hand:** an opponent that three decks have plans against was renamed. All three show the new name, their plans stay, and
Decks shows none of them as changed. The library then opened in Kotlin 1.3.0: every plan, opponent, share and round reads. There a
renamed opponent keeps its old name on the plans ("vs …"), with the new one beside "Decklist".

**Known of decks that are only a name**, from improvement pair B's reading of the code: a `.ydkw` holds them, and sync carries them.
The deck can reach another device before its field does, and until then that device lists it among its Decks.

**For the person who knows the app:** a web made on Format still opens as the event's field, with everything in it. Nothing is
renamed in what is stored or in a `.ydkw`. Siding now lists the event's field for a deck that is in no web, where it listed none.

**A tenth stranger, on a phone, with an empty library** (6d637c5d, the trap mended): eight of eight goals, 68 actions, one dead tap,
nothing typed twice. **One opponent has held up.**

| Goal | Actions | Shortest |
| --- | --- | --- |
| A first opponent made from nothing, two out and two in | 12 | 11 |
| Put the event in | 12 | 12 |
| Two decks in its field, with shares; the plan is still there | 13 | 10 |
| Another share | 5 | 3 |
| Show an opponent by two of its cards | 4 | 4 |
| Side another deck against the same field, and back | 9 | 5 |
| The same field on Format, and a share changed there | 4 | 4 |
| Two rounds written down | 7 | 7 |

What slowed them: the empty Out and In say "Nothing yet", with the cards to press below the screen; Siding opened scrolled past "vs …";
nothing in sight on the phone says that the event is still set to their own deck while another is sided; the rounds stand under the
packing list. A list opened over a phone's page has no edge of its own, and read as broken.

## A newcomer with the guide

One player followed [the guide](../help/event-redesign.md) and [the one for a test hand](../help/test-hand.md) word for word, with nothing
else. **Both can be done with the guide alone.** The one real stop was the date: what they typed was added to the date that stood
there. The ninth stranger met the same, and made 100% of a 20 the same way.

- **Mended in the app:** a date or a figure on Prep is written again from nothing when it is pressed. What stood there is read in
  quiet until the first key, and stays if nothing is typed.
- **Mended in the guides:** where to look for the record and for the deck's legality, which game of the match it was, that the note
  with Undo goes away, and when Previous hand and Next hand appear.
- **Left:** a card dropped in the bottom row counts as activated and stands under "Chain", with nothing to say how to clear it. That
  is the same choice as a Trap dragged on a phone, and is kai's.
