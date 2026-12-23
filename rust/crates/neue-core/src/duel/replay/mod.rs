//! `core/duel/replay`: a `DuelingBook` replay turned into our own log ([`db_convert`]), which the exam's table reads
//! (R6.4b); a move put into a phase gone by ([`past`], [`replays`]). The rest of `Replays` is R7.3e's.
//!
//! Parity lanes: `replay-convert`, `duel-past`.

pub mod db_convert;
pub mod past;
pub mod replays;
