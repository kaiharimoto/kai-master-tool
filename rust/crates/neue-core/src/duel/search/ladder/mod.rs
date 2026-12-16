//! `core/duel/search/ladder`: the app's own players rated on the bench (R4.3). The bench ([`bench`]), the greedy
//! anchor ([`greedy_player`]), the seeds, players and games ([`ladder`]) and the ratings and the gate
//! ([`ladder_ratings`]). The book's file (`Ladders`, `<data>/duel/ladder.json`) is the app's, a later stage.
//!
//! Parity lanes: `search-ladder`, `search-ratings`.

pub mod bench;
pub mod greedy_player;
#[allow(clippy::module_inception)]
pub mod ladder;
pub mod ladder_ratings;
