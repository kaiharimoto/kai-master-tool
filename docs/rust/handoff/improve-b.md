# improve/b: the builder of improvement pair B

**Branches.** This one has the notes and the designs (`docs/improve/`). Each redesign is built on `improve/<name>` and is never
merged before the rewrite is complete.

**Built, waiting for the critic and for a stranger:**

| Design | Branch | On top of | Asked for a stranger |
| --- | --- | --- | --- |
| [Your decks from the builder's bar](../../improve/your-decks.md) | `improve/your-decks` `ccd6c2fc` | `usability/first-deck` | yes, of the first hour |
| [One opponent for Siding, Format and Prep](../../improve/one-opponent.md) | `improve/one-opponent` `a290a492` | `usability/practice` | yes, of practising |
| [A title that says it opens](../../improve/title-opens.md), for kai to take or leave | `improve/title-opens` | your decks, one commit | no |

**Ranking of what is left**, by what each would save against its size:
1. **The filters' first page**: Type, Level and Attribute before anything else. M. Every search. Waits for R7.13's search pop-out.
2. **The phone's split view**, half a row of cards under six rows of words. M. Waits for R7.11.
3. **A logged round pressed to mend it, and the record needed after a loss.** S. Practising left it to this pair.
4. **"Ex" and "Si"** over the deck. S. Seen only where the row is narrow.
5. **What the app can play of a deck**, counted before a game against it. S for the count; whether it is offered is kai's.
6. **57, a tablet held upright takes the phone's dock.** M. After R7.11.
7. **Ai for someone with no key; a guide begun without Ai.** M. Designed and tried; their pages are not in Rust.
8. **42 and 43**, Settings and the inspector built twice over. Kotlin's own costs, to be measured in Rust first.

**Left out.** The event's field: `usability/practice` built it. 16 and 89 to 102, which both apps keep alike. 56, which is kai's.
The menus as wide as the window: in Rust every menu stops at 320 (`shell/menu.rs`).

**Next.** 3, on `improve/one-opponent`'s base, unless the critic writes first.

**Checks.** Your decks: in its page. One opponent, on its last commit: Siding, Format, events, Prep, keeping and its own tests pass (176);
clippy clean. The suites beside them passed on the commit before the merge. Its pictures (`webs_shots`) are running as this is
written. Not run for either: Shootout's suite after the merge, Android, the other crates but `neue-store`.

**Found in both apps**, told to the lead: opening another deck within 1.5 s of a change loses it, Auto save on; and pressing the
deck already open on the Decks page reads its saved copy over what is not saved. Both mended in `open_deck` on `improve/your-decks`.

**How long things take here.** `shootout` and `webs_shots` run a quarter of an hour each in a debug build; copy the test binaries
out of `target` and run them beside the rest while building goes on.
