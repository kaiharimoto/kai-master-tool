# usability/practice

Usability of practising (test hand, duel, replay, Shootout) and preparing (event, field, siding, drills, decklist, the day).

- **Done:** my first walk (`docs/usability/practice-first-impressions.md`); three strangers, one at a time: practising on 1.3.0,
  the redesigned test hand, preparing for an event on 1.3.0. Findings in `docs/usability/`.
- **Built in Rust, on this branch:** New duel asks who you play; New, Previous and Next hand; a card's menu stays under the
  pointer; two players told apart by name; the deck stays still while siding; Shootout's answers whole on a phone; an event's
  field typed on Plan; Siding lists that field; the Decklist page says when a deck is not legal; a removed round comes back.
  To take the pages without the code, take `docs/usability/` by its path.
- **In hand:** a fourth stranger, on all of that.
- **Next:** what they find; the decklist, drills and day as pages of their own; the phone, counted. No user guide yet.
- **How to run it:** the newest `neue-v*` `.deb`, `dpkg -x`, `Xvfb` with `openbox`, `xdotool` and `import`; an empty `HOME`
  and `-Duser.home` given through `JAVA_TOOL_OPTIONS`. Rust: `neue-preview --scene fixtures/ui/builder`, which needs
  `libxkbcommon-x11-0`.
- **Checks:** clippy on `neue-pages` was clean before the event's field was built. The prep tests pass on the newest code, siding
  and webs on it but for the last few lines, the duel page, hands and net tests before it. The picture tests differ from
  Kotlin's on purpose: `duel_shots` in `alone` and `setup`; `decks_shots` or `webs_shots` in `day`, `siding-none`, `siding-extra` and `setup-first-phone`
  among others, and Plan's pictures will too. I read only the first differences of each. Never run: the rest of the
  workspace, and parity.
- **Decided:** all of it stays on this one branch, the only one this session may push to. Pictures of the real pool stay on
  the machine. New duel always offers the Builder's deck.

## Bugs found, for the hunters

1. **A card's menu slides from under the pointer** in Kotlin (`DuelChrome.kt`, `VerbStrip`) and in Rust. Test hand, click a card
   in the hand, go to its menu: the menu drops two rows. Mended here in Rust.
   **The mend alone, for the reviewer:** `docs/usability/patches/card-menu.patch`, one commit with its test, made on the lead's
   b6a9d70b (`git am`). The lead asked for it on `hunt/card-menu`; this session may push to its own branch only.
2. **A menu of choices covers the window's width**, its words at the far left: New duel, Across the table; Prep, The field.
   `NuKit.kt:324` gives the list a least width and no greatest, where every other menu has one of 320. Not looked for in Rust.
3. **A duel is lost to the next one** unless kept by hand, though New duel says "The duel is kept as you play"
   (`Duels.start` saves over `current.json`). In both by the code.
   Tried in 1.3.0: New duel, Shuffle and draw, both dice thrown, New duel, Shuffle and draw. `current.json` then held only the
   new duel, no other file had the first, and Replays said "No replays yet".
4. Format says "Star the decks you play" beside a button named "Mine".
5. On a phone a card's "ATK / DEF" is cut after the stroke on the table for two.
6. **Rust only: the card panel in the Builder presses nothing.** Its `−` and `+` for copies and its folds are drawn with no press
   (`neue-pages/src/inspector.rs`, `amount` and `fold`). In Kotlin they work. Neither REMAINING nor BUGS names it.
7. **Rust only: a duel begun from a dialog stayed half-dealt** until something was pressed. Mended here (`pages/duel/mod.rs`, `settle`).
8. **Rust only, Linux: a new account may have nothing kept.** Where `~/.local` does not exist yet, the preview refuses to make its own
   folder ("it holds …/neue-master-tool, which the Kotlin app uses") and runs with no library, no pool and no settings. Seen
   with an empty home; it works once `~/.local/share` is there. `neue-profile/src/lib.rs`, where `make` checks each folder on
   the way down as if it were the preview's own.
9. **Rust only, Linux: Import does nothing where the system has no file chooser** (no `zenity`), and says nothing.
10. **Rust only: a bullet in a card's text is an empty box** in the Builder's card panel.
11. An event with no games says "Practise next: … against" and a long code, where the deck has no games yet
    (`PracticePlan`, the name falls back to the key). In both; mended here in Rust.
