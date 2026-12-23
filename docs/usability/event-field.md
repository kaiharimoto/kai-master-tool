# The event and its field

**The goal in a player's words:** "I have a regional in three weeks. About a quarter of the room will be on one deck and some
on two others. What are my chances, and what should I practise?"

Walked in Neue 1.3.0 for Linux at 1600 by 1000, and on the phone preview.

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
| J | On the phone, "the share no deck of the web stands for, and your match win against it" is cut in the middle | Small |

## The least change

1. **The field is written where the event is.** Under Players, one line a deck: its name, its share, and what is known of it.
   The last line is always empty and waiting.

```
The field                                              40% still open

Made-up Herons            25%     list, 14 games
Made-up Kettles           20%     name only
Made-up Anchors           15%     3 cards, 2 games
A deck you expect…         —

Take it from recent tournaments…
```

2. **One idea of an opponent.** A name typed here is the same opponent Siding lists and Practice offers. Three cards or a
   whole list can be added to it later, from any of the three pages. Siding shows the event's opponents for every deck of
   yours, with an empty plan where there is none, so none of them vanishes.
3. **The word "web" goes from what a newcomer reads.** Format keeps its page. What it holds is called "a field".
4. **A share is pressed where it is read**, in the Event table and on the tile.
5. **Three fields first**: name, date, your deck. The others stand under "More about the event…".
6. The example for "Decklist due" says "the date on the event's page". The checklist's words are "To do" and "Done".

Steps then: title, Prep, New event, name, date, and two entries a deck. **Eleven for three decks, from forty, on one
page**, and no decklist needed.

**For the person who knows the app:** a web made on Format still opens as the event's field, with everything in it. Nothing is
renamed in what is stored or in a `.ydkw`.

## Where it stands

- **Built in Rust on this branch**: point 6 and D's wording ("Press Mine on the decks you play").
- Point 4 is small and can be built in Rust now.
- Points 1 and 2 change what an event's field may hold (a deck with no list), which is stored and synced. They need a
  design of their own beside Kotlin's documents, after the rewrite.
- Not yet tried by a stranger. The counts are mine.
