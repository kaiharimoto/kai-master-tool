//! `OperatorDecisions`: every decision read off the file that keeps it. Nothing is written, and a file that does not read
//! gives none of its decisions.

use std::convert::Infallible;

use neue_core::ai::crew::crew_review;
use neue_core::ai::goal::record;
use neue_core::ai::proposals::proposals;
use neue_core::ai::questions::tray;
use neue_core::ai::swarm::keep::keep_journal;
use neue_core::ai::swarm::{campaign, campaign_log};
use neue_core::operator::campaign_seat::{self, Stands};
use neue_core::operator::decision_log::{
    self, CAMPAIGN, CREW, Decision, GOAL, PROPOSAL, QUESTION, SETTING, SWARM, SettingChange,
};
use neue_core::operator::operator_log::{self, OperatorCall};
use neue_core::operator::{goal_seat, held_questions};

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
    if kinds.contains(&CAMPAIGN) {
        for found in files.inside("ai/swarm").iter().filter(|f| f.folder) {
            let text = |name: &str| files.text(&format!("{}/{name}", found.rel));
            let Some(c) = campaign::read(text("campaign.json").as_deref()) else { continue };
            let source = format!("{}/log.jsonl", found.rel);
            let log = campaign_log::read(text("log.jsonl").as_deref());
            out.extend(campaign_seat::decisions(&Stands { campaign: &c, log: &log, source: &source }));
        }
    }
    if kinds.contains(&QUESTION) {
        for found in files.inside("ai/questions").iter().filter(|f| !f.folder && f.rel.ends_with(".json")) {
            let tray = files.text(&found.rel).and_then(|text| tray::read(&text));
            out.extend(tray.iter().flat_map(|tray| held_questions::decisions(tray, &found.rel)));
        }
    }
    if kinds.contains(&GOAL) {
        for found in files.inside("ai/goals").iter().filter(|f| !f.folder && f.rel.ends_with(".json")) {
            let book = files.text(&found.rel).and_then(|text| record::read(&text));
            out.extend(book.iter().flat_map(|book| goal_seat::decisions(book, &found.rel)));
        }
    }
    out
}

/// `settings(data)`: the store kept as each was applied, and before it the operator's log, for what the store does not hold.
#[must_use]
pub fn settings(files: &Files) -> Vec<Decision> {
    let log = |at: &str| Ok::<_, Infallible>(files.text(at).map(|text| operator_log::read(&text)));
    settings_of(&decision_log::read_changes(files.text(&kept_at()).as_deref()), log)
        .unwrap_or_else(|never| match never {})
}

/// The same for whoever is about to reverse one of them.
///
/// # Errors
///
/// The store is there and does not read, so what it holds is not known.
pub fn settings_deciding(files: &Files) -> Result<Vec<Decision>, String> {
    let kept = files.deciding(&kept_at(), SETTING_THIS, decision_log::known_changes)?.unwrap_or_default();
    let log = |at: &str| files.deciding(at, SETTING_THIS, |text| Some(operator_log::read(text)));
    settings_of(&kept, log)
}

/// What is held while a settings store does not read.
const SETTING_THIS: &str = "setting this";

fn kept_at() -> String {
    format!("{}/{}", operator_log::FOLDER, decision_log::FILE)
}

/// The store's, and before it the log's as `log` reads a file of it, for what the store does not hold.
fn settings_of<E>(
    kept: &[SettingChange],
    log: impl Fn(&str) -> Result<Option<Vec<OperatorCall>>, E>,
) -> Result<Vec<Decision>, E> {
    let kept = decision_log::settings(kept, &kept_at());
    let first = kept.iter().map(|d| d.at).min().unwrap_or(i64::MAX);
    let mut out = Vec::new();
    for name in [crate::center::BEFORE, operator_log::FILE] {
        let at = format!("{}/{name}", operator_log::FOLDER);
        if let Some(calls) = log(&at)? {
            out.extend(decision_log::settings_from_log(&calls, &at).into_iter().filter(|d| d.at < first));
        }
    }
    out.extend(kept);
    Ok(out)
}
