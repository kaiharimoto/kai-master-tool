//! `core/duel/mapper`: only what the turn's search reads of the Mapper (R4.3). The moves its searches try from a table
//! ([`map_moves`]), the order they are tried in ([`map_search`]'s `MovePrior`), and a board's traits
//! ([`board_read`]). The Mapper's runs, its library and the stress search are R4.4.
//!
//! Parity lanes: `search-moves`, `search-value`.

pub mod board_read;
pub mod map_moves;
pub mod map_search;
