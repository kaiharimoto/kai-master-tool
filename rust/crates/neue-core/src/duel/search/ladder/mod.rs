//! `core/duel/search/ladder`: the app's own players rated on the bench (R4.3). The bench ([`bench`]), the greedy
//! anchor ([`greedy_player`]), the seeds, players and games ([`ladder`]) and the ratings and the gate
//! ([`ladder_ratings`]). A game is played by [`ladder_run`], the ladder is said and its candidates judged by
//! [`ladder_words`], and its file is [`ladder::encode`]'s, kept by the page's holder.
//!
//! Parity lanes: `search-ladder`, `search-ratings`, `ladder-book`.

pub mod bench;
pub mod greedy_player;
#[allow(clippy::module_inception)]
pub mod ladder;
pub mod ladder_ratings;
pub mod ladder_run;
pub mod ladder_words;
