# Neue UI — the boards

The pictures are the spec (`NEUE-UI.md`): real screens of the app drawn to the system, at 2×, each in Light and Dark,
and beside it the same screen in Master UI as the app draws it today.

| Board | What it shows |
|---|---|
| `00-specimen-light` / `-dark` | the system on one page: three sizes, two weights, the tokens, the grid (shown here only), every purpose without a box |
| `01-builder` | the builder with lab and its groups (Fitted), a card selected, a group row hovered, a card in the inspector |
| `02-decks` | the library: covers as square art, a table with no rules, one row hovered with its actions |
| `03-settings` | Settings: sections named in module 1, rows from module 3, choices as words, Material waiting |
| `04-dialog` | a dialog (New opponent) on its paper field over the veil (kai, 2026-12-08): fields with labels above, choices, the action to press last in Medium |
| `05-menu` | a card's right-click menu on a ground of paper (recommended); no Master UI picture beside it (the studio shots here open no context menu) |
| `06-ai` | the Ai panel docked in the inspector's place, mid-conversation: tool lines, a plan, cards as art, a check, the composer |
| `07-duel` | the duel table: the bar's verbs, the score column, phases in words, the chain, the log, the keys |
| `08-prep` | Prep's event: the countdown, readiness, the match win to expect, the field as a table with no rules |
| `09-phone-builder` | the phone upright: the deck's 10 × 4, the dock, the tab bar in words |
| `10-phone-decks` | the phone's library |
| `11-palette` | the command palette over the veil, the keys' place framed by the cursor's marks |
| `20-selection-light` | two honest ways to say which option is chosen |
| `21-cursor` | the new cursor (kai's triangle, its caption bare type) in every state, and focus as a small triangle |
| `22-play-marks` | the marks on cards and play surfaces, Master UI today beside their quiet Neue redraw (kai: chrome only) |
| `23-menu-veil-light` | the other way to put a menu over the page |
| `24-chessy` | Chessy as `chessy`, lower case, an emoticon, terminal style: four treatments in four places, her twenty moods, still and moving |

`NN-name.png` (no suffix) is the comparison: Master UI, Neue Light and Neue Dark side by side at 1×. Master UI's
pictures are the studio's (`tools/shoot.sh`) on `main` at 618733c; the builder's and the duel's are CI's own shots of
that commit.

**How they are made.** `src/boards.py` writes each screen as HTML placed on the grid of `NEUE-UI.md` §2 in Instrument
Sans from the app's own font files; `src/render.cjs` photographs it in Chromium at 2×; `src/compare.py` makes the
comparisons. The card art is YGOPRODeck's, fetched by `src/fetch_cards.py` into `src/cards/` and never committed.

    python3 docs/neue-ui/boards/src/fetch_cards.py
    python3 docs/neue-ui/boards/src/boards.py
    NODE_PATH=$(npm root -g) node docs/neue-ui/boards/src/render.cjs
    python3 docs/neue-ui/boards/src/compare.py <folder of Master UI shots>

Ai's face is drawn from the app's own traced geometry (`src/avatar.py` reads `AvatarGeometry.kt`), as `AiAvatar` draws
it at rest; the duel's card backs are the app's own `card_back.png`. No stand-ins.
