//! `core/duel/lounge`: friends at kai's tables from a browser, all but the door itself. Who is here and who sits where
//! ([`rooms`], [`lounge_rules`], [`lounge_match`]), the messages ([`lounge_wire`]) and the decks kept ([`lounge_decks`]); a
//! room's duel ([`room_table`]), Ai at it ([`room_ai`]) and in its log ([`lounge_talk`]); who may try the passcode
//! ([`lounge_auth`], [`lounge_gate`]); and whether the address friends open is reached ([`lounge_probe`], [`tunnel_token`]).

pub mod ai_spend;
pub mod hosts_name;
pub mod lounge_auth;
pub mod lounge_brought;
pub mod lounge_decks;
pub mod lounge_gate;
pub mod lounge_match;
pub mod lounge_probe;
pub mod lounge_rules;
pub mod lounge_talk;
pub mod lounge_wire;
pub mod lounge_words;
pub mod room_ai;
pub mod room_kept;
pub mod room_table;
pub mod rooms;
pub mod tunnel_token;
