//! `core/duel/replay`: a `DuelingBook` replay turned into our own log ([`db_convert`]), which the exam's table reads
//! (R6.4b). The replays' own files, `Replays` and `Past`, are R7.3's.
//!
//! Parity lane: `replay-convert`.

pub mod db_convert;
