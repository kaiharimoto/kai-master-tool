//! `core/duel/match`: two Ai sessions, one a seat, playing each other (R6.6b). The referee, which keeps the roll, the
//! turn, the windows, the chain and the limits ([`match_referee`]); the law of what only an effect does ([`match_law`]);
//! the table both sit at, each through its own tools or its own door ([`match_table`], [`match_door`]); what each is told
//! ([`match_prompt`]); the players and the match itself ([`ai_match`]).
//!
//! **Nothing of one session reaches the other but the table**: a seat is told only its own view, its own deck's playbook
//! and its own refusals.
//!
//! Kotlin's players are `suspend`; a cue here runs to its end on the caller's thread. A cue's time running out, or the
//! person's Stop, is the player's own to notice, where its backend hands it a word ([`ai_match::Cut`]).

pub mod ai_match;
pub mod match_door;
pub mod match_law;
pub mod match_prompt;
pub mod match_referee;
pub mod match_table;
pub mod series;
