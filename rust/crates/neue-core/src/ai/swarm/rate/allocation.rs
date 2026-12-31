//! `core/ai/swarm/rate/Allocation.kt`: where the lanes go: to the largest gain per hour, a tenth to the parts with the fewest
//! readings, a third at most to what the planner proposed, and first of all to a part not read for three cycles. The
//! person's marks change where work goes, never a rating: this reads ratings and writes none.
//!
//! Parity lane: `swarm-rate`.

use std::collections::HashMap;

use super::competency::Rating;
use super::parts::{DECISIONS, FIELD, GUIDE, LINES, MATCHUP, PLAN, Part, RULINGS, SIDING};
use crate::ai::first_max;
use crate::ai::swarm::keep::unit_job;
use crate::kotlin;
use crate::kotlinx_class;

kotlinx_class! {
    /// `UnitResult`: what one finished unit did to a part.
    #[derive(Debug, Clone, PartialEq)]
    pub struct UnitResult {
        /// The part's kind.
        "partKind" => pub part_kind: String,
        /// The unit's.
        "unitKind" => pub unit_kind: String,
        /// The hours it took.
        "hours" => pub hours: f64,
        /// How far the low end of the part's rating rose.
        "gain" => pub gain: f64,
        /// When.
        "at" => pub at: i64 = 0,
    }
}

/// `Yield.LAST`: the units of a pair read.
pub const LAST: usize = 20;
/// `Yield.FLOOR`: what a kind that gained nothing is still taken to yield.
pub const FLOOR: f64 = 0.02;
/// `Yield.UNTRIED`.
pub const UNTRIED: f64 = 0.05;

/// `Yield.of(results, partKind, unitKind)`: how much a unit kind raises a kind of part an hour, on this desk.
#[must_use]
pub fn yield_of(results: &[UnitResult], part_kind: &str, unit_kind: &str) -> f64 {
    let mut mine: Vec<&UnitResult> =
        results.iter().filter(|r| r.part_kind == part_kind && r.unit_kind == unit_kind).collect();
    if mine.is_empty() {
        return UNTRIED;
    }
    mine.sort_by_key(|r| r.at);
    let last = &mine[mine.len().saturating_sub(LAST)..];
    let hours = last.iter().fold(0.0, |s, r| s + r.hours.max(0.05));
    (last.iter().fold(0.0, |s, r| s + r.gain.max(0.0)) / hours).max(FLOOR)
}

/// `Allocation.DIMINISH`: what each unit on a part leaves of its gain.
pub const DIMINISH: f64 = 0.7;
/// `Allocation.PLANNER_BOOST`.
pub const PLANNER_BOOST: f64 = 1.5;
/// `Allocation.PLANNER_SHARE`.
pub const PLANNER_SHARE: f64 = 1.0 / 3.0;
/// `Allocation.STARVE_SHARE`.
pub const STARVE_SHARE: f64 = 0.1;
/// `Allocation.STALE_CYCLES`.
pub const STALE_CYCLES: i32 = 3;
/// `Allocation.FEWEST`: why a unit was queued, as the log keeps it and a cycle's shares are counted by.
pub const FEWEST: &str = "fewest readings";
/// `Allocation.PLANNED`.
pub const PLANNED: &str = "the planner proposed it";
const LARGEST: &str = "the largest gain per hour";

/// `Allocation.MEASURING[kind]`: the unit kind that measures a kind of part.
#[must_use]
pub fn measuring(part_kind: &str) -> Option<&'static str> {
    match part_kind {
        PLAN | FIELD | GUIDE => Some("teach-back"),
        LINES | DECISIONS | RULINGS => Some("check"),
        MATCHUP | SIDING => Some("series"),
        _ => None,
    }
}

/// `Allocation.WRITING[kind]`: the unit kind that writes for a kind of part.
#[must_use]
pub fn writing(part_kind: &str) -> Option<&'static str> {
    match part_kind {
        PLAN => Some(unit_job::STUDY_PLAN),
        GUIDE => Some(unit_job::CHAPTER),
        LINES | RULINGS => Some("study-line"),
        DECISIONS => Some(unit_job::STUDY_DECISION),
        FIELD => Some("opponent-read"),
        MATCHUP | SIDING => Some("matchup-study"),
        _ => None,
    }
}

/// `Allocation.Choice`: one unit the allocation chose.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// The part's id.
    pub part: String,
    /// Its kind.
    pub part_kind: String,
    /// The unit's kind.
    pub unit_kind: String,
    /// The gain an hour it was chosen by.
    pub gain: f64,
    /// Why.
    pub why: String,
    /// Whether it is the planner's.
    pub planner: bool,
    /// What the planner said it is to work on; empty for the app's own choice.
    pub target: String,
}

/// `Allocation.Planned`: a planner's admitted item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// The part's id.
    pub part: String,
    /// The unit's kind.
    pub unit_kind: String,
    /// What it works on.
    pub target: String,
}

/// `Allocation.Inputs`.
pub struct Inputs<'a> {
    /// The campaign's parts.
    pub parts: Vec<Part>,
    /// Their ratings, by id.
    pub ratings: HashMap<String, Rating>,
    /// What finished units did.
    pub results: Vec<UnitResult>,
    /// Each part's multiplier from the person's marks.
    pub marks: HashMap<String, f64>,
    /// Units queued or running, by part.
    pub busy: HashMap<String, i32>,
    /// Cycles since each part was last read.
    pub unread: HashMap<String, i32>,
    /// The planner's admitted items.
    pub planned: Vec<Planned>,
    /// Part kinds whose class the person's checks paused.
    pub paused_kinds: Vec<String>,
    /// The unit kinds this desk can run now.
    pub runnable: Vec<String>,
    /// Whether writing units may start.
    pub writing: bool,
    /// Whether a unit kind can move a part now.
    pub moves: &'a dyn Fn(&Part, &str) -> bool,
    /// The lanes the whole cycle has.
    pub cycle_lanes: i32,
    /// Units queued this cycle for the fewest readings.
    pub starved_this_cycle: i32,
    /// And for the planner.
    pub planned_this_cycle: i32,
    /// Units chosen this cycle, by part.
    pub chosen_this_cycle: HashMap<String, i32>,
    /// The parts that rest (`Rests`): no unit writes for one, and what measures it goes on.
    pub resting: Vec<String>,
}

impl Inputs<'_> {
    /// `Inputs(parts, ratings, results, runnable = runnable)`, every kind able to move every part.
    #[must_use]
    pub fn new(
        parts: Vec<Part>,
        ratings: HashMap<String, Rating>,
        results: Vec<UnitResult>,
        runnable: Vec<String>,
    ) -> Self {
        Self {
            parts,
            ratings,
            results,
            marks: HashMap::new(),
            busy: HashMap::new(),
            unread: HashMap::new(),
            planned: Vec::new(),
            paused_kinds: Vec::new(),
            runnable,
            writing: true,
            moves: &|_, _| true,
            cycle_lanes: 0,
            starved_this_cycle: 0,
            planned_this_cycle: 0,
            chosen_this_cycle: HashMap::new(),
            resting: Vec::new(),
        }
    }

    fn can(&self, p: &Part, kind: &str) -> bool {
        let rests = writing(&p.kind) == Some(kind) && self.resting.contains(&p.id);
        !rests && self.runnable.iter().any(|k| k == kind) && (self.moves)(p, kind)
    }

    fn mark(&self, p: &Part) -> f64 {
        self.marks.get(&p.id).copied().unwrap_or(1.0)
    }

    fn kinds_for(&self, p: &Part) -> impl Iterator<Item = &'static str> {
        let writes = writing(&p.kind).filter(|_| self.writing);
        writes.into_iter().chain(measuring(&p.kind)).filter(|k| self.can(p, k))
    }

    fn best(&self, p: &Part) -> Option<(&'static str, f64)> {
        first_max(self.kinds_for(p).map(|k| (k, gain(p, k, self))), |(_, g)| *g)
    }
}

/// `Allocation.gain(p, rating, unitKind, i)`: the part's gain an hour, before diminishing.
#[must_use]
pub fn gain(p: &Part, unit_kind: &str, i: &Inputs<'_>) -> f64 {
    let gap = 1.0 - i.ratings.get(&p.id).map_or(0.0, |r| r.low);
    let g = p.weight * gap * yield_of(&i.results, &p.kind, unit_kind) * i.mark(p);
    if i.paused_kinds.contains(&p.kind) { g / 2.0 } else { g }
}

/// The units chosen so far, and how many each part has.
struct Taken {
    out: Vec<Choice>,
    busy: HashMap<String, i32>,
    /// The planner's items taken, by their place: each is one unit's work, and is never given to two.
    planned: Vec<usize>,
}

impl Taken {
    fn take(&mut self, p: &Part, unit_kind: &str, gain: f64, why: String, planned: Option<(usize, &str)>) {
        let n = self.busy.entry(p.id.clone()).or_insert(0);
        *n = n.wrapping_add(1);
        self.out.push(Choice {
            part: p.id.clone(),
            part_kind: p.kind.clone(),
            unit_kind: unit_kind.to_string(),
            gain,
            why,
            planner: planned.is_some(),
            target: planned.map_or("", |(_, target)| target).to_string(),
        });
        self.planned.extend(planned.map(|(at, _)| at));
    }

    /// What is left of a part's gain. Counted down to nothing, not through every unit a file may name.
    fn left(&self, p: &Part) -> f64 {
        let mut left = 1.0;
        for _ in 0..self.busy.get(&p.id).copied().unwrap_or(0).min(4_000) {
            left *= DIMINISH;
        }
        left
    }
}

fn share(total: i32, of: f64) -> i32 {
    crate::ai::double_to_int(f64::from(total) * of)
}

/// `Allocation.choose(i, lanes)`: units chosen in order.
#[must_use]
pub fn choose(i: &Inputs<'_>, lanes: i32) -> Vec<Choice> {
    let Some(lanes_free) = usize::try_from(lanes).ok().filter(|n| *n > 0) else { return Vec::new() };
    let mut taken = Taken { out: Vec::new(), busy: i.busy.clone(), planned: Vec::new() };
    for (part, n) in &i.chosen_this_cycle {
        let was = taken.busy.entry(part.clone()).or_insert(0);
        *was = was.wrapping_add(*n);
    }
    let parts: Vec<&Part> = i.parts.iter().filter(|p| i.mark(p) > 0.0).collect();
    let total = lanes.max(i.cycle_lanes);

    // A part not read for three cycles: a measuring unit before anything else of its own.
    for p in &parts {
        let unread = i.unread.get(&p.id).copied().unwrap_or(0);
        let Some(k) = measuring(&p.kind).filter(|_| unread >= STALE_CYCLES) else { continue };
        if taken.out.len() < lanes_free && i.can(p, k) {
            taken.take(p, k, gain(p, k, i), format!("not read for {unread} cycles"), None);
        }
    }

    // Never starved: a tenth of the cycle's lanes, at least one, to the parts with the fewest readings a unit can work on.
    let starve = share(total, STARVE_SHARE).max(1).wrapping_sub(i.starved_this_cycle).max(0);
    let readings = |p: &Part| i.ratings.get(&p.id).map_or(0, |r| r.readings.len());
    let mut fewest: Vec<(&Part, &str, f64)> = parts
        .iter()
        .filter(|p| !taken.busy.contains_key(&p.id))
        .filter_map(|p| i.best(p).map(|(k, g)| (*p, k, g)))
        .collect();
    fewest.sort_by(|(a, ..), (b, ..)| readings(a).cmp(&readings(b)).then_with(|| kotlin::compare(&a.id, &b.id)));
    for (p, k, g) in fewest.into_iter().take(usize::try_from(starve).unwrap_or(0)) {
        if taken.out.len() < lanes_free {
            taken.take(p, k, g, FEWEST.to_string(), None);
        }
    }

    // The planner's: a third of the cycle's lanes, at least one while it has an item, the first taken outright.
    let planned = |taken: &Taken| -> Vec<(&Part, &str, f64, usize)> {
        let on = |pl: &Planned| parts.iter().find(|p| p.id == pl.part).copied();
        i.planned
            .iter()
            .enumerate()
            .filter(|(at, _)| !taken.planned.contains(at))
            .filter_map(|(at, pl)| on(pl).map(|p| (p, pl.unit_kind.as_str(), at)))
            .filter(|(p, k, _)| i.can(p, k))
            .map(|(p, k, at)| (p, k, gain(p, k, i) * PLANNER_BOOST * taken.left(p), at))
            .collect()
    };
    let target = |at: usize| (at, i.planned.get(at).map_or("", |pl| pl.target.as_str()));
    let most = share(total, PLANNER_SHARE).max(i32::from(!i.planned.is_empty()));
    let most = most.wrapping_sub(i.planned_this_cycle).max(0);
    let mut planners = 0;
    if most > 0
        && taken.out.len() < lanes_free
        && let Some((p, k, g, at)) = first_max(planned(&taken), |(_, _, g, _)| *g)
    {
        taken.take(p, k, g, PLANNED.to_string(), Some(target(at)));
        planners += 1;
    }

    // The rest by gain an hour, diminishing as each unit is queued on a part.
    while taken.out.len() < lanes_free {
        let own = parts.iter().flat_map(|p| i.kinds_for(p).map(|k| (*p, k, gain(p, k, i) * taken.left(p), None)));
        let proposed = if planners < most { planned(&taken) } else { Vec::new() };
        let all: Vec<_> = own.chain(proposed.into_iter().map(|(p, k, g, at)| (p, k, g, Some(at)))).collect();
        let Some((p, k, g, theirs)) = first_max(all, |(_, _, g, _)| *g).filter(|(_, _, g, _)| *g > 0.0) else { break };
        planners += i32::from(theirs.is_some());
        let why = if theirs.is_some() { PLANNED } else { LARGEST };
        taken.take(p, k, g, why.to_string(), theirs.map(target));
    }
    taken.out
}
