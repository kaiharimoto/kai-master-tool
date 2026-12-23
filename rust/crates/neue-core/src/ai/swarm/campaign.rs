//! `core/ai/swarm/Campaign.kt`: a deck and its web studied until the person stops it, kept on the desk at
//! `ai/swarm/<id>/campaign.json`: kai's stored data. Its daily line only warns.
//!
//! Parity lane: `swarm-campaign`.

use crate::ai::crew::run_profile::RunProfile;
use crate::ai::take;
use crate::ai::tool_tiers::OFF;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map};
use crate::kotlinx_class;

kotlinx_class! {
    /// `RouteStep`: one step of a role's failover order, a connection of this desk and a pinned model or a family.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RouteStep {
        /// The connection's id.
        "connection" => pub connection: String,
        /// A family of models.
        "family" => pub family: String = String::new(),
        /// A pinned model.
        "model" => pub model: String = String::new(),
        /// How hard it thinks.
        "effort" => pub effort: String = String::new(),
    }
}

impl RouteStep {
    /// `RouteStep(connection, model = model)`.
    #[must_use]
    pub fn new(connection: &str, model: &str) -> Self {
        Self {
            connection: connection.to_string(),
            family: String::new(),
            model: model.to_string(),
            effort: String::new(),
        }
    }
}

kotlinx_class! {
    /// `EffectsBudget`: the field's effects a campaign may have written.
    #[derive(Debug, Clone, PartialEq)]
    pub struct EffectsBudget {
        /// A day's cards.
        "perDay" => pub per_day: i32 = 60,
        /// All of them; 0 is the whole field.
        "total" => pub total: i32 = 0,
        /// About what it costs.
        "dollars" => pub dollars: f64 = 0.0,
    }
}

impl Default for EffectsBudget {
    fn default() -> Self {
        Self { per_day: 60, total: 0, dollars: 0.0 }
    }
}

kotlinx_class! {
    /// `Lanes`: how many units run at once.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Lanes {
        /// On one connection.
        "perConnection" => pub per_connection: i32 = 2,
        /// On the engine.
        "cpu" => pub cpu: i32 = 1,
    }
}

impl Default for Lanes {
    fn default() -> Self {
        Self { per_connection: 2, cpu: 1 }
    }
}

impl Lanes {
    /// `sanitised()`.
    #[must_use]
    pub fn sanitised(self) -> Self {
        Self { per_connection: self.per_connection.clamp(1, 8), cpu: self.cpu.clamp(1, 4) }
    }
}

kotlinx_class! {
    /// `QuietHours`: hours of the day with no model units, across midnight when the end is the smaller.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct QuietHours {
        /// From this hour.
        "from" => pub from: i32,
        /// Up to this one.
        "to" => pub to: i32,
    }
}

impl QuietHours {
    /// `quiet(hour)`.
    #[must_use]
    pub fn quiet(self, hour: i32) -> bool {
        if self.from <= self.to { (self.from..self.to).contains(&hour) } else { hour >= self.from || hour < self.to }
    }
}

/// `Campaign.RUNNING`.
pub const RUNNING: &str = "running";
/// `Campaign.PAUSED`.
pub const PAUSED: &str = "paused";
/// `Campaign.STOPPED`.
pub const STOPPED: &str = "stopped";
/// `Campaign.STATES`.
pub const STATES: &[&str] = &[RUNNING, PAUSED, STOPPED];
/// `Campaign.DEFAULT_WARN`.
pub const DEFAULT_WARN: f64 = 150.0;
/// `Campaign.START_WORDS`: what the start card shows and the person says yes to.
pub const START_WORDS: &str = "The advisor keeps or undoes what the swarm writes without asking you. Every decision is saved for you to review and reverse.";

kotlinx_class! {
    /// `Campaign`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Campaign {
        /// Its id.
        "id" => pub id: String,
        /// Its name.
        "name" => pub name: String = String::new(),
        /// The deck it studies.
        "deck" => pub deck: String,
        /// Its web.
        "web" => pub web: String = String::new(),
        /// When it was made.
        "made" => pub made: i64 = 0,
        /// The desk that runs it.
        "desk" => pub desk: String = String::new(),
        /// What its units may do.
        "profile" => pub profile: RunProfile = RunProfile::default(),
        /// Each role's failover order, best first.
        "failover" => pub failover: Map<String, Vec<RouteStep>> = Map::default(),
        /// Whether the person set the orders on the start card.
        "ordersSet" => pub orders_set: bool = false,
        /// A day's dollars past which it warns.
        "warnAt" => pub warn_at: f64 = DEFAULT_WARN,
        /// Its quiet hours.
        "quiet" => pub quiet: Option<QuietHours> = None,
        /// The field's effects it may have written.
        "effects" => pub effects: EffectsBudget = EffectsBudget::default(),
        /// Its lanes.
        "lanes" => pub lanes: Lanes = Lanes::default(),
        /// Drafts waiting past which no writing unit starts.
        "keepBacklog" => pub keep_backlog: i32 = 40,
        /// Spot checks offered each time the journal opens.
        "spotCheck" => pub spot_check: i32 = 5,
        /// The calibration bar.
        "bar" => pub bar: f64 = 0.85,
        /// A cycle's length.
        "cycleHours" => pub cycle_hours: i32 = 6,
        /// [`RUNNING`], [`PAUSED`] or [`STOPPED`].
        "state" => pub state: String = RUNNING.to_string(),
    }
}

impl Campaign {
    /// `Campaign(id, deck)`: the rest at its defaults.
    #[must_use]
    pub fn new(id: &str, deck: &str) -> Self {
        Self {
            id: id.to_string(),
            name: String::new(),
            deck: deck.to_string(),
            web: String::new(),
            made: 0,
            desk: String::new(),
            profile: RunProfile::default(),
            failover: Map::default(),
            orders_set: false,
            warn_at: DEFAULT_WARN,
            quiet: None,
            effects: EffectsBudget::default(),
            lanes: Lanes::default(),
            keep_backlog: 40,
            spot_check: 5,
            bar: 0.85,
            cycle_hours: 6,
            state: RUNNING.to_string(),
        }
    }

    /// `sanitised()`: its profile never destructive and never taken up again by itself, its numbers in bounds, a state
    /// this build does not know paused.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let mut profile = self.profile.sanitised();
        profile.tiers.destructive = OFF.to_string();
        profile.resume = false;
        let warns = self.warn_at.is_finite() && self.warn_at > 0.0;
        Self {
            name: take(kotlin::trim(&self.name), 80),
            profile,
            warn_at: if warns { self.warn_at.min(100_000.0) } else { DEFAULT_WARN },
            lanes: self.lanes.sanitised(),
            keep_backlog: self.keep_backlog.clamp(1, 1_000),
            spot_check: self.spot_check.clamp(0, 50),
            bar: self.bar.clamp(0.5, 0.99),
            cycle_hours: self.cycle_hours.clamp(1, 48),
            state: if STATES.contains(&self.state.as_str()) { self.state.clone() } else { PAUSED.to_string() },
            ..self.clone()
        }
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, pretty_print: true, ..Config::DEFAULT };

/// `CampaignCodec.read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> Option<Campaign> {
    kotlinx::decode::<Campaign>(text?, &JSON).ok().map(|c| c.sanitised())
}

/// `CampaignCodec.write(c)`.
///
/// # Errors
///
/// A number that is not finite.
pub fn write(c: &Campaign) -> Result<String, Failure> {
    kotlinx::encode(c, &JSON)
}
