//! `core/ai/operator/OperatorEvidence.kt`: what Ai's tools answered Claude at the desk, kept by the scope Claude names, so a
//! number written under a scope is judged on what was worked out under it and on nothing else: never the panel's conversation,
//! another scope or Claude's own words. In memory alone.
//!
//! Parity lane: `operator-keep`.

use std::collections::VecDeque;

use crate::ai::chat::{ChatTurn, Part, Role, ToolResult, ToolUse};
use crate::ai::take;
use crate::kotlin;

/// `DEFAULT`.
pub const DEFAULT: &str = "desk";
/// `TTL_MS`: how long an answer proves anything.
pub const TTL_MS: i64 = 6 * 60 * 60 * 1000;
/// `PER_SCOPE`.
pub const PER_SCOPE: usize = 400;
/// `SCOPES`.
pub const SCOPES: usize = 20;
const NAME_MAX: usize = 64;

/// `name(scope)`: a scope's name as kept.
#[must_use]
pub fn name(scope: Option<&str>) -> String {
    let name = take(kotlin::trim(scope.unwrap_or_default()), NAME_MAX);
    if name.is_empty() { DEFAULT.to_string() } else { name }
}

#[derive(Debug, Clone)]
struct Kept {
    at: i64,
    call: ToolUse,
    result: ToolResult,
}

/// `OperatorEvidence`, its clock handed in.
#[derive(Debug, Clone, Default)]
pub struct OperatorEvidence {
    /// In the order last used, the oldest first.
    scopes: Vec<(String, VecDeque<Kept>)>,
}

impl OperatorEvidence {
    /// The scope of a name, now the last used.
    fn used(&mut self, scope: &str) -> Option<&mut VecDeque<Kept>> {
        let name = name(Some(scope));
        let at = self.scopes.iter().position(|(n, _)| *n == name)?;
        let last = self.scopes.remove(at);
        self.scopes.push(last);
        self.scopes.last_mut().map(|(_, kept)| kept)
    }

    /// `turns(scope)`: what a write under a scope is judged on: each kept call, then its answer, the oldest first.
    pub fn turns(&mut self, scope: &str, now: i64) -> Vec<ChatTurn> {
        let Some(kept) = self.used(scope) else { return Vec::new() };
        let cut = now.wrapping_sub(TTL_MS);
        while kept.front().is_some_and(|k| k.at < cut) {
            kept.pop_front();
        }
        let both = |k: &Kept| {
            [
                ChatTurn::new(Role::Assistant, vec![Part::ToolUse(k.call.clone())], k.at),
                ChatTurn::new(Role::User, vec![Part::ToolResult(k.result.clone())], k.at),
            ]
        };
        kept.iter().flat_map(both).collect()
    }

    /// `kept(scope, use, result)`: an answer kept; an error proves nothing, and is not. What the person queued beside it never
    /// is.
    pub fn keep(&mut self, scope: &str, call: ToolUse, result: ToolResult, now: i64) {
        if result.is_error {
            return;
        }
        let kept = Kept { at: now, call, result: ToolResult { queued: Vec::new(), ..result } };
        if let Some(list) = self.used(scope) {
            list.push_back(kept);
            if list.len() > PER_SCOPE {
                list.pop_front();
            }
        } else {
            self.scopes.push((name(Some(scope)), VecDeque::from([kept])));
        }
        self.scopes.drain(..self.scopes.len().saturating_sub(SCOPES));
    }

    /// `size(scope)`: how many answers it holds now.
    pub fn size(&mut self, scope: &str, now: i64) -> usize {
        self.turns(scope, now).len() / 2
    }
}
