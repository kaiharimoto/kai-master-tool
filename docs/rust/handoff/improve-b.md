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

**A mend, not a redesign (B624, for 1.3.4).** With Auto save off a changed deck was lost by way of New deck, and by a file or a code.

| | Branch | On top of | State |
| --- | --- | --- | --- |
| Kotlin | `improve/keep-before` `089f7a8c9`, two commits | `review/b` | With critic A |
| Rust | `improve/keep-before-rust` `1e1f2ab92`, one commit | `hunt/pages` | With critic A |

One function in each language puts every other deck on the builder: `DeckBuilderState.replace`, `unsaved::replace`. **What critic A finds, the
hunter of the pages mends.**

## What each must mind when it is joined

Clashes were tried on 23 December at 22:55 UTC, against `rust-work/r713` and the lead's branch as they stood. None of the bases is in the
lead's branch yet, so the base goes in first and takes most of them with it.

| Branch | Clashes with R7.13 | With the lead's | What git will not say |
| --- | --- | --- | --- |
| one-opponent | `duel/mod.rs`, `shell/mod.rs`, `neue-host/lib.rs`, `duel_hands.rs` | `duel/mod.rs`, `duel_hands.rs` | None of the four is its own work: they are `usability/practice`'s. See the first point below |
| round-mended | The same | The same | `still_asks.rs` needs its row in `coverage.rs`'s `OWN` list; pair A's branch has the same list |
| filters | `tests/lists.rs` | none | R7.13 has gone on since: read its newest `filters.rs` before taking this one's |
| phone-split | 16 files, from R7.10a and R7.13 having grown apart | `manifest.json`, `tests/common/decks.rs` | Settle the two slices with each other first, then take this branch's own two commits' files: `builder.rs`, `panes.rs`, `fingers.rs` |
| your-decks | `builder.rs`, `inspector.rs`, `pages/builder.rs`, `shell/dialog.rs`, `shell/keys.rs` | none | See the second point below |
| title-opens | The same | none | One commit over an older your-decks; no clash with the newest. kai's to take or leave |
| keep-before | none | none | The lanes' pins of `DecksPage.kt` move in the same commit |
| keep-before-rust | 14 files | 4 files, three of them Kotlin's | Its own files are `unsaved.rs`, `imports.rs`, `library.rs`, `pages/decks.rs`; the rest is `hunt/pages`' |

1. **Your decks with one opponent.** A deck opened has to tell Siding that it is the one chosen (`library::chosen`, on one-opponent). Your decks and
   keep-before-rust both only turn the page when the deck pressed is the one already open, so `open_deck` needs that call there. The
   test is `a_deck_opened_is_the_one_sided_even_where_the_builder_had_it`, which does not go through the Decks page: add that way to it.
2. **Your decks with keep-before-rust.** Two forms of one rule, clashing in seven files. **Take keep-before-rust's** and drop your-decks' `Unkept`,
   `keep_before_another`, `Next` and `Unsaved`. Its `imports::pasted` and the menu's New deck then go through `unsaved::replace` and
   `unsaved::new_deck`. Keep the tests of both. A pasted deck should then be asked for like the others, which your-decks does not do.
3. **Filters with the phone's split view.** Both draw the pool's header and the dock. Filters are at Pool alone (`filters_shown`), and take the dock
   there (`turn_filters`); the split view's one row of words stays as it is. After the join: at Split, `Filters` pressed goes to Pool; the
   pool stands still under a finger adding cards; both branches' tests of the phone pass.
4. **kai's word on the phone's tabs** (Duel in Shootout's place) touches none of these.

## What critic A may still ask of B624

- **An edit made while the one before is being saved.** Kotlin saves again until nothing is owed. Between the read of the next deck and its
  taking the place an edit is still lost, as it was before this: a few milliseconds.
- **Two presses in a row.** Two deals can wait on one save; the second then finds the first one's deck. Not tried.
- **New deck is no longer there at once** when something is owed: it comes when the save ends. Nothing in the app was found to count on it,
  and one older test did.
- **The words when a save fails** are the builder's one message in Kotlin, and "Couldn't reach the card database" can take their place.
- **In Rust a page turned to closes an open dialog.** A file had closed its own question that way, mended and tested. A way that turns the page after
  asking would do it again.
- **Ai's new deck when the library refuses.** The planted mistake got past the first form of its test. The test is stricter now, and the mistake
  was not planted again.
- **Not run:** either app by hand, an emulator, Rust's Android build, and Kotlin's whole `:neue` run after the last change to two tests (723 of 724
  before it, the one being mended since).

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

**Where it stopped.** This session is closed on the lead's word, 23 December. No redesign is half built. All five have held up with critic A.
**Still wanted:** a stranger on the filters on a phone. The round mended's newest words have not been tried by one either.
Read for others: the address guard (holds at `56e527f29`, on the desktop) and pair A's four that held up. B198 and B199 are reviewer B's.

**Checks.** What was run for each is in its page. On the last commits: one opponent, its own tests, Siding, Format, events, Prep,
keeping and fingers; a round mended, its own tests, Prep, events, fingers and coverage; clippy clean on both. `webs_shots` was not run
again after the newest round of one opponent. Not run for any: Android, the whole gate, Kotlin; Shootout after the merges.
`neue-lanes`' `stale` fails on a round mended until it takes in `usability/practice`'s `c4073839`.

**Found in both apps**, told to the lead: opening another deck within 1.5 s of a change loses it, Auto save on; and pressing the
deck already open on the Decks page reads its saved copy over what is not saved. Both mended in `open_deck` on `improve/your-decks`.

**How long things take here.** `shootout` and `webs_shots` run a quarter of an hour each in a debug build. The disk is small: a full set
of `neue-pages`' test binaries is 19 GB, so do not copy them, and clear `target/debug/deps` of old ones when it fills.
