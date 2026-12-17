//! `core/duel/mapper/puzzle`: a puzzle of the person's own (R4.4). The position as the duel's own log ([`map_puzzle`]),
//! what it asks of the turn's end ([`board_goal`]), and the solve ([`puzzle_solve`]). Its file is the Duel page's
//! store (R7).
//!
//! Parity lane: `mapper-puzzle`.

pub mod board_goal;
pub mod map_puzzle;
pub mod puzzle_solve;
