# improve/b: the builder of improvement pair B

**Branches.** This one has the notes and the designs (`docs/improve/`). Each redesign is built on `improve/<name>` and is never
merged before the rewrite is complete.

**Built:**

| Design | Branch | On top of | Critic | Stranger |
| --- | --- | --- | --- | --- |
| [Your decks from the builder's bar](../../improve/your-decks.md) | `improve/your-decks` `82301133` | `usability/first-deck` | one round, mended; none more asked for | one, mended |
| [One opponent for Siding, Format and Prep](../../improve/one-opponent.md) | `improve/one-opponent` `898b77b2` | `usability/practice` | held up, its last change made | three; the last, on a phone, reached all of eight goals |
| [A round mended, and what the record asks](../../improve/round-mended.md) | `improve/round-mended` `0608e01b` | `usability/practice` | held up, its change of words made | one, mended |
| [The pool's filters as an index](../../improve/filters.md) | `improve/filters` `fbb5e0e1` | `rust-work/r713` | held up at 6815884d, and its wish added | one at a desk, mended |
| [The phone's split view](../../improve/phone-split.md) | `improve/phone-split` `0ed58b28` | `rust-work/r710a-sync` | held up at 0ed58b28 | one |
| [A title that says it opens](../../improve/title-opens.md), for kai to take or leave | `improve/title-opens` `a7c64ef4` | your decks, one commit | no | no |

**A mend, not a redesign (B624, for 1.3.4).** With Auto save off a changed deck was lost by way of New deck. Kotlin: `improve/keep-before`, two
commits on `review/b`. Rust: `improve/keep-before-rust`, one commit on `hunt/pages`, since the two lines clash. One function in each language puts every
other deck on the builder (`DeckBuilderState.replace`, `unsaved::replace`). `improve/your-decks` has an older form of it, which gives way to this one
when it is joined.

**What moves.** No branch moves a parity lane. Each moves compared pictures, named in its page: those tests stay red on it on purpose.

**Ranking of what is left**, by what each would save against its size. New from the critic: a phone lying down, at 360 dp tall, shows no card of
the pool at all, filters or none; its words take the room.
1. **Filters on the split phone**: opening them there should give the dock to the pool. S. Needs the two branches together.
2. **"Ex" and "Si"** over the deck. S. Seen only where the row is narrow.
3. **A practice game pressed to mend it**, as a round is. S.
4. **What the app can play of a deck**, counted before a game against it. S for the count; whether it is offered is kai's.
5. **57, a tablet held upright takes the phone's dock.** M. After R7.11.
6. **Ai for someone with no key; a guide begun without Ai.** M. Their pages are not in Rust.
7. **42 and 43**, Settings and the inspector built twice over. Kotlin's own costs, to be measured in Rust first.

**Left out.** The event's field: `usability/practice` built it. 16 and 89 to 102, which both apps keep alike. 56, which is kai's.
The menus as wide as the window: in Rust every menu stops at 320 (`shell/menu.rs`).

**Next.** The lead asks this session to read, and to start no new redesign while readers are short. Read: the address guard (holds, on the
desktop), and pair A's four that held up. **Waiting for:** B198 and B199 in Kotlin, which nobody has pushed yet; and strangers on the filters on a phone. All
five have held up with critic A.

**Checks.** What was run for each is in its page. On the last commits: one opponent, its own tests, Siding, Format, events, Prep,
keeping and fingers; a round mended, its own tests, Prep, events, fingers and coverage; clippy clean on both. `webs_shots` was not run
again after the newest round of one opponent. Not run for any: Android, the whole gate, Kotlin; Shootout after the merges.
`neue-lanes`' `stale` fails on a round mended until it takes in `usability/practice`'s `c4073839`.

**Found in both apps**, told to the lead: opening another deck within 1.5 s of a change loses it, Auto save on; and pressing the
deck already open on the Decks page reads its saved copy over what is not saved. Both mended in `open_deck` on `improve/your-decks`.

**How long things take here.** `shootout` and `webs_shots` run a quarter of an hour each in a debug build. The disk is small: a full set
of `neue-pages`' test binaries is 19 GB, so do not copy them, and clear `target/debug/deps` of old ones when it fills.
