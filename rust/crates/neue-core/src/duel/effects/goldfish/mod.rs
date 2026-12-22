//! `core/duel/effects/goldfish`: what the search and the Mapper read of the goldfish (R4.3, R4.4). The written effects
//! a search plays by ([`kit`]), the canonical key of a table and the answers a decision is tried with ([`table_key`]),
//! the end board read off a table ([`end_board`]), a deck as it is dealt and what its scripts let a search skip
//! ([`deck`]), the hands a run deals ([`hands`]), a line's steps ([`goldfish_search`]), a target read from what Ai's
//! code answers ([`goldfish_result`]) and the few words the Mapper's report borrows ([`words`]). The goldfish's runs,
//! plans, its file and the rest of its words are a later slice.
//!
//! Parity lanes: `search-moves` (the key and the answers), `search-value` (the end board), `mapper-run` (the deal,
//! the reduction and the steps), `mapper-view` (the words), `ai-code` (a target read).

pub mod deck;
pub mod end_board;
pub mod goldfish_result;
pub mod goldfish_search;
pub mod hands;
pub mod kit;
pub mod table_key;
pub mod words;
