# usability/practice

Usability of practising (test hand, duel, replay, Shootout) and preparing (event, field, siding, drills, decklist, the day).

- **Done:** my first walk (`docs/usability/practice-first-impressions.md`); a stranger through practising on 1.3.0 and a second
  through the redesigned test hand; findings in `docs/usability/`: `test-hand`, `duel-against-the-app`, `duel-with-a-friend`,
  `event-field`, `siding`, `replay`, `shootout`.
- **Built in Rust, on this branch:** New duel asks who you play; New, Previous and Next hand; a card's menu stays under the
  pointer; two players are told apart by name; the deck stays still while siding; Shootout's answers whole on a phone; the
  day's list says Done and To do. To take the pages without the code, take `docs/usability/` by its path.
- **In hand:** a stranger preparing for an event on 1.3.0.
- **Next:** a third stranger on Previous hand; the drills, decklist and day written up; the phone, counted. Then the field.
- **How to run it:** the newest `neue-v*` `.deb`, `dpkg -x`, `Xvfb` with `openbox`, `xdotool` and `import`; an empty `HOME`
  and `-Duser.home` given through `JAVA_TOOL_OPTIONS`. Rust: `neue-preview --scene fixtures/ui/builder`, which needs
  `libxkbcommon-x11-0`.
- **Checks:** `neue-pages` whole at the second commit of code: all but `duel_shots`, whose pictures `alone` and `setup` differ
  from Kotlin's on purpose. Since then its duel page, hands and net, siding, prep and webs tests pass. Not run since:
  clippy, `duel_shots`, `webs_shots`. Never run: the rest of the workspace, and parity.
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
6. **Rust only: the card panel in the Builder presses nothing.** Its `−` and `+` for copies and its folds are drawn with no press
   (`neue-pages/src/inspector.rs`, `amount` and `fold`). In Kotlin they work. Neither REMAINING nor BUGS names it.
7. **Rust only: a duel begun from a dialog stayed half-dealt** until something was pressed. Mended here (`pages/duel/mod.rs`, `settle`).
