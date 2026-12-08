# Release notes — neue-v1.2.23 / v1.4.98

*After neue-v1.2.22 / v1.4.97.* A checkpoint of fixes: **two faults at the deck and the World**, **the reader's guide's
spacing**, and **Claude at your desk made dependable when it starts and reviews crews**. The deck, World and guide fixes
reach the APK; the operator's are the desktop's alone. No stored preference, schema or deck-file payload changes.

## Fixes

- **A double-tap beside a selected card reaches the card under the finger.** A selected card stands 5 % larger, and its
  hover area had grown with it: a tap 2 px into its neighbour was taken by the selected card and spent on nothing. The
  raise is now a picture only.
- **The World's Files no longer closes the app** when a world's files arrive unsorted (a mounted folder beside the
  world's own): each folder is named once, in path order. The crash was not in any kept journal, so no fingerprint is named.

## The reader's guide

- **Spacing between blocks** follows the board kai chose (B): one rhythm in the reader, the PDF and the web page.
- **A callout in the wide desk's margin** is where the reader lands when its link is followed.

## Claude at your desk

- **A crew Claude starts runs as your own Start does.** A Study started through the operator now studies the open deck
  (it had no deck, so every write was refused), and the crew's root is told in its brief what it may change.
- **Reading the guide is a read**: a look-only crew, or one scoped to another deck, can read a guide chapter.
- **A crew root's writes wait in the crew's review** with Keep and Undo, as a worker's do, and are held for your own Keep
  when the root read from outside the app.
- **A refused call says what holds it.** When Ai's unread message holds a change, the refusal hands over the message's
  number and how to read it, and a connected session is told when its list of tools has changed.

## Measuring

- The memory soak counts a crew as a crew and can read the runtime's own native-memory split; the minute line in
  `logs/neue.log` says the heap after the last collection. `docs/PERFORMANCE.md` holds what was measured and the
  material for the language decision, every figure marked measured or estimated.
