//! `core/ai/crew/StudyClaims.kt`: what a course study, a Fine Tuning self-study and an exam hold on the crews' board, and
//! the profiles they run under.
//!
//! Parity lane: `crew-profile`.

use super::claim_board::Claim;
use super::run_profile::{self, RunBudget, RunProfile};
use super::scope_targets;
use crate::ai::tool_tiers::ASK;
use crate::kotlin;

fn writes(deck: &str, kinds: &[&str]) -> Vec<Claim> {
    if kotlin::is_blank(deck) {
        return Vec::new();
    }
    kinds.iter().map(|kind| Claim::new(&format!("{kind}:{deck}"), true)).collect()
}

/// `StudyClaims.study(deck)`.
#[must_use]
pub fn study(deck: &str) -> Vec<Claim> {
    writes(deck, &["brain", "playbook", "guide"])
}

/// `StudyClaims.exam(deck)`.
#[must_use]
pub fn exam(deck: &str) -> Vec<Claim> {
    writes(deck, &["brain"])
}

/// `StudyClaims.profile(deck, course)`: Study's, its scope the deck and its one course, with no budget of its own.
#[must_use]
pub fn profile(deck: &str, course: &str) -> RunProfile {
    RunProfile {
        scope: vec![format!("deck:{deck}"), scope_targets::course(course)],
        budget: RunBudget::default(),
        ..run_profile::preset(run_profile::STUDY, ASK, Some(deck), None)
    }
}

/// `StudyClaims.tuneProfile(deck)`: Study's, its scope the deck alone.
#[must_use]
pub fn tune_profile(deck: &str) -> RunProfile {
    RunProfile {
        scope: vec![format!("deck:{deck}")],
        budget: RunBudget::default(),
        ..run_profile::preset(run_profile::STUDY, ASK, Some(deck), None)
    }
}

/// `StudyClaims.tuneHolder(session)`: a self-study conversation's name on the board.
#[must_use]
pub fn tune_holder(session: &str) -> String {
    format!("study/tune-{session}")
}
