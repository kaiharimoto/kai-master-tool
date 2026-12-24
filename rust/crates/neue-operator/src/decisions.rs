//! `OperatorDecisions`: every decision read off the file that keeps it. Nothing is written, and a file that does not read
//! gives none of its decisions.

use neue_core::ai::crew::crew_review;
use neue_core::ai::proposals::proposals;
use neue_core::ai::swarm::keep::keep_journal;
use neue_core::operator::decision_log::{self, CREW, Decision, PROPOSAL, SETTING, SWARM};
use neue_core::operator::operator_log;

use crate::files::Files;

/// `read(data, kinds)`.
#[must_use]
#[allow(clippy::case_sensitive_file_extension_comparisons)] // As Kotlin reads the names.
pub fn read(files: &Files, kinds: &[&str]) -> Vec<Decision> {
    let mut out = Vec::new();
    if kinds.contains(&PROPOSAL) {
        for found in files.inside("ai/proposals").iter().filter(|f| !f.folder && f.rel.ends_with(".json")) {
            out.extend(decision_log::proposals(
                &proposals::decode(files.text(&found.rel).as_deref()).proposals,
                &found.rel,
            ));
        }
    }
    if kinds.contains(&SWARM) {
        for found in files.inside("ai/swarm").iter().filter(|f| f.folder) {
            let at = format!("{}/journal.jsonl", found.rel);
            if let Some(text) = files.text(&at) {
                out.extend(decision_log::swarm(&keep_journal::read(Some(&text)), &at));
            }
        }
    }
    if kinds.contains(&CREW) {
        for found in files.inside("ai/crews").iter().filter(|f| f.folder) {
            let at = format!("{}/wrote.json", found.rel);
            if let Some(text) = files.text(&at) {
                out.extend(decision_log::crew(found.name(), &crew_review::read(Some(&text)), &at));
            }
        }
    }
    if kinds.contains(&SETTING) {
        out.extend(settings(files));
    }
    out
}

/// `settings(data)`: the store kept as each was applied, and before it the operator's log, for what the store does not hold.
#[must_use]
pub fn settings(files: &Files) -> Vec<Decision> {
    settings_of(files, files.text(&kept_at()).as_deref())
}

/// The same for whoever is about to reverse one of them.
///
/// # Errors
///
/// The store is there and does not read, so what it holds is not known.
pub fn settings_deciding(files: &Files) -> Result<Vec<Decision>, String> {
    files.deciding(&kept_at()).map(|text| settings_of(files, text.as_deref()))
}

fn kept_at() -> String {
    format!("{}/{}", operator_log::FOLDER, decision_log::FILE)
}

fn settings_of(files: &Files, kept: Option<&str>) -> Vec<Decision> {
    let kept = decision_log::settings(&decision_log::read_changes(kept), &kept_at());
    let first = kept.iter().map(|d| d.at).min().unwrap_or(i64::MAX);
    let mut out = Vec::new();
    for name in [crate::center::BEFORE, operator_log::FILE] {
        let at = format!("{}/{name}", operator_log::FOLDER);
        if let Some(text) = files.text(&at) {
            let logged = decision_log::settings_from_log(&operator_log::read(&text), &at);
            out.extend(logged.into_iter().filter(|d| d.at < first));
        }
    }
    out.extend(kept);
    out
}
