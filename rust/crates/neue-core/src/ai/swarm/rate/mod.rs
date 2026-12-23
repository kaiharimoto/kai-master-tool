//! `core/ai/swarm/rate`: the parts of a deck and its field ([`parts`]), how well each is known ([`competency`]), whether a
//! player can play one from the guide ([`teach_back`]), and where the lanes go ([`allocation`]).

pub mod allocation;
pub mod competency;
pub mod parts;
pub mod teach_back;
