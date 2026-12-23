# hunt/duel: bugs in the duel engine and the table

Brief: `docs/harness/briefs/hunt-duel.md`. Numbers B200 to B299; the next free one is **B204**.

- **Found.** B200 (in both), B202 (Rust's, mended with its test), B203 (Rust's, open). B201 went to the lead by message, as
  FLEET asks of a fault one player could use on another; it is not in the list.
- **Kotlin against Rust, no difference.** `ParityStir` now also makes long walks for `duel-rules`, `duel-log` and `duel-view`
  (160 moves, undone and redone at random), forks along them, tables wandered to at random for the lanes of words and verbs,
  each beside its twin, and the engine's and the search's tables strewn with the reference's cards. About 5,300 cases held.
  CI makes 0 to 199 of each; tried by hand: 0-399 of the table's, 5000-5399, 0-119 of the engine's.
- **Looked at, nothing found.** Random hands on the table's page (mouse, fingers, keys, lines, verbs, replays, a window of any
  size, 1 by 1 included): about 90 seeds of 350 steps. A guest's messages, made up or spoiled: 2,300. A host's, spoiled: 140
  that read. A duel's file and a replay, spoiled: 160 that read. No panic, the kept file always level with the log, no name a
  seat had not seen.
- **Known and left.** A table that holds one card twice, which only a damaged file or message makes, never stops drawing.
- **Next.** The mapper, the stress tests and the goldfish on strewn tables; the coach; the Lounge's rules; the real window
  under Xvfb.
- **Decided.** Maven refuses many requests at once (429): run Gradle again until it has all it needs.
