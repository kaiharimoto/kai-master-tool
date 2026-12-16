//! `core/duel/effects/goldfish`: only what the search reads of the goldfish (R4.3). The written effects a search plays
//! by ([`kit`]), the canonical key of a table its transposition table rests on and the answers a decision is tried
//! with ([`table_key`]), and the end board read off a table ([`end_board`]). The goldfish's runs, hands, plans and
//! words are a later slice.
//!
//! Parity lanes: `search-moves` (the key and the answers), `search-value` (the end board).

pub mod end_board;
pub mod kit;
pub mod table_key;
