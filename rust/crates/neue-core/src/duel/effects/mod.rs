//! `core/duel/effects`: the effects interpreter (R4.2). The vocabulary a script is written in ([`card_script`]) and
//! its file ([`fx_codec`]); a card's printed facts ([`fx_facts`]) and the book of scripts ([`script_book`]); the
//! engine's state folded beside the table ([`fx_state`], [`fx_fold`]); filters and conditions ([`fx_filters`]) and
//! the game's rules ([`fx_rules`]); the procedures ([`fx_procs`]), the steps ([`fx_steps`]), the chain
//! ([`fx_chain`]) and the summons ([`fx_summons`]), made through one scribe ([`fx_scribe`]); the engine's doors
//! ([`fx_engine`]); and the reference cards and tables ([`fx_ref`]).
//!
//! Parity lanes: `fx-codec`, `fx-book`, `fx-facts`, `fx-filters`, `fx-rules`, `fx-state`, `fx-moves`; and the trace
//! gate, which has the engine make every move of Kotlin's walks itself.

pub mod card_script;
pub mod fx_asks;
pub mod fx_chain;
pub mod fx_check;
pub mod fx_codec;
pub mod fx_engine;
pub mod fx_facts;
pub mod fx_filters;
pub mod fx_fold;
pub mod fx_library;
pub mod fx_lints;
pub mod fx_procs;
pub mod fx_ref;
pub mod fx_rules;
pub mod fx_samples;
pub mod fx_scribe;
pub mod fx_state;
pub mod fx_steps;
pub mod fx_suggest;
pub mod fx_summons;
pub mod fx_trust;
pub mod fx_walk;
pub mod fx_words;
pub mod goldfish;
pub mod script_book;
