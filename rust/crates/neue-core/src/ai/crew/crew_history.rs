//! `core/ai/crew/CrewHistory.kt`: a finished crew as history, kept beside the conversation and synced so another device can
//! show it: read-only outside text, never resumed there and never put in a prompt.
//!
//! Parity lane: `crew-log`.

use super::agent_role;
use super::crew_fold::CrewSnapshot;
use crate::ai::memory::ai_memory::safe_id;
use crate::ai::take;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

kotlinx_class! {
    /// `CrewHistory.Task`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Task {
        /// Its id.
        "id" => pub id: String,
        /// Its role.
        "role" => pub role: String,
        /// Its state, in words.
        "state" => pub state: String,
        /// Its brief.
        "brief" => pub brief: String = String::new(),
        /// Its report.
        "report" => pub report: String = String::new(),
        /// Why it failed.
        "why" => pub why: String = String::new(),
    }
}

kotlinx_class! {
    /// `CrewHistory`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CrewHistory {
        /// Its conversation.
        "conversation" => pub conversation: String,
        /// Its log's own name.
        "run" => pub run: String,
        /// When it ended.
        "endedAt" => pub ended_at: i64 = 0,
        /// Its profile's name.
        "profile" => pub profile: String = String::new(),
        /// Its tasks.
        "tasks" => pub tasks: Vec<Task> = Vec::new(),
    }
}

/// `CrewHistory.FOLDER`.
pub const FOLDER: &str = "crewhistory";
/// `CrewHistory.MATCH`: a match's crew is never history.
pub const MATCH: &str = agent_role::MATCH_CREW;

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// The app's own work is no crew of agents.
fn own(role: &str) -> bool {
    [agent_role::CHECKER, agent_role::SLEEPER, agent_role::JUDGE, agent_role::SEAT].contains(&role)
}

/// `CrewHistory.dir(conversation)`.
#[must_use]
pub fn dir(conversation: &str) -> String {
    format!("{FOLDER}/{}", safe_id(conversation))
}

/// `CrewHistory.path(conversation, run)`.
#[must_use]
pub fn path(conversation: &str, run: &str) -> String {
    format!("{}/{}.json", dir(conversation), safe_id(run))
}

/// `CrewHistory.of(conversation, run, crew, now)`: a crew as history once every task has ended and one of them was a
/// model's agent.
#[must_use]
pub fn of(conversation: &str, run: &str, crew: &CrewSnapshot, now: i64) -> Option<CrewHistory> {
    if conversation.starts_with(MATCH) || crew.tasks.iter().any(|t| t.role == agent_role::SEAT) {
        return None;
    }
    if crew.active().next().is_some() || crew.tasks.iter().all(|t| own(&t.role)) {
        return None;
    }
    Some(CrewHistory {
        conversation: conversation.to_string(),
        run: run.to_string(),
        ended_at: crew.tasks.iter().filter_map(|t| t.ended_at).max().unwrap_or(now),
        profile: crew.profile.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
        tasks: crew
            .tasks
            .iter()
            .filter(|t| !own(&t.role))
            .map(|t| Task {
                id: t.id.clone(),
                role: t.role.clone(),
                state: t.state.word().to_string(),
                brief: take(&t.brief, 2_000),
                report: take(&t.report, 20_000),
                why: take(&t.why, 600),
            })
            .collect(),
    })
}

/// `CrewHistory.read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> Option<CrewHistory> {
    kotlinx::decode(text?, &JSON).ok()
}

/// `CrewHistory.write(h)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write(h: &CrewHistory) -> Result<String, Failure> {
    kotlinx::encode(h, &JSON)
}
