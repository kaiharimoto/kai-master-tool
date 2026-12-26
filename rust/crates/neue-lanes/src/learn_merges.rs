//! `sync-merges`, in the shapes `ParitySyncMerges.kt` wrote Kotlin's answers.

use neue_core::sync::sync::{self, ConflictRule};
use neue_core::sync::sync_merges;
use serde_json::{Value, json};

use crate::learn::{asked, maybe, text, texts};

/// The rules this lane's merges are of; none for another's, as the exporter asks it.
fn rule_name(path: &str) -> Option<&'static str> {
    let rule = sync::rule(path);
    let held = [
        ConflictRule::Predictions,
        ConflictRule::Playbook,
        ConflictRule::Ledger,
        ConflictRule::Feedback,
        ConflictRule::BrainMarks,
        ConflictRule::BrainArchive,
    ];
    held.contains(&rule).then(|| crate::sync::rule_name(rule))
}

/// `sync-merges`.
pub fn sync_merges(input: &Value) -> Value {
    asked(input, |input| {
        if text(input, "op") == "rule" {
            return json!(texts(input, "of").iter().map(|p| rule_name(p)).collect::<Vec<_>>());
        }
        let (base, mine, theirs) = (maybe(input, "base"), text(input, "mine"), text(input, "theirs"));
        json!(match text(input, "op") {
            "playbook" => sync_merges::playbook(base, mine, theirs),
            "ledger" => sync_merges::ledger(base, mine, theirs),
            "predictions" => Some(sync_merges::predictions(base, mine, theirs).expect("it writes")),
            "feedback" => Some(sync_merges::feedback(mine, theirs)),
            "marks" => sync_merges::brain_marks(base, mine, theirs),
            "archive" => sync_merges::brain_archive(base, mine, theirs),
            other => panic!("no such question: {other}"),
        })
    })
}
