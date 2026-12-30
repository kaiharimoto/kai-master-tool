//! `core/ai/swarm/rate`: the parts of a deck and its field ([`parts`]), how well each is known ([`competency`]), whether a
//! player can play one from the guide ([`teach_back`]), and where the lanes go ([`allocation`]). A part weighs what [`worth`] says, and
//! its readings are of what is proven ([`proved`]), both from what the app itself has counted ([`counted`]).

pub mod allocation;
pub mod competency;
pub mod counted;
pub mod parts;
pub mod proved;
pub mod teach_back;
pub mod worth;
