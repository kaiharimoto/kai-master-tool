//! `core/ai/crew/RunProfile.kt`: what a crew may do and spend, the person's and only the person's, kept in its log's first
//! entry. Its tiers only ever make the person's stricter, and an unreadable one is Look only, the strictest.
//!
//! Parity lane: `crew-profile`.

use super::consult_brief;
use super::crew_rules::CrewBounds;
use super::scope_targets;
use super::taint;
use crate::ai::agent_loop::MAX_STEPS;
use crate::ai::tool_spec::ToolSpec;
use crate::ai::tool_tiers::{self, ALLOW, ASK, OFF, ToolTier};
use crate::ai::{distinct, double_to_long, long_to_double, take};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::stored::generated::{AiConnection, AiPrefs, TierCeiling};

/// `RunBudget.NONE`.
pub const NONE: &str = "none";
/// `RunBudget.CLOCK`.
pub const CLOCK: &str = "clock";
/// `RunBudget.PLAN`.
pub const PLAN: &str = "plan";
/// `RunBudget.DOLLARS`.
pub const DOLLARS: &str = "dollars";

kotlinx_class! {
    /// `RunBudget`: nothing set, a wall clock, a share of a plan's limit, or dollars.
    #[derive(Debug, Clone, PartialEq)]
    pub struct RunBudget {
        /// Which.
        "kind" => pub kind: String = NONE.to_string(),
        /// Minutes of working time.
        "minutes" => pub minutes: i32 = 0,
        /// Points of the plan's week.
        "planPercent" => pub plan_percent: i32 = 0,
        /// Dollars at list prices.
        "dollars" => pub dollars: f64 = 0.0,
    }
}

impl Default for RunBudget {
    fn default() -> Self {
        Self { kind: NONE.to_string(), minutes: 0, plan_percent: 0, dollars: 0.0 }
    }
}

impl RunBudget {
    /// `RunBudget(CLOCK, minutes)`.
    #[must_use]
    pub fn of_minutes(minutes: i32) -> Self {
        Self { kind: CLOCK.to_string(), minutes, ..Self::default() }
    }

    /// `RunBudget(DOLLARS, dollars)`.
    #[must_use]
    pub fn of_dollars(dollars: f64) -> Self {
        Self { kind: DOLLARS.to_string(), dollars, ..Self::default() }
    }

    /// `RunBudget(PLAN, planPercent)`.
    #[must_use]
    pub fn of_plan(plan_percent: i32) -> Self {
        Self { kind: PLAN.to_string(), plan_percent, ..Self::default() }
    }

    /// `sanitised()`.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        match self.kind.as_str() {
            CLOCK => Self::of_minutes(self.minutes.clamp(1, 7 * 24 * 60)),
            PLAN => Self::of_plan(self.plan_percent.clamp(1, 100)),
            DOLLARS => {
                Self::of_dollars(if self.dollars.is_finite() { self.dollars.clamp(0.01, 10_000.0) } else { 1.0 })
            }
            _ => Self::default(),
        }
    }

    /// `within(other)`: it allows no more than another: the same kind, no larger, or the other is none.
    #[must_use]
    pub fn within(&self, other: &Self) -> bool {
        let (a, b) = (self.sanitised(), other.sanitised());
        b.kind == NONE
            || (a.kind == b.kind
                && a.minutes <= b.minutes
                && a.plan_percent <= b.plan_percent
                && a.dollars <= b.dollars)
    }

    /// `words`.
    #[must_use]
    pub fn words(&self) -> String {
        let b = self.sanitised();
        match b.kind.as_str() {
            CLOCK => format!("{} minutes", b.minutes),
            PLAN => format!("{} % of the plan's week", b.plan_percent),
            DOLLARS => {
                let cents = double_to_long(b.dollars * 100.0);
                if cents % 100 == 0 {
                    format!("${}", cents / 100)
                } else {
                    format!("${}", kotlin::double_to_string(long_to_double(cents) / 100.0))
                }
            }
            _ => "no limit set".to_string(),
        }
    }
}

/// `RunProfile.VERSION`.
pub const VERSION: i32 = 1;
/// `RunProfile.ROOT_STEPS_MAX`: a root's rounds in one answer at most.
pub const ROOT_STEPS_MAX: i32 = 400;
/// `RunProfile.PARTS_MAX`.
pub const PARTS_MAX: usize = 40;
/// `RunProfile.PART_MAX`.
pub const PART_MAX: usize = 200;
/// `RunProfile.INSIDE_ONLY_REFUSAL`: the host's word to a crew started with nothing from outside.
pub const INSIDE_ONLY_REFUSAL: &str = "This swarm was started to read nothing from outside the app: no web, rulings sites, community lists, course pages or replays. Work from the app and the person's own words, and say in your report what an outside source would have settled.";
/// `RunProfile.PROOF_TOOLS`: tools whose only write is a proof the app computed, which a crew's profile never blocks.
pub const PROOF_TOOLS: &[&str] = &["playbook_check", "brain_check"];
/// `RunProfile.LOOK_ONLY`.
pub const LOOK_ONLY: &str = "look-only";
/// `RunProfile.STUDY`.
pub const STUDY: &str = "study";
/// `RunProfile.FREE_HAND`.
pub const FREE_HAND: &str = "free-hand";
/// `RunProfile.OVERNIGHT`.
pub const OVERNIGHT: &str = "overnight";
/// `RunProfile.CAMPAIGN`: the profile of a Heavy Swarm campaign's unit, which is no preset.
pub const CAMPAIGN: &str = "heavy-swarm";
/// `RunProfile.WAIT`: an agent that needs the person waits in the tray.
pub const WAIT: &str = "wait";
/// `RunProfile.ASSUME`: it assumes no and says so.
pub const ASSUME: &str = "assume";
/// `RunProfile.PARENT`: it asks the agent that started it.
pub const PARENT: &str = "parent";
/// `RunProfile.ASKS`.
pub const ASKS: &[&str] = &[WAIT, ASSUME, PARENT];
/// `RunProfile.PRESETS`.
pub const PRESETS: &[&str] = &[LOOK_ONLY, STUDY, FREE_HAND, OVERNIGHT];

const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

fn ceiling(write: &str, outward: &str, destructive: &str) -> TierCeiling {
    TierCeiling { write: write.to_string(), outward: outward.to_string(), destructive: destructive.to_string() }
}

kotlinx_class! {
    /// `RunProfile`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct RunProfile {
        /// The shape's version.
        "version" => pub version: i32 = VERSION,
        /// A preset's id, or the person's own name for it.
        "name" => pub name: String = LOOK_ONLY.to_string(),
        /// Write, outward and destructive as Allow, Ask or Off.
        "tiers" => pub tiers: TierCeiling = ceiling(OFF, OFF, OFF),
        /// What it may touch.
        "scope" => pub scope: Vec<String> = Vec::new(),
        /// Writing card effects: the person's in every profile.
        "writeEffects" => pub write_effects: String = ASK.to_string(),
        /// With them allowed, the most cards' effects it may have written without asking.
        "effectsBudget" => pub effects_budget: i32 = 0,
        /// What it may spend.
        "budget" => pub budget: RunBudget = RunBudget::default(),
        /// Agents at work at once.
        "parallel" => pub parallel: i32 = 4,
        /// How deep they may start others.
        "depth" => pub depth: i32 = 2,
        /// When an agent needs the person.
        "asks" => pub asks: String = WAIT.to_string(),
        /// Go on by itself after the app restarts.
        "resume" => pub resume: bool = false,
        /// Consults each task may make.
        "consults" never => pub consults: i32 = consult_brief::DEFAULT_CAP,
        /// The parts the work is made of.
        "parts" never => pub parts: Vec<String> = Vec::new(),
        /// The rounds of tools its root may take in one answer; 0 is the panel's own.
        "rootSteps" never => pub root_steps: i32 = 0,
        /// Nothing from outside the app.
        "insideOnly" never => pub inside_only: bool = false,
    }
}

impl Default for RunProfile {
    fn default() -> Self {
        kotlinx::constant("{}")
    }
}

fn strictest(word: &str) -> String {
    if [ALLOW, ASK, OFF].contains(&word) { word } else { OFF }.to_string()
}

fn strict(word: &str) -> i32 {
    match word {
        ALLOW => 0,
        ASK => 1,
        _ => 2,
    }
}

impl RunProfile {
    /// `sanitised()`, within the default bounds.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        self.sanitised_within(&CrewBounds::default())
    }

    /// `sanitised(bounds)`: unknown words read as the strictest, numbers within the engine's bounds.
    #[must_use]
    pub fn sanitised_within(&self, bounds: &CrewBounds) -> Self {
        let trimmed = |list: &[String], most: Option<usize>| -> Vec<String> {
            let cut = |s: &String| most.map_or_else(|| kotlin::trim(s).to_string(), |n| take(kotlin::trim(s), n));
            distinct(list.iter().map(cut).filter(|s| !s.is_empty()))
        };
        let name = take(kotlin::trim(&self.name), 60);
        let outward = if self.inside_only { OFF.to_string() } else { strictest(&self.tiers.outward) };
        let destructive = strictest(&self.tiers.destructive);
        Self {
            version: VERSION,
            name: if kotlin::is_blank(&name) { LOOK_ONLY.to_string() } else { name },
            tiers: ceiling(
                &strictest(&self.tiers.write),
                &outward,
                if destructive == ALLOW { ASK } else { &destructive },
            ),
            scope: trimmed(&self.scope, None).into_iter().take(50).collect(),
            write_effects: strictest(&self.write_effects),
            effects_budget: self.effects_budget,
            budget: self.budget.sanitised(),
            parallel: self.parallel.clamp(1, bounds.at_once_api.max(1)),
            depth: self.depth.clamp(1, bounds.depth.max(1)),
            asks: if ASKS.contains(&self.asks.as_str()) { self.asks.clone() } else { WAIT.to_string() },
            resume: self.resume,
            consults: self.consults.clamp(0, consult_brief::MOST_CAP),
            parts: trimmed(&self.parts, Some(PART_MAX)).into_iter().take(PARTS_MAX).collect(),
            root_steps: self.root_steps.clamp(0, ROOT_STEPS_MAX),
            inside_only: self.inside_only,
        }
    }

    /// `policy(tier, prefs, connection)`: the strictest of this profile, the person's settings and the connection's ceiling.
    #[must_use]
    pub fn policy(&self, tier: ToolTier, prefs: &AiPrefs, connection: Option<&AiConnection>) -> String {
        let person = tool_tiers::policy(tier, prefs, connection);
        let mine = self.sanitised().tiers;
        match tier {
            ToolTier::Read => person,
            ToolTier::Write => tool_tiers::stricter(&person, &mine.write),
            ToolTier::Outward => tool_tiers::stricter(&person, &mine.outward),
            ToolTier::Destructive => tool_tiers::stricter(&person, &mine.destructive),
        }
    }

    /// `studies(deckId)`: whether this is a profile for that deck and for no other: of decks, its scope names that one alone.
    #[must_use]
    pub fn studies(&self, deck: &str) -> bool {
        self.one_deck().as_deref() == Some(deck)
    }

    /// The one deck its scope names; none where it names more, or everything.
    #[must_use]
    pub fn one_deck(&self) -> Option<String> {
        let decks: Vec<&String> =
            self.scope.iter().filter(|s| s.starts_with("deck:") || s.starts_with("decks:")).collect();
        match decks[..] {
            [one] if !self.scope.iter().any(|s| s == "*") => one.strip_prefix("deck:").map(str::to_string),
            _ => None,
        }
    }

    /// `scopeRefusal(targets)`: why a change may not be made under this scope. No declaration touches what no scope names,
    /// and an empty target is never in it.
    #[must_use]
    pub fn scope_refusal(&self, targets: Option<&[String]>) -> Option<String> {
        let scope = self.sanitised().scope;
        if scope.iter().any(|s| s == "*") {
            return None;
        }
        if targets.is_some_and(|all| !all.is_empty() && all.iter().all(|t| scope.contains(t) && !t.ends_with(':'))) {
            return None;
        }
        let names: Vec<&str> = scope.iter().map(|s| s.split_once(':').map_or(s.as_str(), |(_, rest)| rest)).collect();
        let names = names.join(", ");
        let allowed = if names.is_empty() { "nothing" } else { &names };
        Some(format!("This swarm may change only what its profile names ({allowed}): that change is outside it."))
    }

    /// `mayChange(deckName)`: what this crew may change, in words.
    #[must_use]
    pub fn may_change(&self, deck_name: &dyn Fn(&str) -> Option<String>) -> String {
        let scope = self.sanitised().scope;
        if scope.iter().any(|s| s == "*") {
            return "anything its tiers allow".to_string();
        }
        if scope.is_empty() {
            return "nothing: it reads only".to_string();
        }
        let named = |t: &String| {
            t.strip_prefix("deck:").and_then(deck_name).map_or_else(|| t.clone(), |name| format!("the deck {name}"))
        };
        scope.iter().map(named).collect::<Vec<_>>().join(", ")
    }

    /// `barsOutside(tool)`: whether a tool is closed to this crew because it brings outside words in.
    #[must_use]
    pub fn bars_outside(&self, tool: &str) -> bool {
        self.inside_only && taint::reads_outside(tool.strip_prefix(taint::OURS).unwrap_or(tool))
    }

    /// `serverWeb(prefs, connection)`: whether a run may reach the provider's own web.
    #[must_use]
    pub fn server_web(&self, prefs: &AiPrefs, connection: Option<&AiConnection>) -> bool {
        !self.inside_only && self.policy(ToolTier::Outward, prefs, connection) == ALLOW
    }

    /// `offersOutward(spec, prefs, connection)`: whether a tool is offered to the crew's root.
    #[must_use]
    pub fn offers_outward(&self, spec: &ToolSpec, prefs: &AiPrefs, connection: Option<&AiConnection>) -> bool {
        !self.bars_outside(&spec.name)
            && (!tool_tiers::tiers_of(spec, None).contains(&ToolTier::Outward)
                || self.policy(ToolTier::Outward, prefs, connection) != OFF)
    }

    /// `rootRounds`: the rounds the root may take in one answer.
    #[must_use]
    pub fn root_rounds(&self) -> i32 {
        if self.root_steps > 0 { self.root_steps } else { i32::try_from(MAX_STEPS).unwrap_or(i32::MAX) }
    }

    /// `asksNearEnd`: whether the person is asked near the end of the budget: not on Overnight nor in a campaign's
    /// unit, which use the whole of it unattended.
    #[must_use]
    pub fn asks_near_end(&self) -> bool {
        self.name != OVERNIGHT && self.name != CAMPAIGN
    }

    /// `narrows(other)`: true when another gives nothing this one does not.
    #[must_use]
    pub fn narrows(&self, other: &Self) -> bool {
        let (a, b) = (self.sanitised(), other.sanitised());
        a.tiers.within(&b.tiers)
            && strict(&a.write_effects) >= strict(&b.write_effects)
            && a.effects_budget <= b.effects_budget
            && (a.scope.iter().all(|s| b.scope.contains(s)) || b.scope.iter().any(|s| s == "*"))
            && a.parallel <= b.parallel
            && a.depth <= b.depth
            && a.budget.within(&b.budget)
            && (!a.resume || b.resume)
            && a.root_rounds() <= b.root_rounds()
            && (a.inside_only || !b.inside_only)
    }
}

/// `RunProfile.preset(id, writeEffects, deck, deckWeb)`: a starting point the person edits.
#[must_use]
pub fn preset(id: &str, write_effects: &str, deck: Option<&str>, deck_web: Option<&str>) -> RunProfile {
    let write_effects = write_effects.to_string();
    let at_first = RunProfile { write_effects, ..RunProfile::default() };
    match id {
        // A deck in a web keeps its notes in the web's file: Study may write those notes, never the web itself.
        STUDY => RunProfile {
            name: STUDY.to_string(),
            tiers: ceiling(ALLOW, ALLOW, OFF),
            scope: deck
                .map(|d| format!("deck:{d}"))
                .into_iter()
                .chain(deck_web.filter(|_| deck.is_some()).map(scope_targets::notes))
                .collect(),
            budget: RunBudget::of_minutes(60),
            ..at_first
        },
        FREE_HAND => RunProfile {
            name: FREE_HAND.to_string(),
            tiers: ceiling(ALLOW, ALLOW, ASK),
            scope: vec!["*".to_string()],
            budget: RunBudget::of_minutes(60),
            ..at_first
        },
        OVERNIGHT => RunProfile {
            name: OVERNIGHT.to_string(),
            tiers: ceiling(ALLOW, ALLOW, OFF),
            scope: vec!["*".to_string()],
            budget: RunBudget::of_minutes(8 * 60),
            asks: ASSUME.to_string(),
            resume: true,
            root_steps: 200,
            ..at_first
        },
        _ => RunProfile { budget: RunBudget::of_minutes(30), ..at_first },
    }
    .sanitised()
}

/// `RunProfile.encode(p)`.
///
/// # Errors
///
/// A budget of dollars that is no number, as Kotlin throws.
pub fn encode(p: &RunProfile) -> Result<String, Failure> {
    kotlinx::encode(p, &JSON)
}

/// `RunProfile.decode(text)`: one that cannot be read is Look only.
#[must_use]
pub fn decode(text: Option<&str>) -> RunProfile {
    text.and_then(|t| kotlinx::decode::<RunProfile>(t, &JSON).ok())
        .map_or_else(|| preset(LOOK_ONLY, ASK, None, None), |p| p.sanitised())
}
