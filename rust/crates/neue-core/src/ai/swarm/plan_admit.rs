//! `core/ai/swarm/PlanAdmit.kt`: the planner proposes a cycle's work and code admits it: never a gate, an exam, a teach-back,
//! effects or another plan, never outside the campaign, never twice; and its estimate of a part only where nothing has
//! measured it.
//!
//! Parity lane: `swarm-rate`.

use std::sync::LazyLock;

use super::rate::allocation::Planned;
use super::rate::competency::{MEASURED, Rating};
use super::rate::parts::Part;
use crate::ai::take;
use crate::ai::tool_spec::{self, ToolGroup, ToolSpec, schema};
use crate::json::Object;
use crate::kotlin;

/// `PlanAdmit.TOOL`.
pub const TOOL: &str = "swarm_propose";
/// `PlanAdmit.MOST`.
pub const MOST: usize = 12;
/// `PlanAdmit.PROPOSABLE`: the unit kinds a planner may propose, in the order of their letters.
pub const PROPOSABLE: &[&str] = &[
    "chapter",
    "check",
    "map",
    "matchup-study",
    "opponent-read",
    "seminar-read",
    "study-decision",
    "study-line",
    "study-plan",
];
/// `PlanAdmit.NEVER`: what it may never start.
pub const NEVER: &[&str] = &["series", "exam", "teach-back", "effects", "plan", "league"];

/// `PlanAdmit.SPEC`.
pub static SPEC: LazyLock<ToolSpec> = LazyLock::new(|| {
    let input = schema(|s| {
        s.objects("items", &format!("At most {MOST} pieces of work"), true, |o| {
            o.string("kind", &format!("One of: {}", PROPOSABLE.join(", ")), true);
            o.string("part", "The part's id, from the board", true);
            o.string(
                "target",
                "What it works on: an entry, a card, a board, a matchup — an id from the board or the deck",
                true,
            );
            o.string("why", "Why now, in a sentence the person will read", true);
        });
        s.objects("ratings", "Estimates for parts with no measured reading only", false, |o| {
            o.string("part", "The part's id", true);
            o.number("value", "0 to 1", true);
            o.string("why", "Why", true);
        });
    });
    ToolSpec {
        phase: 3,
        ..ToolSpec::new(
            TOOL,
            "Propose this cycle's work, and estimate parts nothing has measured. One call; the app admits or refuses each item.",
            input,
            ToolGroup::Meta,
        )
    }
});

/// `PlanAdmit.Item`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The unit's kind.
    pub kind: String,
    /// The part's id.
    pub part: String,
    /// What it works on.
    pub target: String,
    /// Why now.
    pub why: String,
}

/// `PlanAdmit.Estimate`.
#[derive(Debug, Clone, PartialEq)]
pub struct Estimate {
    /// The part's id.
    pub part: String,
    /// 0 to 1.
    pub value: f64,
    /// Why.
    pub why: String,
}

/// `PlanAdmit.Admission`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Admission {
    /// What goes to the allocation.
    pub admitted: Vec<Item>,
    /// What does not, each with why.
    pub refused: Vec<(Item, String)>,
    /// The estimates taken.
    pub estimates: Vec<Estimate>,
    /// And those refused, a part and why.
    pub estimates_refused: Vec<(String, &'static str)>,
}

/// What a proposal is judged against.
#[derive(Debug, Clone, Copy)]
pub struct Bounds<'a> {
    /// The campaign's parts.
    pub parts: &'a [Part],
    /// The ids that resolve: items, cards, boards and matchups.
    pub targets: &'a [String],
    /// What is queued already, a kind and its part.
    pub queued: &'a [(String, String)],
    /// The ratings, by part.
    pub ratings: &'a [(String, Rating)],
}

/// `PlanAdmit.admit(calls, parts, targets, queued, ratings)`: only the first call is read.
#[must_use]
pub fn admit(calls: &[Object], within: &Bounds<'_>) -> Admission {
    let mut out = Admission::default();
    let Some(call) = calls.first() else { return out };
    let word = |o: &Object, key: &str| tool_spec::string(o, key).unwrap_or_default().to_string();
    let trimmed = |o: &Object, key: &str| kotlin::trim(&word(o, key)).to_string();
    let is_part = |id: &str| within.parts.iter().any(|p| p.id == id);
    let mut seen: Vec<(String, String)> = within.queued.to_vec();
    for o in tool_spec::objects(call, "items").into_iter().take(MOST) {
        let i = Item {
            kind: trimmed(o, "kind"),
            part: trimmed(o, "part"),
            target: trimmed(o, "target"),
            why: take(&trimmed(o, "why"), 300),
        };
        let pair = (i.kind.clone(), i.part.clone());
        let why = if NEVER.contains(&i.kind.as_str()) {
            format!("a planner never starts {}: gates, exams and spending are the app's", i.kind)
        } else if !PROPOSABLE.contains(&i.kind.as_str()) {
            format!("{} is not a kind of unit", i.kind)
        } else if !is_part(&i.part) {
            format!("{} is not a part of this campaign", i.part)
        } else if !within.targets.contains(&i.target) {
            format!("{} is not a real item, card, board or matchup", i.target)
        } else if seen.contains(&pair) {
            "it is already queued".to_string()
        } else {
            seen.push(pair);
            out.admitted.push(i);
            continue;
        };
        out.refused.push((i, why));
    }
    for o in tool_spec::objects(call, "ratings") {
        let part = trimmed(o, "part");
        let measured = within.ratings.iter().any(|(id, r)| *id == part && r.kind == MEASURED);
        match tool_spec::double(o, "value").filter(|v| !v.is_nan()) {
            _ if !is_part(&part) => out.estimates_refused.push((part, "not a part")),
            None => out.estimates_refused.push((part, "no value")),
            Some(_) if measured => {
                out.estimates_refused.push((part, "it is measured: an estimate never outweighs a measurement"));
            }
            Some(v) => out.estimates.push(Estimate { part, value: v.clamp(0.0, 1.0), why: take(&word(o, "why"), 300) }),
        }
    }
    out
}

/// `PlanAdmit.planned(a)`: the admitted items as the allocation weighs them.
#[must_use]
pub fn planned(a: &Admission) -> Vec<Planned> {
    let one = |i: &Item| Planned { part: i.part.clone(), unit_kind: i.kind.clone(), target: i.target.clone() };
    a.admitted.iter().map(one).collect()
}

/// `PlanAdmit.SYSTEM`.
pub const SYSTEM: &str = "You plan one cycle of a standing study of a Yu-Gi-Oh! deck. The board below is the app's: each part of the deck and its
field with how well it is known, measured by the app. Propose the work most likely to make the guide teach the owner to
win a regional, with one call of swarm_propose. The app admits or refuses each item; refused items come back next cycle with
why. You may estimate a part only where nothing has measured it. Never propose gates, exams or effects.";
