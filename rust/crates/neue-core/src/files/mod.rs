//! `core/files`: the data folder as a phone lends it to its Files app ([`data_tree`]), what looks like a key taken out of what the
//! app writes down of itself ([`key_scrub`], lane `key-scrub`), and what of this computer is taken out of text that is sent
//! ([`path_scrub`]); and which computers have a folder on a share open ([`open_there`]).

pub mod data_tree;
pub mod key_scrub;
pub mod open_there;
pub mod path_scrub;
