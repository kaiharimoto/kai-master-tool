# R7.13: the builder's search pop-out, card lists, sets of groups and the deck that leans

Brief: `docs/harness/briefs/r713.md`. Branch `rust-work/r713`.

- **Done**: 1 sets of groups (`sets.rs`, `core/deck/group_sets.rs`), 2 the groups in numbers (`slides.rs`,
  `core/deck/group_stats.rs`). The deck's row can be pressed: Groups, Foil, Extra, Side and how the groups stand.
- **In hand**: the five lanes `group-sets`, `group-stats`, `card-lists`, `text-first`, `desk-lean` are written
  (`ParityBuilder.kt`, `builder_pieces.rs`, its wrong ports). Kotlin has not written their fixtures yet, so
  `neue-lanes` fails until it has.
- **Next**: 3 lists of cards, 4 the search pop-out, 5 the card read large, 6 the lean, 7 the phone's preview.
- **Pictures**: Kotlin's studio can be built in a cloud session (Google's servers answer). Maven Central says 429 often:
  run Gradle again until it is through.
- **Decided**:
  - Kotlin can rename a list only in code nothing calls (`NeueState.renameList`), so the page offers no rename.
  - A dialog may stand at a point (`Stands::At`), turn by itself (`Dialog::ambient`, `lives`) and end on Enter (`over`).
