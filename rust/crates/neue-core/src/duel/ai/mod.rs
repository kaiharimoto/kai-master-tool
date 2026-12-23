//! `core/duel/ai`: only the words of Ai's knowledge at the table, which a move's provenance and a fork are read with,
//! the playbook's block in a cue ([`duel_guide`]), the cues a typed line gives Ai ([`cue`]) and a deck's combos played
//! out ([`combos`]). Ai's tools, its brief and its watches are a later slice.

pub mod brief;
pub mod combos;
pub mod cue;
pub mod duel_guide;
