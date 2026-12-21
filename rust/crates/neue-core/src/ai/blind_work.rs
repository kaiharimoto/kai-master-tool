//! `core/ai/BlindWork.kt`: work whose test is kept on this computer never runs where the model can read its files.
//! One refusal, in one set of words, for every such feature.
//!
//! Parity lane: `ai-providers`.

use super::providers::providers::{self, Wire};

/// `BlindWork.refusal(provider, what)`: why `what` may not run on the provider, or none.
#[must_use]
pub fn refusal(provider: Option<&str>, what: &str) -> Option<String> {
    (providers::by_id(provider).map(|p| p.wire) == Some(Wire::CodexCli)).then(|| {
        format!(
            "{what} does not run on Codex: Codex can read this computer's files, where the held-out answers are kept, so it would not be blind. Run it on Claude Code or an API connection."
        )
    })
}

/// `BlindWork.pinRefusal(pinnedId, pinnedModel, nowId, nowModel, nowProvider, what)`: why a step of blind work may not
/// run on the connection set now, when it began on another.
#[must_use]
pub fn pin_refusal(
    pinned_id: &str,
    pinned_model: &str,
    now_id: Option<&str>,
    now_model: Option<&str>,
    now_provider: Option<&str>,
    what: &str,
) -> Option<String> {
    refusal(now_provider, what).or_else(|| {
        (now_id != Some(pinned_id) || now_model != Some(pinned_model)).then(|| {
            format!(
                "{what} began on another connection, and stops here rather than go on with a different model under its name: start it again."
            )
        })
    })
}
