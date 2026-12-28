//! `core/ai/swarm/CampaignDecisions.kt`: what a campaign's loop decides on the desk: whether it is taken up at launch,
//! whether a failed unit's connection is out, how long the loop backs off and whether it may step. An outage is read from
//! typed signals alone, never from a model's words.
//!
//! Parity lane: `swarm-campaign`.

use std::sync::LazyLock;

use super::campaign::{RUNNING, STOPPED};
use super::campaign_log::UnitView;
use super::failover::{self, Out};
use crate::ai::crew::crew_failure;
use crate::ai::take;
use crate::ai::web::one_line;
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `CampaignDecisions.AtLaunch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtLaunch {
    /// `RUN`.
    Run,
    /// `LEAVE`.
    Leave,
    /// `PAUSE`: for the person's Start.
    Pause,
}

impl AtLaunch {
    /// `name`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Run => "RUN",
            Self::Leave => "LEAVE",
            Self::Pause => "PAUSE",
        }
    }
}

/// `atLaunch(state, madeOn, thisDesk, holdsLock)`: a running campaign of another desk (a backup restored, a folder copied) is
/// paused, never run from a file; one instance of the app runs any.
#[must_use]
pub fn at_launch(state: &str, made_on: &str, this_desk: &str, holds_lock: bool) -> AtLaunch {
    if !holds_lock || state != RUNNING {
        AtLaunch::Leave
    } else if !kotlin::is_blank(made_on) && made_on != this_desk {
        AtLaunch::Pause
    } else {
        AtLaunch::Run
    }
}

/// `requeue(running, atWork)`: the units a launch queues again.
#[must_use]
pub fn requeue<'a>(running: &[&'a UnitView], at_work: &[String]) -> Vec<&'a UnitView> {
    running.iter().filter(|u| !at_work.contains(&u.unit) && !at_work.contains(&u.draft)).copied().collect()
}

/// `CampaignDecisions.Ended`: how a unit's end reads for its connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Ended {
    /// The HTTP status of the provider's last refusal.
    pub status: Option<i32>,
    /// How long the connection has stayed busy.
    pub waited_ms: i64,
    /// The unit's own budget ended it.
    pub own_budget: bool,
    /// The connection's own spending limit refused it.
    pub spent: bool,
    /// The key was refused.
    pub key_refused: bool,
    /// It stayed busy past its retries.
    pub busy: bool,
}

/// `NO_CREDIT`: the status that says nothing is left to pay with: waiting mends it for nobody, so the unit moves at once (B483).
const NO_CREDIT: i32 = 402;

fn is_limit(busy: bool, status: Option<i32>) -> bool {
    busy || matches!(status, Some(429 | 529))
}

impl Ended {
    /// `limited`: the connection may answer again later.
    #[must_use]
    pub fn limited(&self) -> bool {
        is_limit(self.busy, self.status)
    }
}

/// `ended(failure, ownBudget, busySinceMs, now)`: a unit's failure read for its typed signals.
#[must_use]
pub fn ended(failure: &str, own_budget: bool, busy_since_ms: Option<i64>, now: i64) -> Ended {
    let status = status(failure);
    let busy = crew_failure::busy(failure);
    let since = busy_since_ms.filter(|_| is_limit(busy, status));
    Ended {
        status,
        waited_ms: since.map_or(0, |since| now.wrapping_sub(since).max(0)),
        own_budget,
        spent: status == Some(NO_CREDIT),
        key_refused: crew_failure::key_refused(failure),
        busy,
    }
}

/// `outage(e)`: why the connection is out: a refused key at once, a limit once it has been waited out.
#[must_use]
pub fn outage(e: &Ended) -> Option<Out> {
    if e.own_budget {
        None
    } else if e.key_refused || matches!(e.status, Some(401 | 403)) {
        Some(Out::Key)
    } else if e.spent {
        Some(Out::Spent)
    } else if e.limited() {
        failover::out(e.waited_ms, false, false, false)
    } else {
        None
    }
}

/// `retryLater(e)`: a limited connection not yet waited out: the unit goes back in the queue on the same order.
#[must_use]
pub fn retry_later(e: &Ended) -> bool {
    !e.own_budget && e.limited() && outage(e).is_none()
}

static STATUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        "(?i)(?:\\bhttp(?:/[0-9.]+)?\\s*|\\bstatus(?:\\s*code)?[:= ]\\s*)([1-5][0-9]{2})\\b|^\\s*([1-5][0-9]{2})\\s+[A-Z][a-z]|\\b(?:Anthropic|OpenAI|The provider) answered ([1-5][0-9]{2})\\b|\\bAPI Error[: (]{1,3}([1-5][0-9]{2})\\b",
        false,
    )
});

/// `status(failure)`: the HTTP status a failure names as one, never a number in prose.
#[must_use]
pub fn status(failure: &str) -> Option<i32> {
    let found = STATUS.find(failure)?;
    found.groups.iter().skip(1).find(|g| !g.is_empty()).and_then(|g| kotlin::to_int_or_null(g))
}

/// `COULD_NOT_START`: how a unit that could not start says so, typed by the desk.
pub const COULD_NOT_START: &str = "The unit could not start";

/// `pauses(failure)`: whether a unit's end pauses its campaign: it would fail the same way on every relaunch.
#[must_use]
pub fn pauses(failure: &str) -> bool {
    failure.starts_with(COULD_NOT_START) || matches!(status(failure), Some(400 | 404))
}

/// `CampaignDecisions.pausedNote(campaign, connection, failure)`: what the person is told as the last connection that could do its
/// units' work refused them.
#[must_use]
pub fn paused_note(campaign: &str, connection: &str, failure: &str) -> String {
    let why = one_line::of(failure, 160, true);
    format!("{campaign} is paused, since no connection is left for its work: {connection} refused it ({why}).")
}

/// `MAX_BACKOFF_MS`.
pub const MAX_BACKOFF_MS: i64 = 60 * 60_000;

/// `backoffMs(failures, tickMs)`: doubling from a tick, an hour at most.
#[must_use]
pub fn backoff_ms(failures: i32, tick_ms: i64) -> i64 {
    match u32::try_from(failures) {
        Err(_) | Ok(0) => tick_ms,
        Ok(n) => tick_ms.wrapping_shl((n - 1).min(12)).min(MAX_BACKOFF_MS).max(tick_ms),
    }
}

/// `mayStep(state, heavySwarm, aiEnabled)`: read at every step.
#[must_use]
pub fn may_step(state: &str, heavy_swarm: bool, ai_enabled: bool) -> bool {
    state == RUNNING && heavy_swarm && ai_enabled
}

/// `ends(state, heavySwarm, aiEnabled)`: whether a loop ends rather than waits.
#[must_use]
pub fn ends(state: &str, heavy_swarm: bool, ai_enabled: bool) -> bool {
    state == STOPPED || !heavy_swarm || !ai_enabled
}

/// `WHY_CHARS`.
pub const WHY_CHARS: usize = 300;

/// `why(words)`: a failure's words as the log keeps them, one line and capped.
#[must_use]
pub fn why(words: Option<&str>) -> String {
    take(kotlin::trim(&words.unwrap_or_default().replace(['\n', '\r'], " ")), WHY_CHARS)
}
