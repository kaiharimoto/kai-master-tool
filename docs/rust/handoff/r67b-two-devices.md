# What two devices can change at once, and what becomes of it

r67b-apps, 1 January 2027, on `rust-work/r67b-apps` (the second tree with B1724). Nothing is built of it yet: the lead reads first.

Each row was tried with two made-up devices and a folder between them, both changing the same thing unseen, each the later once; rows marked (read)
are by reading alone. The **first** device is the one that syncs first, the **second** the one that meets both and settles them.

| What | What stands | What goes | Who is told | Where it can be had back |
| --- | --- | --- | --- | --- |
| A deck, with its groups, its siding plans and its notes | The later, whole | Nothing: the other is a deck of its own | Both, once (B1724) | Under Decks, and Undo |
| **A web**: one device renames it, the other writes its notes | The later, whole | **The other edit** | The second alone, by a file's name: "“webs/f3b8c44c-….json” was changed on two devices" | `sync/kept`, on the second alone |
| **A list of cards**: a card added on each | The later's list | **The other's card** | **Nobody.** Settings says "1 merged" | **Nowhere** |
| **A deck's cover, the default deck, any one setting**, set on each | The later | The other | **Nobody** | Nowhere |
| Two lists of cards, two events, two games, one made on each (read) | Both | Nothing | Nobody need be | |
| **An event or a game of Prep's**: two of its fields, one on each (read) | Both edits | Nothing | Nobody need be | |
| The same: one field on each, such as an event's rounds (read) | The later's | **The other's** | **Nobody** | Nowhere |
| **A talk** | The later, whole | The other | The second alone, for six seconds: "A presentation was changed on two devices. …" | `sync/kept`, on the second alone |
| **A World's file, its name, its desk** | The later, whole | The other | The second alone: "A file of Ai's World …" | `sync/kept`, on the second alone |
| A conversation with Ai | The later, whole | **The other's turns** | The second alone | `sync/kept`, on the second alone |
| Ai's voice, a skill | The later, whole | The other | The second alone | `sync/kept`; a skill's texts are in `ai/better/skills` too |
| Ai's proposals, a seminar | The later, whole | The other | The second alone, by a file's name | `sync/kept`, on the second alone |
| **The table's house rulings**: one added on each | The later's list | **The other's ruling** | The second alone, by a file's name | `sync/kept`, on the second alone |
| A deck's combos, a puzzle, the Mapper's presets | The later, whole | The other | The second alone, by a file's name | `sync/kept`, on the second alone |
| A card's effect | The later, whole | The other | The second alone: "A card's effect …" | `sync/kept`, on the second alone |
| **One's own picture of a card**, of one name on each | The later | **The other** | **Nobody** | **Nowhere** |
| A guide's text (`.md`), Ai's memory | Both, entry by entry | Nothing | Nobody need be | |
| A guide's book: two places in it | Both | Nothing | Nobody need be | |
| The same: one place on each | The later | The other | Settings alone: "guide originals kept in ai/guide-recovery" | `ai/guide-recovery`, both, on every device |
| A guide's marks: two blocks; one block (read) | Both; the later | Nothing; the other | As the book's | As the book's |
| Questions, rules, goals, reports, proofs, playbook, schedules, tried hands | Both, joined by what each is | Nothing | Nobody need be | |
| Anything deleted on one and changed on the other | The change: it comes back | The deletion | Nobody | |
| A device that meets the place for the first time, with a file of the same name and other words (read) | The place's | **This device's** | **Nobody** | In no `sync/kept`; a deck is kept beside |

## What I read in it

1. **Nothing goes without a trace but four**: a card added to a list, one setting or one field of an event, one's own picture, and a device's
   own file at its first meeting. The first and the last are work.
2. **The first device is never told of anything but a deck.** Its talk or its web is another's from one look to the next. That is B1724 over again.
3. **What is put aside can be had back by nobody on a phone, and on a desk only by who opens the data folder.** No page shows `sync/kept`, and only
   the device that settled it has it.
4. A file's name is said where a person's word belongs: a web, rulings, combos, a puzzle, presets, proposals, a seminar.

## What I would do, smallest first

1. **Words**: a web by its name, "The table's rulings", "A deck's combos", "A puzzle", and the rest, in `centre::called`. The same words 1.90.3 lacks.
2. **Join what is a list of things**: a list's cards and the rulings by what either added or took out, and a web field by field, its decks by
   their id. `json_merge` does it for events already. To weigh: an older app in between takes the later whole, and sends it on.
3. **Keep one's own picture** beside the other, as a second picture of the card: a card can have several.
4. **One note on either device** for what stands whole, with a press that puts one's own back, as Undo does for a deck: the first device would have to
   keep what it is about to write over when that is newer than what it last agreed on. This is the largest, and touches every file that syncs.
5. At the first meeting, a file with other words put aside as any other is.

1, 2 and 5 are a day's work between them, without a new stored field. 3 and 4 a person sees: kai first.
