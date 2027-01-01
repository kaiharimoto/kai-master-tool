# What two devices can change at once, and what becomes of it

r67b-apps, 1 January 2027, on `rust-work/r67b-apps` (the second tree with B1724). The lead has read it: B1751, B1752, and the order below it.
The row of one's own pictures was wrong at first. I had tried it with two files of one name, which the app never makes.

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
| One's own picture of a card, added on each | Both: each is a file named by the millisecond it was added | Nothing | Nobody need be | **But which is shown, see 5 below** |
| A guide's text (`.md`), Ai's memory | Both, entry by entry | Nothing | Nobody need be | |
| A guide's book: two places in it | Both | Nothing | Nobody need be | |
| The same: one place on each | The later | The other | Settings alone: "guide originals kept in ai/guide-recovery" | `ai/guide-recovery`, both, on every device |
| A guide's marks: two blocks; one block (read) | Both; the later | Nothing; the other | As the book's | As the book's |
| Questions, rules, goals, reports, proofs, playbook, schedules, tried hands | Both, joined by what each is | Nothing | Nobody need be | |
| Anything deleted on one and changed on the other | The change: it comes back | The deletion | Nobody | |
| A device that meets the place for the first time, with a file of the same name and other words (read) | The place's | **This device's** | **Nobody** | In no `sync/kept`; a deck is kept beside |

## What I read in it

1. **Nothing goes without a trace but three**: a card added to a list, one setting or one field of an event, and a device's own file at its first
   meeting. The first and the last are work.
2. **The first device is never told of anything but a deck.** Its talk or its web is another's from one look to the next. That is B1724 over again.
3. **What is put aside can be had back by nobody on a phone, and on a desk only by who opens the data folder.** No page shows `sync/kept`, and only
   the device that settled it has it.
4. A file's name is said where a person's word belongs: a web, rulings, combos, a puzzle, presets, proposals, a seminar.

5. **One's own picture may change by a sync** (by reading, not tried). The one chosen for a card is kept as "the first of mine", "the second of
   mine" (`arts`), counted by the files' names. Another device's picture that was added earlier comes before it, and the count then means
   that one. Nothing is lost: the other is one press of the art away. The same where a picture is removed on one device.

## What I would do, smallest first

1. **Words**: a web by its name, "The table's rulings", "A deck's combos", "A puzzle", and the rest, in `centre::called`. The same words 1.90.3 lacks.
2. **Join what is a list of things**: a list's cards and the rulings by what either added or took out, and a web field by field, its decks by
   their id. `json_merge` does it for events already. To weigh: an older app in between takes the later whole, and sends it on.
3. ~~Keep one's own picture beside the other.~~ It is so already. What is left is which one is shown: form 3 below.
4. **One note on either device** for what stands whole, with a press that puts one's own back, as Undo does for a deck: the first device would have to
   keep what it is about to write over when that is newer than what it last agreed on. This is the largest, and touches every file that syncs.
5. At the first meeting, a file with other words put aside as any other is.

1, 2 and 5 need no new stored field. 3 and 4 a person sees: kai first.

## Step 2, for a tree with hunt/platform's merge in it

Not before: what joins goes by that merge's word in each device's list, `lines`. By the lead, 1 January.

- **The gate** is `Pass::lines`: every other device's newest list says it knows the merge, and there is at least one. 1.90.3 and the Kotlin app do
  not say it. Where it is shut, each of the three is the later whole, as today, with the other in `sync/kept`. The branch is in `conflict()`.
- **The base** is what both last agreed on, as `joined` is handed it for every rule that merges. Where there is none, nothing is taken for taken out.
- **A list of cards** (in the settings, `cardLists`, by its id already): its cards by what either added or took out since the base, in the later's
  order, each of the other's after the card it followed. Its name is the later's, where both gave it one. In `json_merge`, for that one field and
  no other list of numbers. hunt/platform is written to before it is touched.
- **The house rulings** (`duel/rulings.json`, a rule of its own): by their id. One either added is there, one either took out and the other left alone
  is not, and one both changed is the later's.
- **A web** (`webs/<id>.json`, a rule of its own): its name and its notes each by themselves. Its decks by `deckId`: added and taken out as
  above, and of one deck on both sides `mine`, `share` and `shareSource` together from whoever changed them, or from the later.
- **The third device in between**, of 1.90.3: the gate is shut for as long as it syncs there, on every device that sees its list. To be tried before
  anything else is built: two that join, an old one that comes, takes the whole and sends it on, and goes; what had been joined must not
  come out as taken out. And once more where the gate **had been open** and an old one comes back: a desk put back to 1.90.3 (critic A).

## Form 3, which picture is shown (LATER 91)

A choice is kept by the picture itself and not by its place in the row. What is stored now is a number, and an older app reads it, so that stays as it is,
and beside it goes the file's name, on this device and synced as the choice is. Where the named file is here it is the one shown; where it is not, the
number says. A person sees nothing new: the picture they chose stays the one they see. It is a new stored field, so it waits until the way
back is closed. **Is it worth it?** Only to who adds pictures of one card on two devices. I would leave it as a row in LATER.

## Form 4, one note on both devices (LATER 92; critic A's yes with the row, and their words in it; then kai)

For what stands whole: a web until step 2, a talk, a World's file, a skill, Ai's voice, a seminar, combos, a puzzle, presets, an effect.

**What a person reads**, once, on each of the two devices:

- where the other's stands: "“Lantern talk” was changed on two devices. The newer is in use, and yours is kept." Press: *Put mine back*.
- where one's own stands: "“Lantern talk” was changed on two devices. Yours is the newer, and in use. The other is kept."
- several at once: "3 things were changed on two devices. The newer of each is in use." Press: *Show them*, on both devices, which opens the list
  below.

**Where it stays**: Settings › Data & offline › Device sync, a row *Kept aside*, with each by its name, its device and its day, and *Put mine back*
beside it; on a phone too, where nobody can open the folder. Thirty days from when the note
was shown on that device, and not from when it was put aside: a phone that lay for six weeks would lose it unseen.

**How much it holds** (critic A): a talk with its pictures or a World may be large, so past a size the oldest goes first, and the row says so. The size is
for whoever builds it. What the person has not been shown goes last of all.

**What *Put mine back* does**: the one in use goes aside in its turn, and one's own is written as a new edit, which goes to the other devices. Pressed again
it is the other way round, so nothing is lost by pressing. Where the same thing is open on another device and being written in there, it is changed
on two devices once more, and the same note comes once more: that is a new edit of a person's each time. **Nothing goes round by itself**: only a
press puts one back, never a sync, and a test holds that two devices at rest have nothing more to say after it. Where the thing is open on the screen, it is read again there.

**How the first device comes to have its own**, without each file's sync being twice as dear: it asks only as another's version is put over a file here
(`Items::file`, where what stood is read already to see that it is what it was). Was that version this device's own last word, as its own list
says (`Version::device` is this one), and is what comes not made from it? Then what stood is written to `sync/kept` first. That is one small write
more for a file changed on both, and nothing for any other. What the newer was made from is known only with hunt/platform's merge, whose
lines say it; without it every edit made elsewhere on top of one's own would be put aside too. So this stands on that merge as well.

**A thing deleted since** (critic A) has *Put mine back* all the same: it comes back under its name.

**Left out of the first build**: a conversation with Ai. Putting one back takes the newer answers out of sight; joined, or kept as two conversations,
would be right, as a deck is (critic A).
