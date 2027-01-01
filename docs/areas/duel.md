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
| `neue-pages/src/pages/duel/mod.rs`, `around.rs`, `bar.rs` | The page; what stands round the table, the opening roll's panel among it; the row over it with its menus |
| `neue-pages/src/pages/duel/hands.rs`, `table.rs`, `wiring.rs` | The one place the table hears a press; the table drawn; its keys |
| `neue-core/src/duel/net/net_match.rs` | A match, game after game: the score, who is ready and with what, who goes first, what is dealt |
| `neue-pages/src/pages/duel/own_match.rs`, `net_games.rs`, `net_siding.rs` | The match at one table; at a table of two devices, and its siding |
| `neue-pages/src/pages/duel/net_again.rs` | A table of two devices opened again after the host's app ended under it |
| `neue-core/src/duel/battle_sent.rs` | What an attack comes to where the table is only sent, and has no log to read |
| `neue-pages/src/pages/duel/matches.rs`, `seat_calls.rs` | Ai against Ai; a seat whose model is a plan's command-line app, which asks for its tools at a server of the seat's own |

**Whose eyes the table is drawn through** is `Duels::viewers`: both seats' or the bottom one's, by the setting `knowledge`; at a table of
two devices always one's own; for whoever watches Ai against Ai both, and in a room of the Lounge what they chose to see of what they were sent.
`Duels::swap` sits the person at the other seat, but not at a table of two devices, nor where Ai plays that seat. **With one seat's eyes something may wait
for the other seat**: say so, and offer the way there where `Duels::sits_at_either` (`around.rs`, `across`).

## Add something a player does to a card

1. `neue-core/src/duel/verbs.rs`: the verb in `DuelVerb`, its words, where it is offered (`offered`), and the ordinary `DuelAction`s it makes.
   If those cannot say it, a new action in `action.rs` and what it does in `rules.rs`.
2. Its letter in `text/letters.rs`: that is both its key and its typed form. Its words in `VERBS`, `text/command.rs`; what else it takes on the
   line in `text/reader.rs`.
3. Its key's row in `neue-core/src/input/desk_shortcuts.rs` and what the row does in `pages/duel/wiring.rs`.
4. `text/coverage.rs`: everything a mouse does at the table has words that do it. The lane `duel-vocabulary` holds the letters, the keys and
   the typed forms together.
5. The right-click and the inspector take it from `offered` by themselves, and Ai's `duel_act` takes the typed line. **These have lists of their
   own, and pass a new verb by without a word**: a card nobody was shown (`BLIND` in `text/reader.rs`, `blind_verbs` in `selection.rs`: only a verb
   that need not know what the card is, or its refusal tells it), several cards at once (`SEVERAL` and `MANY`, in the same two), the
   words the line offers to finish as they are typed (`VERBS` in `text/complete.rs`), and what Ai is told it may do now (`HAND`, `FIELD`, `PILE`,
   `EXTRA` and `THEIRS` in `duel/ai/duel_moves.rs`).

## Add to what an effect can do

A step or a condition is a new word in `effects/card_script.rs` with its reading in `fx_codec.rs`, its doing in `fx_steps.rs` or
`fx_filters.rs`, its words in `fx_words.rs`, and what may be wrong with it in `fx_check.rs`. Scripts are stored: a word is never renamed.

## Change something of a match

One set of rules, `NetMatch`, serves the match at one table and the one of two devices, and takes the score, who chooses and what may be sided from the
Lounge's (`lounge/lounge_match.rs`). **The host decides**, and an app of before at the other end says nothing of any of it: then the table goes on as it
always did, and nothing is asked of it that it cannot answer (`plays`). A new message is a word such an app passes over, and never a higher `PROTO`,
or it could not sit down.

- **What is sided is told to nobody**, nor that something was, nor who goes first before the deal. The host's record of a game stays in memory until the
  match is over, for it holds the deck the other is still to play.
- Being ready names its game, so what comes late or twice counts for nothing.
- Each device counts its own games in its own Prep.

Played from both ends by `tools/rewrite/pair-duel.py`; held by `neue-core --test net_match`, `neue-pages --test duel_net --test duel_own_match` and
`neue-lanes --test hidden_net`. Why it is so: `docs/rust/handoff/two-device-match.md`.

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
- **The whole games Kotlin played** (`fixtures/whole/`, held by `cargo xtask trace-gate` and `mapper-gate` in `rust.yml`; the ladder's players play otherwise since the referee's mends, and `ladder-gate` is asked no more) have no writer. When a
  change of the engine or of a player is meant and moves them, take the folder that moved out with its step, and say so: the lanes and
  `duel-gate` hold the rest.
- **A changed player on the ladder.** A new way of searching is a new version, and plays at the table only once it beats the one in use
  (`search/ladder/`). Never change one that has games. Where a fault of the rules themselves had to be mended, the games of before are kept and
  counted with no later ones, and `cargo run --release -p xtask -- ladder-play` plays the bench anew.
- **An app's player told more than a player sees**: what lies face-down on the chain, which card was Set this turn, which of two unknown places is
  which. `neue-core --test match_mends` has a test for each time it was wrong.
- **A game of the app's own counted as a person's.** The games of a night ([nights](nights.md)) and of a series are kept apart from the records.
- **A deck's games counted from Prep's own document.** The Lounge's are in the duels' records alone, and one against Ai or with one person at both seats stands beside the
  people's. `Prep::ledger` has them all, and `neue_pages::prep::ledgers` away from the window; `neue-lanes --test games_law` holds who may look at the document. A game is of the
  deck that was **brought** to its match, sided or not, and keeps its number in it: a fourth is played after a drawn one.

Its tests: the `duel_*` files in `neue-pages/tests/`, some seven minutes, of which `duel_shots` takes two or three; the lanes that start `duel-`, `fx-`, `search-`, `mapper-`, `match-`;
`neue-core --test ai_vs_ai`.
