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
- **Not tried on a machine.** Windows', the Mac's and TalkBack's readers; the APK.
- **Next.** The deck's name and the search beside `usability/first-deck`, `library::keep_before_another` beside Kotlin, and whatever
  reviewer A finds.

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
- **How it was checked.** Clippy, Android's too. Pictures of zen, the foil, the narrow window, the tablet and the phone. On Linux a
  screen reader's own interface read the page and pressed Export.
- **Differences from Kotlin.** Enter and Space press the control Tab stands on. Zen stops drawing as soon as the deck is home.
- **Found in Kotlin.** Deleting a group forgets the order the others stand in when Fitted. Deleting the group seen alone leaves every
  card faint until Esc. A deleted group's Undo takes back whatever was edited last; ours only the deletion.
- **Left for later**: undo by two and three fingers in deep zen, and the small tap a phone gives as a card snaps.
