//! What Claude at the desk works of the crews for the person ([`CrewRuns`]): the same crews and the same campaigns as the page's,
//! what it begins begun in its name and what it decides written down as its word.

use std::sync::Arc;

use neue_ai::swarm::Swarms;
use neue_core::ai::crew::crew_fold::CrewSnapshot;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::swarm::campaign::Campaign;
use neue_core::ai::swarm::keep::keep_journal::JournalOutcome;
use neue_core::ai::trace::run_trace::RunTrace;
use neue_core::ai::usage::spend;
use neue_operator::desk::{Asks, CampaignPart, CampaignRuns, CrewRuns, Measured};

use super::crews::Runs;
use super::event;

/// The crews of this window, for the operator alone.
pub struct AtDesk(pub Arc<Runs>);

impl CrewRuns for AtDesk {
    fn working(&self) -> Vec<String> {
        let shown = self.0.crews().all_shown().into_iter();
        shown.filter(|(_, crew)| crew.active().next().is_some()).map(|(id, _)| id).collect()
    }

    fn running(&self) -> Vec<(String, CrewSnapshot)> {
        let shown = self.0.crews().all_shown().into_iter();
        shown.filter(|(_, crew)| crew.active().next().is_some() || crew.asking.is_some()).collect()
    }

    fn swarms(&self) -> bool {
        self.0.swarms()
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
        self.0.stops(conversation);
    }

    fn restore(&self, conversation: &str) {
        self.0.crews().restore(conversation);
    }

    fn resume(&self, conversation: &str, task: &str) -> Result<(), String> {
        self.0.crews().resume(conversation, task).map_or(Ok(()), Err)
    }

    fn say(&self, conversation: &str, task: &str, words: &str) -> Result<(), String> {
        self.0.crews().claude_says(conversation, task, words)
    }

    fn moves(&self, conversation: &str) -> (Vec<i64>, Vec<i64>) {
        self.0.crews().claude_and_moves(conversation)
    }

    fn answer(&self, row: &str, yes: bool) -> Option<Asks> {
        let asked = self.0.crews().tray().rows().into_iter().find(|asked| asked.id == row)?;
        // The first answer stands: one the person gave meanwhile is not said to be Claude's.
        self.0.crews().tray().reply(row, yes).then_some(Asks { who: asked.who, title: asked.title })
    }

    fn reverse(&self, row: (&str, i32), to: JournalOutcome, why: &str, law: &dyn Fn() -> Option<String>) -> String {
        self.0.decides(row, to, why, law)
    }

    fn report(&self, back: usize) -> Result<String, String> {
        self.0.report(back)
    }

    fn measured(&self, conversation: &str) -> Measured {
        let crews = self.0.crews();
        let traces = crews.traces();
        let now = traces.clock().now();
        let used = |runs: &[RunTrace], span| {
            let used = spend::window(runs, now, span).usage;
            used.read().saturating_add(used.output)
        };
        let spent = traces.read_known(7).map(|runs| {
            let today = used(&runs, spend::DAY);
            (today, used(&runs, spend::WEEK).saturating_sub(today).max(0))
        });
        if let Err(why) = &spent {
            event(&format!("Claude at your desk: what Ai's runs used could not be read: {why}"));
        }
        let taint = crews.reviews().outside().for_claude(conversation);
        Measured { taint, changes: crews.kept_work(conversation), spent: spent.ok() }
    }

    fn begun_here(&self, conversation: &str) {
        self.0.begun_here(conversation);
    }

    fn campaigns(&self) -> Option<Arc<dyn CampaignRuns>> {
        self.0.campaigns().map(|swarms| Arc::new(CampaignsAtDesk(swarms)) as Arc<dyn CampaignRuns>)
    }
}

/// The campaigns of this window, for the operator alone.
struct CampaignsAtDesk(Swarms);

impl CampaignRuns for CampaignsAtDesk {
    fn desk(&self) -> String {
        self.0.desk_id()
    }

    fn parts(&self, campaign: &Campaign) -> Vec<CampaignPart> {
        let all = self.0.targets(campaign).into_iter();
        all.map(|t| CampaignPart { id: t.id, words: t.words }).collect()
    }

    fn providers(&self, campaign: Option<&Campaign>) -> Vec<String> {
        self.0.may_ask(campaign).into_iter().map(|c| c.provider).collect()
    }

    fn start(&self, deck: &str, name: &str, why: &str) -> Result<Campaign, String> {
        self.0.start_as((deck, "", name), None, None, why)
    }

    fn pause(&self, campaign: &str, why: &str) -> Result<(), String> {
        self.0.pause_as(campaign, why)
    }

    fn go_on(&self, campaign: &str, why: &str) -> Result<(), String> {
        self.0.go_on_as(campaign, why)
    }

    fn end(&self, campaign: &str, why: &str) -> Result<(), String> {
        self.0.stop_as(campaign, why)
    }

    fn mark(&self, campaign: &Campaign, part: &str, mark: &str, why: &str) -> String {
        self.0.steer(&campaign.id, &campaign.deck, part, mark, why)
    }
}
