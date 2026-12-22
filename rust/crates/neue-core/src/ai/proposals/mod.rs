//! `core/ai/proposals`: a change Ai proposes to a deck, kept per deck and held to the games played since ([`proposals`]),
//! and Ai's suggestions scored against them ([`proposal_score`]).
//!
//! Parity lane: `ai-proposals`.

pub mod proposal_score;
#[allow(clippy::module_inception)]
pub mod proposals;
