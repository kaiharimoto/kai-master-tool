//! `core/duel/mapper/stress`: the stress tests (R4.4). The suite of interruptions ([`stress_suite`]), the table with them
//! in the other seat's hand ([`stress_deal`]), the AND-OR search that proves "keep at least g" ([`stress_search`]), and a
//! run over a library and its starters with its words ([`stress_run`]).
//!
//! Parity lane: `mapper-stress`.

pub mod stress_deal;
pub mod stress_run;
pub mod stress_search;
pub mod stress_suite;
