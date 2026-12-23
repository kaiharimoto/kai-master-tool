//! `core/ai/meta`: the field, from tournament results. The lists grouped into strategies ([`field_builder`]), those no longer
//! legal left out ([`field_legality`]), each list's weight ([`field_shares`]), what the field interrupts with and sides
//! ([`field_profile`]), and what is kept of it on this device ([`field_store`]). What only Ai's tools ask (a trend, a past
//! day, a deck against its own strategy) is a later slice of Ai's.
//!
//! Parity lanes: `mapper-compare`, `ai-proposals`, `field-strategies` and `field-store`.

pub mod field_builder;
pub mod field_legality;
pub mod field_profile;
pub mod field_shares;
pub mod field_store;
pub mod strategy_ratios;
