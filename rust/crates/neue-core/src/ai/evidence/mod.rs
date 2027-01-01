//! `core/ai/evidence`: numbers carry their proof. A percentage, odds or a probability in a guide entry must be one a
//! tool computed in the conversation, or the person said ([`evidence`], [`numbers`]); its proof is kept in the ledger
//! ([`ledger`]).
//!
//! Parity lane: `ai-evidence`.

#[allow(clippy::module_inception)]
pub mod evidence;
pub mod ledger;
pub mod numbers;
mod told_shares;
