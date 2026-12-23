//! `core/duel/replay`: a duel's record walked and edited ([`replays`]), a move put into a phase gone by ([`past`]), and a
//! kept `DuelingBook` replay as a game of this table ([`db_convert`]).

pub mod db_convert;
pub mod past;
pub mod replays;
