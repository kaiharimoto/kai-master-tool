//! The person's one tap on what Ai's crews and Heavy Swarm decided (`FeedbackStore.kt`), `ai/feedback.jsonl`: a line a tap, added
//! and never written again. It is the person's alone: only a control of their own window calls this, and no tool or action.

use neue_core::ai::feedback::{self, DESK, FILE, KINDS, Tap};
use neue_profile::DataRoot;

/// `kind` on `target`, kept. Whether it was one a tap may be, and could be.
pub(super) fn tap(root: &DataRoot, target: String, kind: &str) -> bool {
    if !KINDS.contains(&kind) || !feedback::known(&target) {
        return false;
    }
    let (id, at) = (crate::library::new_id(), crate::library::now());
    let tap = Tap { id, at, target, kind: kind.to_string(), via: DESK.to_string() };
    if root.create_dir("ai").is_err() {
        return false;
    }
    root.append_entry(&format!("ai/{FILE}"), format!("{}\n", feedback::line(&tap)).as_bytes()).is_ok()
}
