//! `core/duel/net`, borrowed as far as a table on this computer needs it (R6.6b): a move made at a table that asks the
//! other seat, and the log's lines as a seat saw them ([`duel_host`]); the settings of what it is asked about
//! ([`duel_wire`]). The two players' wire itself is the network's slice.

pub mod duel_host;
pub mod duel_wire;
