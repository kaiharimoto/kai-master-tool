## R6.7c: Ai's tools, answered

What Ai may ask of the app, answered in Rust by the same state the person's clicks change (`neue-pages/src/tools/`). One host judges
each call by the person's tiers and asks them first where they said so; then a group answers: decks, cards, webs and siding, memory and the
guide, numbers, the web and rulings, the meta, Prep, Shootout, the duel table, what Ai learned, a deck's brain, courses, seminars and the
World. A tool whose page or model is not here yet says "not in this version".

**How it was checked**
- **Beside Kotlin**: its builder plays 2,628 calls in 17 groups through Kotlin's real host and the port, and the answers agree. The port's
  half passes at `44c45c796` when critic A runs it, with `tools_crews` (25) and `tools_learn` (20).
- **Read by critic A**, each group beside its Kotlin but Shootout, whose Kotlin was read only through its scenes. The policy
  (`policy.rs`) was the security session's to read.
- **Odd calls**: some 570 through both apps (counts past any limit, wrong kinds, blank fields, half an emoji), and 189 more written by
  another session. In the World, about 40 in Rust alone: paths out of it, scripts with no end, too deep or too large, two calls at once.
- **Mistakes planted** by its builder: 7,248 of 8,494 caught, and 343 of 400 in the World's file. Critic A planted 17 in what Ai learned: 16 caught,
  and the last changes nothing.

**Found in review and mended**
- Any tool that broke down closed the app, since the crash hook ends the process before anything is caught. A test now has the real hook in
  a process of its own. Android's hook has the same line.
- Moving a card that is nowhere in the deck was one such. It is an answer now.
- `hand_odds` took a deck of any size, and a huge one all the memory there is. It stops at 1,000 cards; Kotlin does not yet (B663).
- A line of Ai's stopped between two steps stayed "playing", and Esc did nothing on Duel.
- A blank name made a web with no name. A replay held out for one deck's exam could be read through another deck's course, as in Kotlin.
- Two spellings: "Sept" for "Sep", and a pattern's id that Kotlin would not have known.

**Left**
- An answer given after Stop leaves the panel saying a tool is at work (`tools/improve/attack-late-answer.patch`). With its builder.
- `hunt/ai`'s B426 to B428 and the rest of the security session's list are still to be taken in.
- **Not held**: Android's half of the crash hook has no test, and the mends were not linted for Android. Nothing was tried in a window with a
  real model. 865 planted mistakes got through and were not all read; 381 were never reached.
