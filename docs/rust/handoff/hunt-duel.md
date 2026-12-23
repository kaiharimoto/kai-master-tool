# hunt/duel: bugs in the duel engine and the table

Brief: `docs/harness/briefs/hunt-duel.md`. Numbers B200 to B299; the next free one is **B212**.

- **Found.** B200, B205 to B211 (in both, or in Kotlin alone), B202 and B204 (Rust's, mended with their
  tests), B203 (Rust's, open). B201 went to the lead by message, as
  FLEET asks of a fault one player could use on another; it is not in the list.
- **Kotlin against Rust, no difference.** `ParityStir` now also makes long walks for `duel-rules`, `duel-log` and `duel-view`
  (160 moves, undone and redone at random), forks along them, tables wandered to at random for the lanes of words and verbs,
  each beside its twin, and the engine's and the search's tables strewn with the reference's cards. About 5,300 cases held.
  CI makes 0 to 199 of each; tried by hand: 5000-5399 of the table's, 0-119 of the engine's, and 0-199 of all 201 lanes that
  take random inputs (92,550 cases).
- **The real window** runs under Xvfb with `--scene fixtures/ui/builder`; it needs `libxkbcommon-x11-0`, and `xdotool` drives it.
  A storm of keys and drags, the window made 60 by 40 mid-drag and put away with a key held: it goes on, at 0 % at rest.
- **Looked at, nothing found.** Random hands on the table's page (mouse, fingers, keys, lines, verbs, replays, a window of any
  size, 1 by 1 included): about 90 seeds of 350 steps. A guest's messages, made up or spoiled: 2,300. A host's, spoiled: 140
  that read. A duel's file and a replay, spoiled: 160 that read. No panic, the kept file always level with the log, no name a
  seat had not seen.
- **Known and left.** A table that holds one card twice, which only a damaged file or message makes, never stops drawing.
- **Next.** The mapper, the stress tests and the puzzles have strewn decks and tables too; the wide runs over them. Then the
  Lounge's rules, the records and what is counted from them.
- **Decided.** Maven refuses many requests at once (429): run Gradle again until it has all it needs.
