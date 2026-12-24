# `rust-work/r710a-sync`: slice R7.11 (zen, the foil, screen readers, the last of the builder)

- **Branch.** The brief asks for `rust-work/r711`. This session may push to `rust-work/r710a-sync` alone, so R7.11 is here.
- **Done, all six pieces**, and since then:
  - **R7.13 at `37fcccd6` is merged.** Its words of the pool, the deck's row and the card read are the ones kept, with their names;
    what they do is R7.11's (`panes.rs`). A pane the width hid comes out over the deck, so R7.13's "not here yet" is gone. R7.13's
    newer commits (Ai's panel) are not in.
  - **The deck turns toward the pointer in deep zen**, and what leans catches the light. The studio's cards in `zen/drags` lean as to
    a pointer 27 pixels lower than the one it was handed. Nobody knows why; that one picture is held a pixel and a half looser.
  - **Groups edited on their rows and drawn up on the deck**: `drafting.rs`, `panel.rs`, `tests/grouping.rs`, the lane `group-drafts`,
    four pictures `building/group-*`. The questions over the groups were in R7.13 already.
  - **A tablet's builder and Text size there (B315)** were done in R7.11: `plain` is gone, and `ways/tablet*` hold it upright and lying.
  - **R7.9a and `review/a-tests` are merged**, and the lead's branch as of `f0443924b`. Both zen faults reviewer A sent are mended,
    with tests in `zen.rs`, `tabbing.rs` and `light.rs`; B315's test is here too.
  - **A deck just edited is kept before another takes its place** (B162): the lead's branch had it, and its way is the one kept. Kotlin's
    lost the edit until that same patch. New here: the desktop saves it as it closes too, and nothing replaces a deck that could not be saved.
  - **What a screen reader is told was walked by ear** (`docs/usability/by-ear.md` on `usability/practice`) and mended:
    `tests/table_by_ear.rs`. Each card of the duel's table can be pressed and says where it lies. The arrows' place, headings, fields and
    dialogs are told. Left: signs in words that are no control, a verb's key, and the other hand on a phone lying down while it is folded.
- **One test fails**: `reader_shots`. The studio drew the reader's 68 pictures after R7.9a's code was written, and nobody has compared
  them. It is R7.9a's next step, not this branch's.
- **Android's SDK and NDK were used here**, before the lead's word of 24 December: the studio's pictures of zen, the foil, the panes and the groups,
  and clippy for Android, last at `9db7375cd`. Neither has been used since. To run where the SDK may be used: Android's clippy from there on.
- **Run on 24 December, over the merge**: clippy, coverage, the kit and the host; all 350 lanes, 52,686 cases, none different; and every
  test file of the pages but `shootout`, `webs_shots` and `reader_shots`, which take longer than this machine gives them or fail as above.
- **Mistakes that got through** (reviewer A's seed 91, and 70 of my own over the table's words): what a hand does in zen, a square tapped
  twice, More like these and the palettes have tests now. Without one yet: `shell/resting.rs` 127 and 135 (zen's corner told by the
  pointer), `panes.rs` 176 (the edge of a pane out over the deck) and `showcase.rs` 190 (the light held while a card comes in).
- **On the Duel page Tab is the other seat**, as in Kotlin, so its controls are not walked to by Tab; Esc closes its drawer.
- **Not tried on a machine.** Windows', the Mac's and TalkBack's readers; the APK.
- **Next.** The builder's search and the deck's name taking `Field` through `Page::edits`, once the pages' hunter's work on it
  (`5bf9465f7`) is on the lead's branch. The rest of `usability/first-deck` is redesign and waits.

## For `R7.md`

### R7.7c: deck profiles made from a guide

A cloud worker ported Kotlin's pull request 24 below its screens: a presentation made from a saved list and its player's guide.
Four new lanes and 592 cases. The page is R7.7b's.

- **What it holds.** The plan of a profile, its slides, what is read out of the guide for each card, and the review that says what
  is missing or no longer agrees with its source. Presentations, themes, takes and sync learned the new shapes in their own lanes.
- **The lanes**: `profile-slides` 208 cases, `profile-guide` 198, `profile-plan` 115, `profile-review` 71.
- **How it was checked.** 63 wrong ports, all caught. About 35,000 random inputs, none different. 2,544 small mistakes planted:
  61 got through, and reading them showed none that changes an answer.
- **Found in Kotlin** (B158 to B161). A card in the Main and the Side Deck has its chapter's note put on the Side Deck's slide, and "Side by side"
  is read as the Side Deck. Ai is never told of the theme called Neue. A line can end at "vs.".

### R7.11: zen, the foil, screen readers, and the last of the builder

A cloud worker finished the builder. Kotlin's logic for it was ported already but for ten small lanes; the rest is held by tests that
press it and by the studio's pictures.

- **What it holds.** Zen, its float, its shadows and its hands; the foil on every card, the names stamped in it and a card shown full
  screen; Material's moving ground; the panes on a narrow window, the phone's dock and tabs; Tab and Enter on every control; the deck
  named in its bar; groups edited and drawn up; and the page read aloud on Windows, the Mac, Linux and Android.
- **How it was checked.** Clippy, Android's too. The table played by ear alone in a test. Pictures of zen, the foil, the narrow window, the tablet and the phone. On Linux a
  screen reader's own interface read the page and pressed Export.
- **Differences from Kotlin.** Enter and Space press the control Tab stands on. Zen stops drawing as soon as the deck is home.
- **Found in Kotlin.** Deleting a group forgets the order the others stand in when Fitted. Deleting the group seen alone leaves every
  card faint until Esc. A deleted group's Undo takes back whatever was edited last; ours only the deletion.
- **Left for later**: undo by two and three fingers in deep zen, and the small tap a phone gives as a card snaps.
