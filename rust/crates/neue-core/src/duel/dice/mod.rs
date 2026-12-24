//! `core/duel/dice`: the opening roll's two dice, and the table's own die and coin.
//!
//! A throw ([`throw::DiceThrow`], [`toss::Toss`]) is what a hand let go, or what the log's stamped randomness made when no
//! hand did ([`crate::duel::rules::DuelRandom::stamp`]); it is written into the log beside the value, which is stamped and
//! never decided by the throw. [`sim`] plays it out, the same frames on every machine; [`runs`] keeps the last few played;
//! [`faces`] writes the stamped number on the face the physics left on top; and [`stage`] says where all of it stands on a
//! laid table.

pub mod faces;
pub mod math;
pub mod runs;
pub mod sim;
pub mod stage;
pub mod throw;
pub mod toss;
