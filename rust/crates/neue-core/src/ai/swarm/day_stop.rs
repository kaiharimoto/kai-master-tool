//! An amount a day at which a campaign stops asking models, for whoever wants one (IMPROVEMENTS 122): off until the person sets it, and Rust's
//! own. The line a campaign has only warns; this holds. At the amount nothing new is asked, what is at work is cut and queued again with its
//! draft, and the next day it goes on by itself.
//!
//! **What has no price the app knows is not in the count**, a plan's answers too: it is not known, and it is said so.
//!
//! Its own file beside the campaign's: the last Kotlin app writes `campaign.json` anew, and would leave a field of ours out of it. One that is
//! there and does not read is never taken for none.
//!
//! Held by `tests/day_stop.rs`: no Kotlin came before it.

use crate::ai::swarm::campaign_log::CampaignEntry;
use crate::ai::swarm::swarm_paths;
use crate::ai::usage::dollars::{self, MOST};
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// Its file in a campaign's folder.
pub const FILE: &str = "day-stop.json";
/// The line of a campaign's log that says it stopped for the day. No app takes it for a change of the campaign's state.
pub const SAID: &str = "day-stopped";
const TOMORROW: &str = ": it goes on by itself tomorrow";
/// Said of a file that does not read.
pub const UNREADABLE: &str =
    "The amount a day at which this campaign stops could not be read, so nothing is asked for it. Set it again.";

kotlinx_class! {
    /// The amount.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct DayStop {
        /// In cents.
        "cents" => pub cents: i64,
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// Its place under Ai's folder.
#[must_use]
pub fn path(campaign: &str) -> String {
    format!("{}/{FILE}", swarm_paths::dir(campaign))
}

/// What the file says: none where there is no file.
///
/// # Errors
///
/// It is there and says no amount.
pub fn read(text: Option<&str>) -> Result<Option<DayStop>, &'static str> {
    let Some(text) = text else { return Ok(None) };
    let stop = kotlinx::decode::<DayStop>(text, &JSON).ok().filter(|stop| (1..=MOST).contains(&stop.cents));
    stop.map(Some).ok_or(UNREADABLE)
}

/// As it is written.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write(stop: &DayStop) -> Result<String, Failure> {
    kotlinx::encode(stop, &JSON)
}

/// The amount somebody typed: none where nothing is typed.
///
/// # Errors
///
/// It is no sum, or is nothing: a campaign that may spend nothing is not started.
pub fn typed(text: &str) -> Result<Option<DayStop>, &'static str> {
    match dollars::read(text) {
        dollars::Read::Nothing => Ok(None),
        dollars::Read::Sum(0) => Err("Say more than nothing, or turn it off."),
        dollars::Read::Sum(cents) if cents <= MOST => Ok(Some(DayStop { cents })),
        dollars::Read::Sum(_) => Err(dollars::TOO_MUCH),
        dollars::Read::Unclear => Err(dollars::UNCLEAR),
    }
}

impl DayStop {
    /// Whether `dollars`, a day's, come to it.
    #[must_use]
    pub fn is_reached(self, dollars: f64) -> bool {
        // A sum of many prices is a hair beside the cents it comes to.
        dollars * 100.0 + 1e-6 >= dollars::dollars(self.cents) * 100.0
    }

    /// The amount: "$20" or "$2.50".
    #[must_use]
    pub fn amount(self) -> String {
        let all = dollars::understood(&dollars::typed(self.cents)).unwrap_or_default();
        all.strip_suffix(".00").map_or_else(|| all.clone(), str::to_string)
    }

    /// What is said of it beside the day's spending. A `paused` campaign goes on when the person says so, and not by itself.
    #[must_use]
    pub fn words(self, reached: bool, paused: bool) -> String {
        let amount = self.amount();
        match (reached, paused) {
            (true, false) => format!("Stopped for today at {amount}{TOMORROW}"),
            (true, true) => format!("Stopped for today at {amount}"),
            (false, _) => format!("Stops for the day at {amount}"),
        }
    }
}

/// Whether `log` has `words` for the day `today` already, paused or not: they are told once, and again where another amount was set and
/// reached.
#[must_use]
pub fn is_said(log: &[CampaignEntry], words: &str, today: &dyn Fn(i64) -> bool) -> bool {
    let bare = |words: &str| words.trim_end_matches('.').trim_end_matches(TOMORROW).to_string();
    log.iter().rev().any(|e| e.kind == SAID && bare(&e.why) == bare(words) && today(e.at))
}
