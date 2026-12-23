//! `core/duel/mapper/BoardQuery.kt`: choosing from the board library. Filters narrow, weights rank, and the Pareto
//! front shows the boards nothing beats on every weighted trait at once. A query reads the library and never changes
//! it.
//!
//! A preset's weights are a Kotlin map read in the order they were given, and a score is their parts summed in that
//! order, so they are a list of pairs here: the order is part of the double.
//!
//! Parity lane: `mapper-library`.

use crate::duel::search::regret::jcompare;
use crate::kotlin;
use crate::kotlinx_class;

use super::board_library::BoardEntry;
use super::board_read::{BoardTraits, MORE_IS_BETTER, THROUGH};

kotlinx_class! {
    /// `BoardFilter`: a bound on one trait; a trait not measured never passes.
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardFilter {
        /// `head`.
        "head" => pub head: String,
        /// `min`.
        "min" => pub min: Option<f64> = None,
        /// `max`.
        "max" => pub max: Option<f64> = None,
    }
}

impl BoardFilter {
    /// `passes(t)`.
    #[must_use]
    pub fn passes(&self, t: &BoardTraits) -> bool {
        let Some(v) = t.get(&self.head) else { return false };
        self.min.is_none_or(|m| v >= m) && self.max.is_none_or(|m| v <= m)
    }
}

/// `BoardPreset.PERSON`.
pub const PERSON: &str = "person";
/// `BoardPreset.AI`.
pub const AI: &str = "ai";

kotlinx_class! {
    /// `BoardPreset`: what the person wants of a board.
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardPreset {
        /// `id`.
        "id" => pub id: String = String::new(),
        /// `name`.
        "name" => pub name: String = String::new(),
        /// `filters`.
        "filters" => pub filters: Vec<BoardFilter> = Vec::new(),
        /// `weights`, in the order given.
        "weights" => pub weights: Weights = Weights::default(),
        /// `uses`.
        "uses" => pub uses: Vec<i32> = Vec::new(),
        /// `avoids`.
        "avoids" => pub avoids: Vec<i32> = Vec::new(),
        /// `stale`: boards stale since the deck changed are left out unless asked for.
        "stale" => pub stale: bool = false,
        /// `by`.
        "by" => pub by: String = PERSON.to_string(),
        /// `why`.
        "why" => pub why: String = String::new(),
    }
}

/// A preset's weights by trait, in the order given.
pub type Weights = crate::kotlinx::Map<String, f64>;

impl Default for BoardPreset {
    fn default() -> Self {
        crate::kotlinx::constant("{}")
    }
}

impl BoardPreset {
    /// `BoardPreset.DEFAULT`: one for every counted interruption.
    #[must_use]
    pub fn default_preset() -> Self {
        Self {
            id: "default".to_string(),
            name: "Interruptions".to_string(),
            weights: crate::kotlinx::Map(vec![("interruptions".to_string(), 1.0)]),
            ..Self::default()
        }
    }
}

/// `BoardQuery.Ranked`: a board as the query ranked it.
#[derive(Debug, Clone)]
pub struct Ranked {
    /// `entry`.
    pub entry: BoardEntry,
    /// `score`.
    pub score: f64,
    /// `parts`: each weighted trait's part, in the weights' order.
    pub parts: Vec<(String, f64)>,
    /// `front`.
    pub front: bool,
    /// `unmeasured`.
    pub unmeasured: Vec<String>,
}

/// `rank(boards, preset)`: filtered and ranked, best score first, then the cheapest line, then the key.
#[must_use]
pub fn rank(boards: &[BoardEntry], preset: &BoardPreset) -> Vec<Ranked> {
    let pass: Vec<&BoardEntry> = boards.iter().filter(|e| passes(e, preset)).collect();
    let heads = weighted(&preset.weights.0);
    let scale: Vec<f64> = heads
        .iter()
        .map(|(h, _)| {
            let mut most: Option<f64> = None;
            for b in boards {
                let v = b.traits.get(h).unwrap_or(0.0).abs();
                most = Some(most.map_or(v, |m| max_of(m, v)));
            }
            most.filter(|m| *m > 0.0).unwrap_or(1.0)
        })
        .collect();
    let owned: Vec<BoardEntry> = pass.iter().map(|e| (*e).clone()).collect();
    let front = pareto(&owned, &preset.weights.0);
    let mut out: Vec<Ranked> = owned
        .into_iter()
        .map(|e| {
            let mut parts: Vec<(String, f64)> = Vec::new();
            let mut missing: Vec<String> = Vec::new();
            for (i, (h, w)) in heads.iter().enumerate() {
                match e.traits.get(h) {
                    None => missing.push(h.clone()),
                    Some(v) => parts.push((h.clone(), w * v / scale[i])),
                }
            }
            let mut score = 0.0;
            for (_, p) in &parts {
                score += p;
            }
            let on = front.contains(&e.key);
            Ranked { entry: e, score, parts, front: on, unmeasured: missing }
        })
        .collect();
    out.sort_by(|a, b| {
        jcompare(-a.score, -b.score)
            .then(cheapest(&a.entry).cmp(&cheapest(&b.entry)))
            .then(kotlin::compare(&a.entry.key, &b.entry.key))
    });
    out
}

/// Kotlin's `maxOf(a, b)` on doubles.
fn max_of(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_negative() { b } else { a };
    }
    if a >= b { a } else { b }
}

/// `passes(e, preset)`: `e` passes the preset's filters and card rules.
#[must_use]
pub fn passes(e: &BoardEntry, preset: &BoardPreset) -> bool {
    if e.stale && !preset.stale {
        return false;
    }
    if !preset.filters.iter().all(|f| f.passes(&e.traits)) {
        return false;
    }
    let held = cards_of(e);
    if preset.uses.iter().any(|c| !held.contains(c)) {
        return false;
    }
    !preset.avoids.iter().any(|c| held.contains(c))
}

/// `pareto(boards, weights)`: the keys of the boards no other board beats on every weighted trait at once; with no
/// weights, the traits where more is plainly better and every stress key.
#[must_use]
pub fn pareto(boards: &[BoardEntry], weights: &[(String, f64)]) -> Vec<String> {
    let mut dims = weighted(weights);
    if dims.is_empty() {
        dims = plainly_better(boards).into_iter().map(|h| (h, 1.0)).collect();
    }
    let points: Vec<Vec<f64>> = boards
        .iter()
        .map(|e| dims.iter().map(|(h, w)| e.traits.get(h).map_or(f64::NEG_INFINITY, |v| v * sign(*w))).collect())
        .collect();
    pareto::front(&points).into_iter().map(|i| boards[i].key.clone()).collect()
}

/// `kotlin.math.sign`.
fn sign(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { x } else { 1.0_f64.copysign(x) }
}

/// The weights that say something: not zero, and numbers.
fn weighted(weights: &[(String, f64)]) -> Vec<(String, f64)> {
    weights.iter().filter(|(_, w)| *w != 0.0 && w.is_finite()).cloned().collect()
}

/// `plainlyBetter(boards)`: [`MORE_IS_BETTER`] and the stress keys any of `boards` was measured on, sorted.
#[must_use]
pub fn plainly_better(boards: &[BoardEntry]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for b in boards {
        for k in b.traits.through.keys() {
            if !keys.contains(k) {
                keys.push(k.clone());
            }
        }
    }
    keys.sort_by(|a, b| kotlin::compare(a, b));
    let mut out: Vec<String> = MORE_IS_BETTER.iter().map(ToString::to_string).collect();
    out.extend(keys.into_iter().map(|k| format!("{THROUGH}{k}")));
    out
}

/// Every card a board holds or a line to it starts from.
fn cards_of(e: &BoardEntry) -> Vec<i32> {
    let c = &e.cards;
    let mut out: Vec<i32> = Vec::new();
    for v in [&c.monsters, &c.set_monsters, &c.spells, &c.set, &c.hand, &c.gy, &c.banished] {
        out.extend(v.iter().copied());
    }
    for s in &e.starters {
        out.extend(s.iter().copied());
    }
    out
}

fn cheapest(e: &BoardEntry) -> i32 {
    e.lines.iter().map(super::map_line::MapLine::cost).min().unwrap_or(i32::MAX)
}

/// `Pareto`: dominance over points where more is better on every coordinate.
pub mod pareto {
    /// `front(points)`: the indexes no other point dominates, equal points all kept, ascending.
    #[must_use]
    pub fn front(points: &[Vec<f64>]) -> Vec<usize> {
        let mut distinct: Vec<(Vec<u64>, Vec<f64>, Vec<usize>)> = Vec::new();
        for (i, p) in points.iter().enumerate() {
            // `p.toList()` as a map key: boxed doubles are equal by their bits, NaN to NaN and -0.0 apart from 0.0.
            let bits: Vec<u64> = p.iter().map(|x| if x.is_nan() { f64::NAN.to_bits() } else { x.to_bits() }).collect();
            match distinct.iter_mut().find(|(b, _, _)| *b == bits) {
                Some(d) => d.2.push(i),
                None => distinct.push((bits, p.clone(), vec![i])),
            }
        }
        let mut out: Vec<usize> = Vec::new();
        for (v, (_, p, members)) in distinct.iter().enumerate() {
            if !distinct.iter().enumerate().any(|(w, (_, q, _))| w != v && dominates(q, p)) {
                out.extend(members.iter().copied());
            }
        }
        out.sort_unstable();
        out
    }

    /// `dominates(q, p)`: at least as much everywhere, more somewhere.
    #[must_use]
    pub fn dominates(q: &[f64], p: &[f64]) -> bool {
        let mut more = false;
        for k in 0..p.len() {
            if q[k] < p[k] {
                return false;
            }
            if q[k] > p[k] {
                more = true;
            }
        }
        more
    }
}
