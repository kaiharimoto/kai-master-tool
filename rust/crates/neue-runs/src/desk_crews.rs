//! What Claude at the desk works of the crews for the person ([`CrewRuns`]): the same crews and the same campaigns as the page's,
//! what it begins begun in its name and what it decides written down as its word.

use std::sync::Arc;

use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::swarm::keep::keep_journal::JournalOutcome;
use neue_operator::desk::{Asks, CrewRuns};

use super::crews::Runs;

/// The crews of this window, for the operator alone.
pub struct AtDesk(pub Arc<Runs>);

impl CrewRuns for AtDesk {
    fn working(&self) -> Vec<String> {
        let shown = self.0.crews().all_shown().into_iter();
        shown.filter(|(_, crew)| crew.active().next().is_some()).map(|(id, _)| id).collect()
    }

    fn has(&self, conversation: &str) -> bool {
        self.0.crews().has(conversation)
    }

    fn begun_on(&self, conversation: &str, task: Option<&str>) -> Result<Vec<String>, String> {
        self.0.crews().providers_begun_on(conversation, task)
    }

    fn start(&self, brief: &str, profile: &RunProfile, by: &str) -> Result<String, String> {
        self.0.starts(brief, profile, by)
    }

    fn stop(&self, conversation: &str) {
        self.0.crews().stop(conversation);
    }

    fn restore(&self, conversation: &str) {
        self.0.crews().restore(conversation);
    }

    fn resume(&self, conversation: &str, task: &str) -> Result<(), String> {
        self.0.crews().resume(conversation, task).map_or(Ok(()), Err)
    }

    fn answer(&self, row: &str, yes: bool) -> Option<Asks> {
        let asked = self.0.crews().tray().rows().into_iter().find(|asked| asked.id == row)?;
        // The first answer stands: one the person gave meanwhile is not said to be Claude's.
        self.0.crews().tray().reply(row, yes).then_some(Asks { who: asked.who, title: asked.title })
    }

    fn reverse(&self, campaign: &str, n: i32, to: JournalOutcome, why: &str) -> String {
        self.0.decides((campaign, n), to, why)
    }
}
