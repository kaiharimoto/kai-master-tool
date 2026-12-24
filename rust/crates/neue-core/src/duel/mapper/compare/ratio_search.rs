//! `core/duel/mapper/compare/RatioSearch.kt`: one more copy of one engine card for one fewer of another, each swap
//! compared with the deck as it is on the same hands, called by Holm's step-down at 95 % over every swap asked.
//!
//! Parity lane: `mapper-compare`.

use crate::duel::mapper::map_work::Crew;
use std::rc::Rc;

use crate::duel::effects::goldfish::deck::GoldfishDeck;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::search::regret::jcompare;
use crate::duel::search::search_version::round_to_int;
use crate::kotlin;
use crate::shootout::bench::shootout_results;

use super::super::starter_table;
use super::field_hold::FieldHold;
use super::paired::CLOSE;
use super::version_compare::{self, CompareAsk, CompareSetup, Comparison, DeckChange, MapCache};

/// `RatioSearch.MOST`: swaps a search asks by default.
pub const MOST: usize = 12;
/// `RatioSearch.HANDS`: hands each swap is compared on.
pub const HANDS: i32 = 400;
/// `RatioSearch.ALPHA`: the family-wise error over the swaps compared.
pub const ALPHA: f64 = shootout_results::CALL_ALPHA;
/// `RatioSearch.CAP`: the most swaps one search compares.
pub const CAP: usize = 24;

/// `Swap`: one more copy of `add` for one fewer of `cut`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Swap {
    /// `add`.
    pub add: i32,
    /// `cut`.
    pub cut: i32,
}

impl Swap {
    /// `change`.
    #[must_use]
    pub fn change(&self) -> DeckChange {
        DeckChange { out: Some(self.cut), into: Some(self.add), copies: 1 }
    }
}

/// `Refusal`: why an asked swap is not one [`swaps`] would ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Refusal {
    SameCard,
    AddNotEngine,
    CutNotEngine,
    NoneToCut,
    AtLimit,
    AskedTwice,
    PastCap,
}

/// `Refused`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused {
    /// `swap`.
    pub swap: Swap,
    /// `why`.
    pub why: Refusal,
}

/// `Admitted`: the swaps let through, in the order asked, and those refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted {
    /// `swaps`.
    pub swaps: Vec<Swap>,
    /// `refused`.
    pub refused: Vec<Refused>,
}

fn copies_in(main: &[i32], c: i32) -> i32 {
    i32::try_from(main.iter().filter(|x| **x == c).count()).expect("a few")
}

/// `swaps(deck, kit, allowed, most)`: the swaps worth asking, the classic ratio questions first, then by the deck's
/// order.
#[must_use]
pub fn swaps(deck: &GoldfishDeck, kit: &GoldfishKit, allowed: &dyn Fn(i32) -> i32, most: usize) -> Vec<Swap> {
    let main: Vec<i32> = deck.main.iter().map(|c| kit.canonical(*c)).collect();
    let engine = starter_table::engine(&main, kit);
    let adds: Vec<i32> = engine.iter().copied().filter(|c| copies_in(&main, *c) < allowed(*c).min(3)).collect();
    let cuts: Vec<i32> = engine.iter().copied().filter(|c| copies_in(&main, *c) >= 1).collect();
    let mut out: Vec<Swap> = Vec::new();
    for a in &adds {
        for c in cuts.iter().filter(|c| *c != a) {
            out.push(Swap { add: *a, cut: *c });
        }
    }
    let gap = |s: &Swap| copies_in(&main, s.cut) - copies_in(&main, s.add);
    out.sort_by(|x, y| gap(y).cmp(&gap(x)).then(x.add.cmp(&y.add)).then(x.cut.cmp(&y.cut)));
    out.truncate(most);
    out
}

/// `admit(asked, deck, kit, allowed, most)`: the asked swaps [`swaps`] would list, each once, at most `most`.
#[must_use]
pub fn admit(
    asked: &[Swap],
    deck: &GoldfishDeck,
    kit: &GoldfishKit,
    allowed: &dyn Fn(i32) -> i32,
    most: usize,
) -> Admitted {
    let main: Vec<i32> = deck.main.iter().map(|c| kit.canonical(*c)).collect();
    let engine = starter_table::engine(&main, kit);
    let possible = swaps(deck, kit, allowed, usize::MAX);
    let cap = most.min(CAP);
    let mut admitted: Vec<Swap> = Vec::new();
    let mut refused: Vec<Refused> = Vec::new();
    for raw in asked {
        let s = Swap { add: kit.canonical(raw.add), cut: kit.canonical(raw.cut) };
        let why = if s.add == s.cut {
            Some(Refusal::SameCard)
        } else if !engine.contains(&s.add) {
            Some(Refusal::AddNotEngine)
        } else if !engine.contains(&s.cut) {
            Some(Refusal::CutNotEngine)
        } else if copies_in(&main, s.cut) < 1 {
            Some(Refusal::NoneToCut)
        } else if !possible.contains(&s) {
            Some(Refusal::AtLimit)
        } else if admitted.contains(&s) {
            Some(Refusal::AskedTwice)
        } else if admitted.len() >= cap {
            Some(Refusal::PastCap)
        } else {
            None
        };
        match why {
            None => admitted.push(s),
            Some(why) => refused.push(Refused { swap: s, why }),
        }
    }
    Admitted { swaps: admitted, refused }
}

/// `refusedWords(r, name)`.
#[must_use]
pub fn refused_words(r: &Refused, name: &dyn Fn(i32) -> String) -> String {
    let why = match r.why {
        Refusal::SameCard => "a swap adds one card and cuts another".to_string(),
        Refusal::AddNotEngine => format!(
            "{} is not one of the deck's engine cards (in its Main Deck, with a trusted script that starts something): the ratios are between those, and the goldfish cannot value anything else",
            name(r.swap.add)
        ),
        Refusal::CutNotEngine => format!(
            "{} is not an engine card (a hand trap, a Trap, or a card with no trusted script): with no opponent to answer, cutting it would always look like a gain",
            name(r.swap.cut)
        ),
        Refusal::NoneToCut => format!("the Main Deck holds no {} to cut", name(r.swap.cut)),
        Refusal::AtLimit => format!("{} is already at the copies the rules in force allow", name(r.swap.add)),
        Refusal::AskedTwice => "asked twice".to_string(),
        Refusal::PastCap => format!("past the {CAP} swaps one search compares"),
    };
    format!("{}: {why}", swap_words(&r.swap, name))
}

/// `Step`: one swap compared, or why it was not.
#[derive(Debug, Clone)]
pub struct Step {
    /// `swap`.
    pub swap: Swap,
    /// `comparison`.
    pub comparison: Option<Comparison>,
    /// `refused`.
    pub refused: Option<String>,
}

impl Step {
    /// `complete`: whether it ran on every hand it was given.
    #[must_use]
    pub fn complete(&self) -> bool {
        self.comparison.as_ref().is_some_and(|c| {
            !c.stopped && c.guard.as_ref().is_none_or(version_compare::Check::ok) && c.paired.hands() > 0
        })
    }
}

/// `Call`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Call {
    Better,
    Worse,
    Alike,
    Unsure,
    NotRun,
}

/// `Result`: a search.
#[derive(Debug, Clone)]
pub struct Search {
    /// `steps`.
    pub steps: Vec<Step>,
    /// `calls`.
    pub calls: Vec<Call>,
    /// `ask`.
    pub ask: String,
    /// `hands`.
    pub hands: i32,
    /// `first`.
    pub first: bool,
    /// `seed`.
    pub seed: i64,
    /// `held`.
    pub held: Option<FieldHold>,
    /// `stopped`.
    pub stopped: bool,
    /// `asked`.
    pub asked: usize,
}

impl Search {
    /// `better`: the swaps called better, the clearest first.
    #[must_use]
    pub fn better(&self) -> Vec<&Step> {
        let mut out: Vec<&Step> =
            (0..self.steps.len()).filter(|i| self.calls[*i] == Call::Better).map(|i| &self.steps[i]).collect();
        let diff = |s: &Step| s.comparison.as_ref().expect("a comparison").paired.difference();
        out.sort_by(|a, b| jcompare(diff(b), diff(a)));
        out
    }
}

/// `RatioSearch.run`'s settings beyond the deck, the swaps and the ask.
#[derive(Clone)]
pub struct Settings {
    /// `against`.
    pub against: Option<FieldHold>,
    /// `first`.
    pub first: bool,
    /// `seed`.
    pub seed: i64,
    /// `hands`.
    pub hands: i32,
    /// `budget`.
    pub budget: i32,
    /// `stop`.
    pub stop: Rc<dyn Fn() -> bool>,
    /// `workers`: who maps. No answer is another for it.
    pub crew: Crew,
}

/// `run(deck, swaps, ask, kit, cache, …)`: the deck against each swap on the same hands; a swap the guard refuses is
/// said and not run.
#[must_use]
pub fn run(
    deck: &GoldfishDeck,
    swaps: &[Swap],
    ask: &CompareAsk,
    kit: &GoldfishKit,
    cache: &mut MapCache,
    set: &Settings,
) -> Search {
    run_telling(deck, swaps, ask, kit, cache, set, &mut |_, _, _| {})
}

/// [`run`], told each swap as it is done: how many are, of how many.
#[must_use]
pub fn run_telling(
    deck: &GoldfishDeck,
    swaps: &[Swap],
    ask: &CompareAsk,
    kit: &GoldfishKit,
    cache: &mut MapCache,
    set: &Settings,
    done: &mut dyn FnMut(&Step, usize, usize),
) -> Search {
    let base = GoldfishDeck {
        main: deck.main.iter().map(|c| kit.canonical(*c)).collect(),
        extra: deck.extra.iter().map(|c| kit.canonical(*c)).collect(),
        id: deck.id.clone(),
        name: deck.name.clone(),
        ..GoldfishDeck::default()
    };
    let mut steps: Vec<Step> = Vec::new();
    let mut stopped = false;
    for swap in swaps {
        if (set.stop)() {
            stopped = true;
            break;
        }
        let step = match version_compare::apply(&base, &[swap.change()], &|_| false) {
            None => Step {
                swap: *swap,
                comparison: None,
                refused: Some("the deck does not hold a copy to cut".to_string()),
            },
            Some(b) => {
                let setup = CompareSetup {
                    first: set.first,
                    seed: set.seed,
                    batch: set.hands,
                    most: set.hands,
                    budget: set.budget,
                    recheck: 1,
                    sequential: false,
                    crew: set.crew.clone(),
                    against: set.against.clone(),
                    ..CompareSetup::new(base.clone(), b, ask.clone())
                };
                let c = version_compare::run(&setup, kit, cache, &set.stop);
                let refused = c.guard.as_ref().filter(|g| !g.ok()).map(|g| {
                    if g.unwritten.is_empty() {
                        "nothing differs".to_string()
                    } else {
                        "a card in it is not written".to_string()
                    }
                });
                Step { swap: *swap, comparison: Some(c), refused }
            }
        };
        let stop_here = step.comparison.as_ref().is_some_and(|c| c.stopped);
        steps.push(step);
        done(&steps[steps.len() - 1], steps.len(), swaps.len());
        if stop_here {
            stopped = true;
            break;
        }
    }
    let calls = calls(&steps, swaps.len());
    Search {
        steps,
        calls,
        ask: ask.name.clone(),
        hands: set.hands,
        first: set.first,
        seed: set.seed,
        held: set.against.clone(),
        stopped,
        asked: swaps.len(),
    }
}

/// `calls(steps, asked)`: each step's call, Holm's step-down at [`ALPHA`] over the swaps asked.
#[must_use]
pub fn calls(steps: &[Step], asked: usize) -> Vec<Call> {
    let mut p: Vec<f64> = steps
        .iter()
        .map(|s| if s.complete() { s.comparison.as_ref().expect("run").paired.p_value() } else { 1.0 })
        .collect();
    p.extend(std::iter::repeat_n(1.0, asked.saturating_sub(steps.len())));
    let kept = shootout_results::holm(&p, ALPHA);
    steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            if !s.complete() {
                return Call::NotRun;
            }
            let paired = s.comparison.as_ref().expect("run").paired;
            let (lo, hi) = paired.interval();
            if kept[i] && paired.difference() > 0.0 {
                Call::Better
            } else if kept[i] && paired.difference() < 0.0 {
                Call::Worse
            } else if lo >= -CLOSE && hi <= CLOSE {
                Call::Alike
            } else {
                Call::Unsure
            }
        })
        .collect()
}

/// `swapWords(s, name)`: "+1 A, −1 B".
#[must_use]
pub fn swap_words(s: &Swap, name: &dyn Fn(i32) -> String) -> String {
    format!("+1 {}, \u{2212}1 {}", name(s.add), name(s.cut))
}

/// `numbers(step)`: "+3.1 points (0.4 to 5.8) · p 0.004".
#[must_use]
pub fn numbers(step: &Step) -> String {
    let Some(c) = &step.comparison else { return step.refused.clone().unwrap_or_else(|| "not compared".to_string()) };
    let p = &c.paired;
    let (lo, hi) = p.interval();
    format!("{} points ({} to {}) \u{b7} p {}", points(p.difference()), points(lo), points(hi), pv(p.p_value()))
}

/// `heldWords(h, name)`: what the other seat held, in a sentence.
#[must_use]
pub fn held_words(h: Option<&FieldHold>, name: &dyn Fn(i32) -> String) -> String {
    let Some(h) = h else { return "The other seat held nothing: the goldfish alone.".to_string() };
    let mut out = format!("The other seat held one of the field's interruptions on {} of hands", pct(h.chance()));
    if !h.sets.is_empty() {
        out.push_str(&format!(
            " ({})",
            h.sets.iter().map(|s| format!("{} {}", name(s.card), pct(s.chance))).collect::<Vec<_>>().join(", ")
        ));
    }
    out.push('.');
    if !h.unwritten.is_empty() {
        out.push_str(&format!(
            " Not written, so held as nothing: {}.",
            h.unwritten
                .iter()
                .map(|s| format!("{} ({} of hands)", name(s.card), pct(s.chance)))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    out
}

/// `words(r, name)`: the search in words.
#[must_use]
pub fn words(r: &Search, name: &dyn Fn(i32) -> String) -> String {
    let ran = r.steps.iter().filter(|s| s.complete()).count();
    let mut out = format!(
        "{} swap{} of the engine's ratios against the deck as it is, {} hands each going {}, asked {}. ",
        r.steps.len(),
        if r.steps.len() == 1 { "" } else { "s" },
        r.hands,
        if r.first { "first" } else { "second" },
        r.ask
    );
    out.push_str(&held_words(r.held.as_ref(), name));
    out.push_str(&format!(
        " Called by Holm's step-down at 95 % over the {} asked, {ran} compared whole (the rest count as no evidence).",
        r.asked
    ));
    for (i, s) in r.steps.iter().enumerate() {
        out.push_str(&format!("\n- {}: {} \u{2014} {}", swap_words(&s.swap, name), call_words(r.calls[i]), numbers(s)));
    }
    if r.better().is_empty() && ran > 0 {
        out.push_str("\nNo swap is called better: the ratios as they are hold up on these hands.");
    }
    if r.stopped {
        out.push_str("\nStopped before the end: what was compared is kept, and only it is called \u{2014} among every swap asked.");
    }
    out
}

/// `callWords(c)`.
#[must_use]
pub fn call_words(c: Call) -> &'static str {
    match c {
        Call::Better => "better",
        Call::Worse => "worse",
        Call::Alike => "alike",
        Call::Unsure => "not sure",
        Call::NotRun => "not called",
    }
}

fn points(x: f64) -> String {
    let p = f64::from(round_to_int(x * 1000.0)) / 10.0;
    if p > 0.0 {
        format!("+{}", kotlin::double_to_string(p))
    } else if p < 0.0 {
        format!("\u{2212}{}", kotlin::double_to_string(-p))
    } else {
        "0".to_string()
    }
}

fn pct(x: f64) -> String {
    format!("{} %", round_to_int(x * 100.0))
}

fn pv(p: f64) -> String {
    if p < 0.001 {
        "< 0.001".to_string()
    } else {
        kotlin::double_to_string(f64::from(round_to_int(p * 1000.0)) / 1000.0)
    }
}
