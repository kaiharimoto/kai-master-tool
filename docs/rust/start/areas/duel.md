# Duel, the effects engine, the search and Gameplay Mapper

Paths are under `rust/crates/`.

**What it does.** Two people duel by hand at one table: the app knows where cards may lie, and never what a card says. Beside that stands an
engine that does know, for the cards somebody has had written as effects. It plays lines, counts opening hands, searches a whole turn and maps
what a deck can end on.

## The files that matter

| File | What |
| --- | --- |
| `neue-core/src/duel/state.rs`, `action.rs`, `rules.rs` | The table, what can be done to it, and what it cannot hold |
| `neue-core/src/duel/log.rs` | **The duel is its log.** The table is made by going through it; undo steps back; chance is written into each move |
| `neue-core/src/duel/view.rs`, `reach.rs` | The table as one seat sees it, and what a seat may do to a card it cannot see |
| `neue-core/src/duel/verbs.rs` | The one list of what a player does to a card |
| `neue-core/src/duel/text/` | The typed line, notation, completion, the log in words |
| `neue-core/src/duel/effects/` | The engine: scripts, chain, summons, steps |
| `neue-core/src/duel/search/`, `mapper/`, `matches/`, `coach/` | A turn searched; end boards mapped; Ai against Ai; a review |
| `neue-pages/src/pages/duel/duels.rs` | The duel while the app is open. Every change goes through `Duels::act` |
| `neue-pages/src/pages/duel/mod.rs`, `around.rs`, `bar.rs` | The page; what stands round the table; the row over it with its menus |
| `neue-pages/src/pages/duel/hands.rs`, `table.rs`, `wiring.rs` | The one place the table hears a press; the table drawn; its keys |

**Whose eyes the table is drawn through** is `Duels::viewers`: both seats' or the bottom one's, by the setting `knowledge`, and at a table of
two devices always one's own. `Duels::swap` sits the person at the other seat.

## Add something a player does to a card

1. `neue-core/src/duel/verbs.rs`: the verb in `DuelVerb`, its words, where it is offered (`offered`), and the ordinary `DuelAction`s it makes.
   If those cannot say it, a new action in `action.rs` and what it does in `rules.rs`.
2. Its letter in `text/letters.rs`: that is both its key and its typed form. Its reading in `text/reader.rs`.
3. Its key's row in `neue-core/src/input/desk_shortcuts.rs` and what the row does in `pages/duel/wiring.rs`.
4. `text/coverage.rs`: everything a mouse does at the table has words that do it. The lane `duel-vocabulary` holds the letters, the keys and
   the typed forms together.
5. The right-click, the inspector and Ai's `duel_act` take it from the list by themselves.

## Add to what an effect can do

A step or a condition is a new word in `effects/card_script.rs` with its reading in `fx_codec.rs`, its doing in `fx_steps.rs` or
`fx_filters.rs`, its words in `fx_words.rs`, and what may be wrong with it in `fx_check.rs`. Scripts are stored: a word is never renamed.

## What comes first after the switch

A match between two devices: the next game, siding, and each game counted in Prep (B176). It is designed in
`docs/rust/handoff/two-device-match.md`, decided by the lead on 26 December, and is the first slice after the referee's mends. It is Rust's alone;
with an app of before at either end the table goes on as it does today.

## What breaks when done wrong

- **A hidden card named.** A log line, a refusal, a completion or a count can say what a seat never saw. Every name goes through
  `DuelSight`, everything sent or told to Ai through `DuelView`. `neue-lanes --test hidden_law --test hidden_net` play whole duels to
  catch it: run both for any change here.
- **A move that is not in the log**, or one with a choice of its own (a clock, a new random number): replays, undo and the other player's
  table come out different.
- **A new way into the log without saying who made it** (`Provenance`): records then count Ai's moves as the person's.
- **An action an older build does not know** is kept and passed on as it came (`DuelAction::Unknown`). Never make reading fail on it.
- **A search that counts time.** It counts moves, so the same table gives the same answer on every machine. Its seat is handed `Seen` and
  nothing else.
- **The whole games Kotlin played** (`fixtures/whole/`, held by `cargo xtask trace-gate`, `ladder-gate` and `mapper-gate` in `rust.yml`) have no writer. When a
  change of the engine or of a player is meant and moves them, take the folder that moved out with its step, and say so: the lanes and
  `duel-gate` hold the rest.
- **A changed player on the ladder.** A new way of searching is a new version, and plays at the table only once it beats the one in use
  (`search/ladder/`). Never change one that has games.

Its tests: the `duel_*` files in `neue-pages/tests/`, some seven minutes, of which `duel_shots` takes two or three; the lanes that start `duel-`, `fx-`, `search-`, `mapper-`, `match-`;
`neue-core --test ai_vs_ai`.
