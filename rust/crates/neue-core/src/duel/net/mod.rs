//! `core/duel/net`: a duel between two people's apps, all but the sockets. The host decides ([`duel_host`]) and sends the
//! guest messages ([`duel_wire`]) it draws a table from ([`duel_mirror`]); a code finds and lets in ([`pair_code`],
//! [`hello_gate`]); game after game is a match ([`net_match`]); and the duel stays two people's until it ends ([`net_replay`]).

pub mod asked;
pub mod duel_host;
pub mod duel_mirror;
pub mod duel_wire;
pub mod hello_gate;
pub mod net_match;
pub mod net_replay;
pub mod pair_code;
