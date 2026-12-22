//! `core/ai/report/book/EngineLayout.kt`: how the engine's cards find each other, as rows: each card after those that lead
//! to it, ordered so arrows cross as little as they can, and the cards every route passes through.
//!
//! Parity lane: `guide-ink`.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::ai::report::reader_guide::{self, Edge};
use crate::kotlin;
use crate::kotlinx::Failure;
use crate::layout::float;

/// `EngineLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineLayout {
    /// The rows, top to bottom, each left to right.
    pub rows: Vec<Vec<String>>,
    /// The edges drawn.
    pub edges: Vec<Edge>,
    /// The cards on the most routes, in the cards' own order.
    pub hubs: Vec<String>,
}

/// An arrow, by its cards' places.
type Arrow = (usize, usize);

/// The routes followed from each card, an arrow back onto the route in hand left out.
fn walk(n: usize, arrows: &[Arrow], route: &mut Vec<usize>, seen: &mut Vec<usize>, forward: &mut Vec<Arrow>) {
    route.push(n);
    for &(_, m) in arrows.iter().filter(|(from, _)| *from == n) {
        if route.contains(&m) {
            continue;
        }
        if !forward.contains(&(n, m)) {
            forward.push((n, m));
        }
        if !seen.contains(&m) {
            seen.push(m);
            walk(m, arrows, route, seen, forward);
        }
    }
    route.retain(|x| *x != n);
}

/// Whether some arrows lead round in a loop: with every card nothing leads to taken away, again and again, some are left.
fn endless(arrows: &[Arrow]) -> bool {
    let mut left = arrows.to_vec();
    loop {
        let next: Vec<Arrow> = left.iter().copied().filter(|(from, _)| left.iter().any(|(_, to)| to == from)).collect();
        if next.len() == left.len() {
            return !left.is_empty();
        }
        left = next;
    }
}

/// The longest route to a card.
fn depth(n: usize, arrows: &[Arrow], layer: &mut BTreeMap<usize, usize>) -> usize {
    if let Some(d) = layer.get(&n) {
        return *d;
    }
    let before = arrows.iter().filter(|(_, to)| *to == n).map(|(from, _)| depth(*from, arrows, layer) + 1).max();
    let d = before.unwrap_or(0);
    layer.insert(n, d);
    d
}

/// Routes into a card, or out of it.
fn routes(n: usize, arrows: &[Arrow], out: bool, held: &mut BTreeMap<usize, f64>) -> f64 {
    if let Some(r) = held.get(&n) {
        return *r;
    }
    let next: Vec<usize> = arrows
        .iter()
        .filter_map(|(from, to)| match (out, *from == n, *to == n) {
            (true, true, _) => Some(*to),
            (false, _, true) => Some(*from),
            _ => None,
        })
        .collect();
    let r = if next.is_empty() { 1.0 } else { next.iter().fold(0.0, |sum, m| sum + routes(*m, arrows, out, held)) };
    held.insert(n, r);
    r
}

fn mean(places: &[usize]) -> f64 {
    let whole = |n: usize| f64::from(u32::try_from(n).unwrap_or(u32::MAX));
    places.iter().fold(0.0, |sum, p| sum + whole(*p)) / whole(places.len())
}

/// A row put in the order of where its cards' neighbours sit.
fn order(row: &mut Vec<usize>, neighbours: &[usize], arrows: &[Arrow], down: bool) {
    let mut keyed: Vec<(f64, usize)> = row
        .iter()
        .enumerate()
        .map(|(at, n)| {
            let places: Vec<usize> = arrows
                .iter()
                .filter_map(|(from, to)| match (down, *to == *n, *from == *n) {
                    (true, true, _) => Some(from),
                    (false, _, true) => Some(to),
                    _ => None,
                })
                .filter_map(|m| neighbours.iter().position(|x| x == m))
                .collect();
            let alone = if down { f64::MAX } else { f64::from(float(i32::try_from(at).unwrap_or(0))) };
            (if places.is_empty() { alone } else { mean(&places) }, *n)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
    *row = keyed.into_iter().map(|(_, n)| n).collect();
}

impl EngineLayout {
    /// `rowOf(card)`: -1 for a card on no row.
    #[must_use]
    pub fn row_of(&self, card: &str) -> i32 {
        let at = self.rows.iter().position(|r| r.iter().any(|c| c == card));
        at.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1)
    }

    /// `EngineLayout.of(edges)`.
    ///
    /// # Errors
    ///
    /// A loop of cards that no starting card leads to, beside one that does: walked from each of its cards, it closes, and
    /// Kotlin counts its routes until its stack runs out.
    pub fn of(edges: &[Edge]) -> Result<Self, Failure> {
        let mut clean: Vec<Edge> = Vec::new();
        for e in edges {
            let said = !kotlin::is_blank(&e.from) && !kotlin::is_blank(&e.to) && e.from != e.to;
            if said && !clean.iter().any(|c| c.from == e.from && c.to == e.to) {
                clean.push(e.clone());
            }
        }
        let names = clean.iter().map(|e| &e.from).chain(clean.iter().map(|e| &e.to));
        let nodes = reader_guide::distinct(names.cloned().collect());
        let place = |name: &String| nodes.iter().position(|n| n == name).unwrap_or(0);
        let arrows: Vec<Arrow> = clean.iter().map(|e| (place(&e.from), place(&e.to))).collect();
        let all = 0..nodes.len();

        let mut sources: Vec<usize> = all.clone().filter(|n| !arrows.iter().any(|(_, to)| to == n)).collect();
        if sources.is_empty() {
            sources = all.clone().take(1).collect();
        }
        let (mut seen, mut forward): (Vec<usize>, Vec<Arrow>) = (Vec::new(), Vec::new());
        for n in sources {
            if !seen.contains(&n) {
                seen.push(n);
                walk(n, &arrows, &mut Vec::new(), &mut seen, &mut forward);
            }
        }
        // Kotlin lists what no source reached before it walks any of them, so each is walked, seen since or not.
        for n in all.clone().filter(|n| !seen.contains(n)).collect::<Vec<_>>() {
            seen.push(n);
            walk(n, &arrows, &mut Vec::new(), &mut seen, &mut forward);
        }
        if endless(&forward) {
            return Err(Failure::new("a loop of cards no starting card reaches"));
        }

        let mut layer = BTreeMap::new();
        let count = all.clone().map(|n| depth(n, &forward, &mut layer)).max().unwrap_or(0) + 1;
        let mut rows: Vec<Vec<usize>> =
            (0..count).map(|r| all.clone().filter(|n| layer.get(n) == Some(&r)).collect()).collect();
        for down in [true, false, true] {
            if down {
                for r in 1..rows.len() {
                    let above = rows[r - 1].clone();
                    order(&mut rows[r], &above, &forward, true);
                }
            } else {
                for r in (0..rows.len().saturating_sub(1)).rev() {
                    let below = rows[r + 1].clone();
                    order(&mut rows[r], &below, &forward, false);
                }
            }
        }

        let (mut into, mut out) = (BTreeMap::new(), BTreeMap::new());
        let through: Vec<(usize, f64)> = all
            .filter(|n| forward.iter().any(|(_, to)| to == n) && forward.iter().any(|(from, _)| from == n))
            .map(|n| (n, routes(n, &forward, false, &mut into) * routes(n, &forward, true, &mut out)))
            .collect();
        let most = through.iter().fold(0.0, |m: f64, (_, r)| m.max(*r));
        #[allow(clippy::float_cmp)] // Kotlin's own comparison, of counts.
        let hubs = through.iter().filter(|(_, r)| most >= 2.0 && *r == most).map(|(n, _)| nodes[*n].clone()).collect();
        let rows = rows.into_iter().map(|r| r.into_iter().map(|n| nodes[n].clone()).collect()).collect();
        Ok(Self { rows, edges: clean, hubs })
    }
}

#[cfg(test)]
mod tests {
    use super::EngineLayout;
    use crate::ai::report::reader_guide::Edge;

    fn layout(web: &str) -> Result<EngineLayout, crate::kotlinx::Failure> {
        let edge = |e: &str| {
            let (from, to) = e.split_once('>').unwrap_or_default();
            Edge { from: from.to_string(), to: to.to_string(), verb: String::new() }
        };
        EngineLayout::of(&web.split(' ').map(edge).collect::<Vec<_>>())
    }

    /// No lane can ask this: Kotlin's answer is a `StackOverflowError`.
    #[test]
    fn a_loop_no_starting_card_reaches_is_refused() {
        assert!(layout("a>b b>c c>a x>y").is_err());
        assert!(layout("x>a a>b b>c c>a").is_ok());
        assert!(layout("a>b b>a").is_ok());
    }
}
