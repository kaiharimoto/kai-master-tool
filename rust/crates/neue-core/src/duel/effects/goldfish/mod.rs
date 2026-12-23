//! `core/duel/effects/goldfish`: a deck's hands dealt and played alone, to see how many reach an end board. The written
//! effects it plays by ([`kit`]), the deck as it is dealt and what its scripts let a search skip ([`deck`]), the hands
//! ([`hands`]), the end board and the target judged on it ([`end_board`]), the target editor's draft ([`target_draft`]),
//! the search ([`goldfish_search`]) over the canonical key of a table and the answers a decision is tried with
//! ([`table_key`]), a recorded combo played instead ([`goldfish_plan`]), the run ([`goldfish`](mod@goldfish)), its
//! results and file ([`goldfish_result`]), its words ([`words`]), its hands looked through ([`goldfish_browse`]) and
//! played again ([`goldfish_replay`]).
//!
//! Parity lanes: `goldfish-board`, `goldfish-combos`, `goldfish-run`, `goldfish-store`, and the lanes of what borrows it:
//! `search-moves`, `search-value`, `mapper-run`, `mapper-view`, `ai-code`.

pub mod deck;
pub mod end_board;
#[allow(clippy::module_inception)]
pub mod goldfish;
pub mod goldfish_browse;
pub mod goldfish_plan;
pub mod goldfish_replay;
pub mod goldfish_result;
pub mod goldfish_search;
pub mod hands;
pub mod kit;
pub mod table_key;
pub mod target_draft;
pub mod words;
