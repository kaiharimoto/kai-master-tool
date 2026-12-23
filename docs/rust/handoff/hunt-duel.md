# hunt/duel: bugs in the duel engine and the table

Brief: `docs/harness/briefs/hunt-duel.md`. Numbers B200 to B299; the next free one is **B202**.

- **Found.** B200 (in the list). B201 went to the lead by message, as FLEET asks of a fault one player could use on another.
- **In hand.** Long random duels played by Kotlin and Rust alike, through `ParityStir`: long walks for `duel-rules`, `duel-log`
  and `duel-view`, and tables wandered to at random for the lanes of words and verbs, each beside its twin. Made with
  `NEUE_PARITY_STIR` and `NEUE_PARITY_OUT`, held with `cargo xtask parity --stirred <folder>`.
- **Looked at, nothing found.** Random hands on the table's page (mouse, fingers, keys, lines, replays, a window of any size):
  about 60 seeds of 350 steps, no panic, the kept file always level with the log, and with "my seat only" no name of the
  other player's that this seat had not seen.
- **Next.** The comparison itself; two devices sent odd messages; the engine's own tables; the real window under Xvfb.
- **Decided.** Maven refuses many requests at once (429): run Gradle again until it has all it needs.
