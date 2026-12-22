//! `sync-merges`, in the shapes `ParitySyncMerges.kt` wrote Kotlin's answers.

use neue_core::sync::sync_merges::{self, LearningRule};
use serde_json::{Value, json};

use crate::learn::{asked, maybe, text, texts};

fn rule_name(r: LearningRule) -> &'static str {
    match r {
        LearningRule::Predictions => "PREDICTIONS",
        LearningRule::Playbook => "PLAYBOOK",
        LearningRule::Ledger => "LEDGER",
        LearningRule::Feedback => "FEEDBACK",
        LearningRule::BrainMarks => "BRAIN_MARKS",
        LearningRule::BrainArchive => "BRAIN_ARCHIVE",
    }
}

/// `sync-merges`.
pub fn sync_merges(input: &Value) -> Value {
    asked(input, |input| {
        if text(input, "op") == "rule" {
            return json!(texts(input, "of").iter().map(|p| sync_merges::rule(p).map(rule_name)).collect::<Vec<_>>());
        }
        let (base, mine, theirs) = (maybe(input, "base"), text(input, "mine"), text(input, "theirs"));
        json!(match text(input, "op") {
            "playbook" => sync_merges::playbook(base, mine, theirs),
            "ledger" => sync_merges::ledger(base, mine, theirs),
            "predictions" => Some(sync_merges::predictions(mine, theirs)),
            "feedback" => Some(sync_merges::feedback(mine, theirs)),
            "marks" => sync_merges::brain_marks(base, mine, theirs),
            "archive" => sync_merges::brain_archive(base, mine, theirs),
            other => panic!("no such question: {other}"),
        })
    })
}
