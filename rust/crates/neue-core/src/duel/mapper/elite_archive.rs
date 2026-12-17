//! `core/duel/mapper/EliteArchive.kt`: the library seen as a MAP-Elites archive, for every cell of a grid of counted
//! traits the cheapest board found there, and the empty cells next to a filled one to look in next.
//!
//! Kotlin keeps the elites in a `HashMap` that the app only looks up and counts; `filled` is read by its tests alone.
//! Here they are kept in the cells' order.
//!
//! Parity lane: `mapper-library`.

use std::collections::BTreeMap;

use crate::kotlin;

use super::board_library::{BoardEntry, BoardLibrary};
use super::board_query::pareto;
use super::board_read::{BoardTraits, MORE_IS_BETTER};

/// `EliteAxis`: a trait cut into bins 0 to `cap`, the last "cap or more".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EliteAxis {
    /// `head`.
    pub head: String,
    /// `cap`.
    pub cap: i32,
}

impl EliteAxis {
    /// `bin(t)`: its bin, none when the trait was not measured.
    #[must_use]
    pub fn bin(&self, t: &BoardTraits) -> Option<i32> {
        t.get(&self.head).map(|v| crate::layout::double_to_int(v).clamp(0, self.cap))
    }
}

/// `EliteArchive.Cell`: one bin an axis.
pub type Cell = Vec<i32>;

/// `EliteArchive.PARTS`: traits counted out of another, part to whole.
pub const PARTS: [(&str, &str); 2] = [("negates", "interruptions"), ("removal", "interruptions")];

/// `EliteArchive.DEFAULT_AXES`: interruptions, negates, bodies and cards kept.
#[must_use]
pub fn default_axes() -> Vec<EliteAxis> {
    [("interruptions", 5), ("negates", 3), ("bodies", 5), ("hand", 3)]
        .into_iter()
        .map(|(h, c)| EliteAxis { head: h.to_string(), cap: c })
        .collect()
}

/// `EliteArchive(axes)`.
#[derive(Debug, Clone)]
pub struct EliteArchive {
    /// `axes`.
    pub axes: Vec<EliteAxis>,
    elites: BTreeMap<Cell, BoardEntry>,
}

impl EliteArchive {
    /// `EliteArchive(axes)`, empty.
    #[must_use]
    pub fn new(axes: Vec<EliteAxis>) -> Self {
        Self { axes, elites: BTreeMap::new() }
    }

    /// `EliteArchive.of(library, axes)`: the library's live boards offered in turn.
    #[must_use]
    pub fn of(library: &BoardLibrary, axes: Vec<EliteAxis>) -> Self {
        let mut a = Self::new(axes);
        for e in library.live() {
            a.offer(e);
        }
        a
    }

    /// `filled`: every cell's elite, in the cells' order.
    #[must_use]
    pub fn filled(&self) -> Vec<(&Cell, &BoardEntry)> {
        self.elites.iter().collect()
    }

    /// `size`: the cells a board could fill.
    #[must_use]
    pub fn size(&self) -> i32 {
        fn walk(a: &EliteArchive, bins: &mut Vec<i32>, n: &mut i32) {
            if bins.len() == a.axes.len() {
                if a.possible(bins) {
                    *n += 1;
                }
                return;
            }
            for b in 0..=a.axes[bins.len()].cap {
                bins.push(b);
                walk(a, bins, n);
                bins.pop();
            }
        }
        let mut n = 0;
        walk(self, &mut Vec::new(), &mut n);
        n
    }

    /// `coverage`: the share of the cells a board could fill that hold one.
    #[must_use]
    pub fn coverage(&self) -> f64 {
        let size = self.size();
        if size == 0 {
            0.0
        } else {
            f64::from(i32::try_from(self.elites.len()).expect("a few cells")) / f64::from(size)
        }
    }

    /// `possible(c)`: a part never outnumbers its whole, unless the whole is in its last bin.
    #[must_use]
    pub fn possible(&self, c: &[i32]) -> bool {
        PARTS.iter().all(|(part, whole)| {
            let p = self.axes.iter().position(|a| a.head == *part);
            let w = self.axes.iter().position(|a| a.head == *whole);
            match (p, w) {
                (Some(p), Some(w)) => c[w] >= self.axes[w].cap || c[p] <= c[w],
                _ => true,
            }
        })
    }

    /// `cellOf(e)`: `e`'s cell, none when an axis's trait was not measured.
    #[must_use]
    pub fn cell_of(&self, e: &BoardEntry) -> Option<Cell> {
        self.axes.iter().map(|a| a.bin(&e.traits)).collect()
    }

    /// `offer(e)`: `e` takes its cell when it is empty, when it beats the elite, or when neither beats the other and
    /// `e` is cheaper; whether it did.
    pub fn offer(&mut self, e: &BoardEntry) -> bool {
        if e.stale {
            return false;
        }
        let Some(c) = self.cell_of(e) else { return false };
        if let Some(old) = self.elites.get(&c) {
            let better = pareto::dominates(&plain(e), &plain(old));
            let worse = pareto::dominates(&plain(old), &plain(e));
            if worse || (!better && compare(old, e).is_le()) {
                return false;
            }
        }
        self.elites.insert(c, e.clone());
        true
    }

    /// `frontier()`: the empty cells next to a filled one, the cheapest neighbour's first, each with its starters.
    #[must_use]
    pub fn frontier(&self) -> Vec<(Cell, Vec<Vec<i32>>)> {
        let mut by: Vec<(&Cell, &BoardEntry)> = self.elites.iter().collect();
        by.sort_by(|a, b| compare(a.1, b.1));
        let mut out: Vec<(Cell, &BoardEntry)> = Vec::new();
        for (cell, e) in by {
            for i in 0..self.axes.len() {
                for step in [-1, 1] {
                    let b = cell[i] + step;
                    if b < 0 || b > self.axes[i].cap {
                        continue;
                    }
                    let mut next = cell.clone();
                    next[i] = b;
                    if !self.elites.contains_key(&next) && !out.iter().any(|(c, _)| *c == next) && self.possible(&next)
                    {
                        out.push((next, e));
                    }
                }
            }
        }
        out.into_iter().map(|(c, e)| (c, e.starters.clone())).collect()
    }
}

fn plain(e: &BoardEntry) -> Vec<f64> {
    MORE_IS_BETTER.iter().map(|h| e.traits.get(h).unwrap_or(f64::NEG_INFINITY)).collect()
}

/// Cheaper first: fewer starting cards, then fewer moves, then the key.
fn compare(a: &BoardEntry, b: &BoardEntry) -> std::cmp::Ordering {
    let cost = |e: &BoardEntry| e.lines.iter().map(super::map_line::MapLine::cost).min().unwrap_or(i32::MAX);
    cost(a).cmp(&cost(b)).then_with(|| kotlin::compare(&a.key, &b.key))
}
