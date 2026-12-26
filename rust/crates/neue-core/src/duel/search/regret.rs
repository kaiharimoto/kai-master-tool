//! `core/duel/search/Regret.kt`: a decision by search across worlds. Every way on the deciding seat has, valued in
//! each world by the turn's search with the other seat answering from what that world dealt it, and the way with the
//! least expected regret over the worlds' weights. Ties go to the first way met, or with a canonical version to the
//! least key.
//!
//! The sums are plain arithmetic in Kotlin's order, and Kotlin's `maxOf` and `minOf` of doubles are `Math.max` and
//! `Math.min` ([`jmax`], [`jmin`]), so every regret and mean is the same double here.
//!
//! Parity lanes: `search-worlds`, `search-ladder`.

use std::rc::Rc;

use crate::duel::effects::fx_engine::FxMove;
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::mapper::map_search::{self, MovePrior};

use super::seen::Seen;
use super::turn_search::{Root, Settings, TurnOption, TurnSearch};
use super::turn_value::TurnValue;
use super::worlds::{self, Prior, World};

/// `Regret.Weighed`: a way on, weighed.
#[derive(Debug, Clone)]
pub struct Weighed {
    /// `root`.
    pub root: Root,
    /// `regret`: expected.
    pub regret: f64,
    /// `mean`: its mean value for the turn player.
    pub mean: f64,
    /// `worlds`: how many worlds valued it.
    pub worlds: i32,
    /// `values`: its value in each world that valued it, with the world's weight.
    pub values: Vec<(f64, f64)>,
}

/// `Regret.Decision`: what a decision came to.
#[derive(Debug, Clone)]
pub struct Decision {
    /// `choice`: none when nothing could be valued.
    pub choice: Option<Weighed>,
    /// `all`.
    pub all: Vec<Weighed>,
    /// `worlds`.
    pub worlds: Vec<World>,
    /// `lines`: the line the choice was valued by, by world.
    pub lines: Vec<(i32, TurnOption)>,
    /// `complete`.
    pub complete: bool,
    /// `moves`: the engine moves spent.
    pub moves: i32,
}

/// What `decide` is asked with beyond the seat's view.
#[derive(Clone)]
pub struct Ask {
    /// `k`: the worlds dealt.
    pub k: i32,
    /// `budget`: engine moves, shared across the worlds.
    pub budget: i32,
    /// `value`.
    pub value: TurnValue,
    /// `cancelled`.
    pub cancelled: Rc<dyn Fn() -> bool>,
    /// `chance`: the other seat's answers are chance when the deciding seat is the turn player.
    pub chance: bool,
    /// `hold`.
    pub hold: f64,
    /// `order`: the deciding seat's own moves' order on its own turn.
    pub order: Rc<dyn MovePrior>,
    /// `canonical`: ties broken by a canonical key.
    pub canonical: bool,
    /// `bare`: ending the turn with nothing Set is weighed too (B174), for a review of somebody who did.
    pub bare: bool,
}

impl Ask {
    /// `decide(…)`'s defaults for `k` worlds and `budget` moves.
    #[must_use]
    pub fn new(k: i32, budget: i32) -> Self {
        Self {
            k,
            budget,
            value: TurnValue::default(),
            cancelled: Rc::new(|| false),
            chance: false,
            hold: worlds::HOLD_BACK,
            order: map_search::none(),
            canonical: false,
            bare: false,
        }
    }
}

/// A way's sums over the worlds that valued it.
struct Sum {
    root: Root,
    regret: f64,
    weight: f64,
    mean: f64,
    count: i32,
    values: Vec<(f64, f64)>,
}

/// Kotlin's `maxOf(a, b)` of doubles: `Math.max`.
#[must_use]
pub(crate) fn jmax(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        return a;
    }
    if a == 0.0 && b == 0.0 && a.is_sign_negative() {
        return b;
    }
    if a >= b { a } else { b }
}

/// Kotlin's `minOf(a, b)` of doubles: `Math.min`.
#[must_use]
pub(crate) fn jmin(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        return a;
    }
    if a == 0.0 && b == 0.0 && b.is_sign_negative() {
        return b;
    }
    if a <= b { a } else { b }
}

/// Kotlin's `Double.compareTo`, as a generic `minBy` or `compareBy` compares doubles: -0.0 before 0.0, NaN after
/// everything and equal to itself.
#[must_use]
pub(crate) fn jcompare(a: f64, b: f64) -> std::cmp::Ordering {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => std::cmp::Ordering::Equal,
        (true, false) => std::cmp::Ordering::Greater,
        (false, true) => std::cmp::Ordering::Less,
        (false, false) => a.total_cmp(&b),
    }
}

/// `Regret.decide(seen, prior, kit, …)`: the decision for the seat that `seen` its view.
#[must_use]
pub fn decide(seen: &Seen, prior: &Prior, kit: &GoldfishKit, ask: &Ask) -> Decision {
    let worlds = worlds::deal(seen, prior, ask.k, kit, ask.hold);
    let turn = seen.view().active;
    let decider = seen.seat;
    let tried = if decider == turn { ask.order.clone() } else { map_search::none() };
    let share = (ask.budget / ask.k.max(1)).max(1);
    let mut moves = 0_i32;
    let mut complete = true;
    let mut per: Vec<(usize, Vec<TurnOption>)> = Vec::new();
    for (i, w) in worlds.iter().enumerate() {
        if (ask.cancelled)() {
            complete = false;
            break;
        }
        let t = FxTable {
            state: w.game.state.clone(),
            fx: Rc::new(seen.fx.clone()),
            book: kit.book.clone(),
            facts: kit.facts.clone(),
            seed: seen.seed,
        }
        .current();
        let answering = if ask.chance && decider == turn { Some(ask.hold) } else { None };
        let mut search = TurnSearch::new(
            kit,
            Settings {
                value: ask.value,
                budget: share,
                cancelled: ask.cancelled.clone(),
                answers: true,
                soft: true,
                hold: answering,
                prior: tried.clone(),
                bare: ask.bare,
                ..Settings::default()
            },
        );
        let opts = search.options(&t, turn, decider, &[]);
        per.push((i, opts));
        moves = moves.wrapping_add(search.spent_moves());
        if !search.complete() {
            complete = false;
        }
    }
    let mine = decider == turn;
    // Sums by way, in the order the ways are first met.
    let mut sums: Vec<Sum> = Vec::new();
    for (i, opts) in &per {
        if opts.is_empty() {
            continue;
        }
        let w = &worlds[*i];
        let mut values = opts.iter().map(|o| o.value);
        let first = values.next().expect("not empty");
        let best = values.fold(first, |a, v| if mine { jmax(a, v) } else { jmin(a, v) });
        for o in opts {
            let r = if mine { best - o.value } else { o.value - best };
            let at = if let Some(at) = sums.iter().position(|s| s.root == o.root) {
                at
            } else {
                sums.push(Sum {
                    root: o.root.clone(),
                    regret: 0.0,
                    weight: 0.0,
                    mean: 0.0,
                    count: 0,
                    values: Vec::new(),
                });
                sums.len() - 1
            };
            let s = &mut sums[at];
            s.regret += w.weight * r;
            s.weight += w.weight;
            s.mean += w.weight * o.value;
            s.count += 1;
            s.values.push((w.weight, o.value));
        }
    }
    let searched = i32::try_from(per.iter().filter(|(_, o)| !o.is_empty()).count()).expect("a few worlds");
    let all: Vec<Weighed> = sums
        .into_iter()
        .map(|s| {
            let wsum = if s.weight > 0.0 { s.weight } else { 1.0 };
            Weighed { root: s.root, regret: s.regret / wsum, mean: s.mean / wsum, worlds: s.count, values: s.values }
        })
        .collect();
    let choice = choose(&all, searched, ask.canonical);
    let lines = choice
        .as_ref()
        .map(|c| {
            per.iter()
                .filter_map(|(i, opts)| opts.iter().find(|o| o.root == c.root).map(|o| (worlds[*i].k, o.clone())))
                .collect()
        })
        .unwrap_or_default();
    Decision { choice, all, worlds, lines, complete, moves }
}

/// `Regret.choose(all, searched, canonical)`: the least regret of the ways valued in at least half the worlds
/// searched; ties to the first met, or with `canonical` to the least [`key`].
#[must_use]
pub fn choose(all: &[Weighed], searched: i32, canonical: bool) -> Option<Weighed> {
    let mut out: Option<&Weighed> = None;
    for w in all.iter().filter(|w| w.worlds * 2 >= searched) {
        let better = match out {
            None => true,
            Some(o) if canonical => {
                jcompare(w.regret, o.regret).then_with(|| crate::kotlin::compare(&key(&w.root), &key(&o.root))).is_lt()
            }
            Some(o) => jcompare(w.regret, o.regret).is_lt(),
        };
        if better {
            out = Some(w);
        }
    }
    out.cloned()
}

fn pad(n: i32) -> String {
    let text = n.to_string();
    let width = text.chars().count();
    if width >= 6 { text } else { "0".repeat(6 - width) + &text }
}

/// `Regret.key(root)`: a way as a key that is the same whatever order it was met in.
#[must_use]
pub fn key(r: &Root) -> String {
    match r {
        Root::Move(m) => match m {
            FxMove::Activate { uid, effect } => format!("1a:{}:{effect}", pad(*uid)),
            FxMove::NormalSummon { uid, set } => format!("1n:{}:{set}", pad(*uid)),
            FxMove::Procedure { uid, proc } => format!("1p:{}:{proc}", pad(*uid)),
            FxMove::Phase(to) => format!("1f:{}", to.serial_name()),
            FxMove::Pass => "1x".to_string(),
            FxMove::Resolve => "1r".to_string(),
        },
        Root::Attack { attacker, target } => {
            format!("2:{}:{}", pad(*attacker), target.map_or_else(|| "direct".to_string(), pad))
        }
        Root::Battle => "3".to_string(),
        Root::End(sets) => {
            let mut sorted = sets.clone();
            sorted.sort_unstable();
            format!("4:{}", sorted.iter().map(|u| pad(*u)).collect::<Vec<_>>().join(","))
        }
        Root::LetGo => "5".to_string(),
    }
}
