# usability/practice

Usability of practising (test hand, duel, replay, Shootout) and preparing (event, field, siding, drills, decklist, the day).

- **Done:** my first walk (`docs/usability/practice-first-impressions.md`); one stranger through practising on 1.3.0; findings in
  `docs/usability/`: `test-hand`, `duel-against-the-app`, `event-field`, `replay`, `shootout`.
- **Built in Rust, on this branch:** New duel asks who you play; New hand; a card's menu stays under the pointer
  (`pages/duel/setup.rs`, `bar.rs`, `mod.rs`); Shootout's answers whole on a phone, no "Cards" under cards of a deck without
  groups (`pages/shootout/`). To take the pages without the code, take `docs/usability/` by its path.
- **In hand:** a second stranger on the redesigned test hand, then one on preparing for an event.
- **Next:** siding, drills, the decklist, the day; a friend on another device; the phone, counted. Then the field's small fixes.
- **How to run it:** the newest `neue-v*` `.deb`, `dpkg -x`, `Xvfb` with `openbox`, `xdotool` and `import`; an empty `HOME`
  and `-Duser.home` given through `JAVA_TOOL_OPTIONS`. Rust: `neue-preview --scene fixtures/ui/builder`, which needs
  `libxkbcommon-x11-0`.
- **Checks:** every `neue-pages` duel test passes but `duel_shots`, whose pictures `alone` and `setup` differ from Kotlin's
  on purpose. Shootout: 71 of 72 passed, and the last passes since its row was made taller; not run whole again.
  Not run: clippy, the rest of the workspace, parity, `duel_solve` (the run stopped before its result was read).
- **Decided:** all of it stays on this one branch, the only one this session may push to. Pictures of the real pool stay on
  the machine. New duel always offers the Builder's deck.

## Bugs found, for the hunters

1. **A card's menu slides from under the pointer** in Kotlin (`DuelChrome.kt`, `VerbStrip`) and in Rust. Test hand, click a card
   in the hand, go to its menu: the menu drops two rows. Mended here in Rust.
2. **A menu of choices covers the window's width**, its words at the far left: New duel, Across the table; Prep, The field.
   `NuKit.kt:324` gives the list a least width and no greatest, where every other menu has one of 320. Not looked for in Rust.
3. **A duel is lost to the next one** unless kept by hand, though New duel says "The duel is kept as you play"
   (`Duels.start` saves over `current.json`). In both.
4. Format says "Star the decks you play" beside a button named "Mine".
5. On a phone a card's "ATK / DEF" is cut after the stroke on the table for two.
