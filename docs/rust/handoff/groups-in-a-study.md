# A study's groups, chosen and not written (B1725, the form)

By r76b, 1 January 2027. Not built. Critic A came upon `{"Starters": ["Card A", "Card B"]}` in a form of Instruments: that is how a script says it, and nobody else.

**What is there.** Four fields of the studies' forms want JSON (`FieldKind::Json`, `neue-core/src/world/instrument_form.rs`):

| Field | In | Left empty it is |
| --- | --- | --- |
| Groups | Openings, and wherever else `GROUPS` stands | The deck's own groups |
| Roles | Optimize | Nothing: it has to be written |
| Combos | Combos | The deck's saved combos |
| Field | Siding | The event's field |

So three of the four are right with nothing typed, and the form does not show it: it says so in grey, after the JSON. *Conditions* does it well already: the groups of the deck in the builder stand under it as words to press.

**What I would build, smallest first:**

1. **Groups and Combos say what they will use.** In place of the empty box stand the words "The deck's own groups", and under them the groups, each with how many cards it has. Pressing one
   leaves it out. Nothing left out sends nothing, as now; one left out sends the others with their cards. *Write them out* puts the box back, filled with what would be sent, for whoever wants it.
2. **Field** the same: "The event's field", and its decks with their shares. Nothing is left out here; *Write it out* is the way to another.
3. **Roles** is the one that cannot be empty, and needs more: a line for each group with two numbers, the fewest and the most, begun at the count it has. Every line may be taken out, and one added by name.

**What it takes.** The first two: two kinds of field beside `Json` in `instrument_form.rs`, what they send worked out there and tested without a window, and about a hundred lines in
`neue-pages/src/pages/world/studies.rs`. The third is as much again. The groups come from the builder's open deck (`studies::groups`); where another deck is chosen in the form, its own are to be read from
the library first, or the words would name the wrong deck's. That is the one thing to get right. *Conditions* has that fault today: it offers the open deck's groups whichever deck is chosen.

What a script or Ai sends stays JSON and is not touched. The kept answers of the forms' lane list each kind of field, so they change with it.

**To be shown to kai first**, as it is new to look at: the form of Openings with the groups under it, and Optimize with its lines.
