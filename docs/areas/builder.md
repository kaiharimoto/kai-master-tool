# The builder, the other deck pages, and the frame round them

Paths are under `rust/crates/`.

**What it does.** A deck is built from a card pool, by mouse, keys or finger, with groups drawn on it. Decks keeps the library. Siding,
Format, Prep and Shootout prepare for an event. The frame is what stands round every page: the bar, the index, dialogs, menus, the palette,
notes, Back.

## The files that matter

| File | What |
| --- | --- |
| `neue-pages/src/pages/mod.rs` | The one list of pages |
| `neue-pages/src/shell/page.rs` | What a page is (`trait Page`), and `PageId` |
| `neue-pages/src/shell/app.rs` | What outlives a page (`App`): settings, library, the deck on the builder, dialogs, notes; `app.with`, `app.held`, `app.go`, `app.note` |
| `neue-pages/src/shell/keys.rs`, `commands.rs` | What an action does; the palette and a phone's More |
| `neue-core/src/input/desk_shortcuts.rs`, `desk_mouse.rs`, `desk_touch.rs` | Every key, mouse and finger gesture, as tables. The help page draws them |
| `neue-pages/src/builder.rs`, `desk.rs`, `edits.rs` | The builder drawn; its hands; its edits and their undo |
| `neue-pages/src/pages/siding/`, `prep/`, `shootout/`, `format/` | The pages for an event. `prep/day.rs` is the day itself, on a phone first |
| `neue-core/src/layout/`, `deck/`, `search/` | How the deck is fitted, the groups' pieces, the legality, the search |
| `neue-pages/src/pages/settings/rows.rs`, `neue-core/src/settings/settings_catalog.rs` | Settings' rows; its index and search |

A page draws from the app and changes nothing while it draws: it is laid out more than once a frame, so the change would happen more than
once. What can be pressed is a name on a node (`Press`); the page is told the name
in `Page::chose`. What several pages share is a type with `Held`, made the first time it is asked for: `app.with(|x: &mut X, app| …)`.

## Add a key

1. `neue-core/src/input/desk_shortcuts.rs`: the action at the end of `DeskAction` with its name in capitals, and its row at the end of
   `ALL`: the chord, the scope it lives in, its words. `.typing()` lets it work while somebody types, which a
   chord with Ctrl may and a bare letter never.
   The same file says who may run it: if it answers or decides for the person, or opens a microphone or a camera, put it in `PERSON_ONLY_LISTED`,
   or Ai can. What Ai is told then is in `run_action`, `neue-pages/src/tools/settings.rs`, which takes every action it does not name for a
   move at the duel table; `--test tools_law` holds the words by each action's name.
2. What it does: in the page's `run` when it is a page's (`neue-pages/src/pages/builder.rs` for the deck), in `shell/keys.rs` when it is the
   window's.
3. Its palette row, where it is wanted there: a page's own in the page's `commands`, the window's in `neue-pages/src/shell/commands.rs`: `act("Deck", "Export", DeskAction::Export)`. The palette
   shows the key beside it by itself. The help and Ai's `run_action` take it from the table.
   An action that already has a palette row gains its key there, so the row's words have less room.
4. `cargo test -p neue-core --test ai_tools && cargo test -p neue-pages --test tools_law --test window_ways --test frame`, then the
   [kept answers](../../CLAUDE.md#the-kept-answers): `desk-shortcuts` and `desk-menu-bar` move, which name every action, and `ai-catalogue` where Ai
   may run it. `frame` holds a picture of the palette, to be written anew when your row is among those it shows.

Goes wrong when: two rows of one scope share a chord (the first wins, silently: search the table for yours first); a bare letter has
`.typing()`; the words in the palette and the table say different things.

## Add a setting

The field and whether it syncs are in [storage](storage.md#add-a-setting). Its row:

1. `neue-core/src/settings/settings_catalog.rs`, `ROWS`: its topic, its label, and other words that find it. The index lists them in this
   order; the page draws them in the order of step 2, which is not everywhere the same.
2. `neue-pages/src/pages/settings/rows.rs`: a `Switch` for on and off, listed in `SWITCHES`, and `self.row(label, help, …)` in the topic's
   function, at the same place and with the same label. Choices are `self.choice(…)` and a branch in `chose`. `WHEN` says on which device
   a row stands.
3. `cargo test -p neue-pages --test settings`. Two lists in the test take the new row: every topic's rows
   (`every_topic_holds_its_settings_in_kotlins_order`) and, for one that stands on a phone or tablet,
   `a_tablet_and_a_phone_have_what_is_theirs`. Then `--test settings_shots`: every row under yours has moved down in its topic's picture, which is
   [written anew](../../CLAUDE.md#the-kept-answers).

## Add a page

1. A file in `neue-pages/src/pages/` whose type implements `Page`; only `id` and `body` are required.
2. Its `mod` line and its line in `all()` in `pages/mod.rs`; its `PageId`, numeral and title in `shell/page.rs`.
3. A key: `GO_…` in the table, and `turned_by` in `shell/rail.rs`. Its name in `PAGES` in `neue-core/src/ai/ai_tools.rs`, or Ai cannot go
   there.
4. Motion or a clock: `wakes` says when the page next wants a look. Nothing said means asleep, which is right for almost every page.

## What breaks when done wrong

- **Work on the window's thread**: a search or a file read of a few milliseconds is felt on a phone. Use `work::Work`, and read what it
  found when `wakes` has the page looked at again (`Input::Tick`).
- **A deck replaced on the builder without asking**: what was not saved is lost. Go through `unsaved.rs`; `--test kept_before` holds the ways
  there are.
- **Copies counted by passcode**: an alternate artwork is the same card. Count by `model/card_identity.rs`. What is legal is asked of
  `neue-pages/src/rules.rs`, never of the format alone.

- **A siding plan changed under the person's hand by Ai.** It asks first, with both plans shown ([the tray](nights.md)). A deck may hold a second plan
  against one opponent from before one was kept for each: only the one it is sided by is counted, drilled and printed (`--test siding_second`).

- **Something of the deck that moves.** `opening.rs` (the groups' gaps) and `lean.rs` (a card selected, the lean) step in `Desk`'s tick, and `moving` or
  `wakes` says so while they do. At rest nothing is asked for. A test that puts the groups out waits for them (`hands.wait(1_000)`) before it measures a card, or
  stands still (`motion::stand_still`), as the shots do. (`--test glides`)

Its tests: `glides`, `gestures`, `deck_ways`, `kept_before`, `grouping`, `phone`, `fingers`, `settings`, `frame`, `decks`, `siding`,
`webs`, `prep`, `shootout` in `neue-pages/tests/`.
