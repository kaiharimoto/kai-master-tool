//! `core/ai/meta`: the field, from tournament results. The lists grouped into strategies ([`field_builder`]), those no longer
//! legal left out ([`field_legality`]), each list's weight, a strategy's presence and its trend ([`field_shares`]), what the
//! field interrupts with and sides ([`field_profile`]), a list against its strategy ([`strategy_ratios`]), what is kept of
//! it on this device ([`field_store`]), and all of it in words ([`field_words`]). A deck's own shape in numbers is
//! [`deck_analysis`].
//!
//! Parity lanes: `mapper-compare`, `ai-proposals`, `field-strategies`, `field-store` and `field-words`.

pub mod deck_analysis;
pub mod field_builder;
pub mod field_legality;
pub mod field_profile;
pub mod field_shares;
pub mod field_store;
pub mod field_words;
pub mod strategy_ratios;
