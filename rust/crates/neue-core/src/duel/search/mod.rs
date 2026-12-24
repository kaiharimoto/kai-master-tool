//! `core/duel/search`: the duel's search (R4.3, `docs/perf/RUST-PLAN.md`). A whole turn by search over the engine's
//! moves ([`turn_search`]), valued at its end ([`turn_value`]) with the Battle Phase planned whole ([`battle_plan`]);
//! what a seat has seen ([`seen`]), the worlds guessed from it ([`worlds`]) and a decision across them by least
//! expected regret ([`regret`]), made again on the real table ([`carry`]); the seat the search plays ([`search_player`])
//! through its door ([`seat_door`]), its versions ([`search_version`]), what waits on it at a person's own table ([`table_cue`]), and the ladder that rates it ([`ladder`]).
//!
//! Counted by engine moves, never by time, so the same table, seed and budget give the same move on any device.
//!
//! Parity lanes: `search-moves`, `search-value`, `search-battle`, `search-turn`, `search-worlds`, `search-versions`,
//! `search-ladder`, `search-ratings`, `search-words`, `table-cue`, `ladder-book`.

pub mod battle_plan;
pub mod carry;
pub mod deciders;
pub mod ladder;
pub mod play_around;
pub mod playbook_order;
pub mod regret;
pub mod search_player;
pub mod search_version;
pub mod search_words;
pub mod seat_door;
pub mod seen;
pub mod table_cue;
pub mod turn_line;
pub mod turn_search;
pub mod turn_solve;
pub mod turn_value;
pub mod value_proposal;
pub mod worlds;
