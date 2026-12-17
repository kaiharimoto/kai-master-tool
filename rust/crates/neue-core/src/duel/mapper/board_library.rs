//! `core/duel/mapper/BoardLibrary.kt`: every distinct end board any run has found for a deck, with what it measures
//! and the lines that reach it. Runs only add to it; the person's filters and weights choose from it.
//!
//! Its file (`encode`, `decode`) is the Mapper's store, which is R7's with the page, and so is `revalidated`, which plays
//! every line again through `MapReplay`. Kotlin keys its boards in a `LinkedHashMap` that is always read back sorted by
//! key, so the order it was filled in is never seen.
//!
//! Parity lanes: `mapper-run`, `mapper-library`.

use std::collections::{BTreeMap, HashMap};

use crate::kotlin;

use super::board_query::pareto;
use super::board_read::{self, BoardCards, BoardTraits, MORE_IS_BETTER};
use super::map_deal::MapDeal;
use super::map_line::MapLine;
use super::map_work::MapEnd;

/// `BoardLibrary.LINES`: lines kept a board.
pub const LINES: usize = 3;

/// `BoardEntry`: one board of the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardEntry {
    /// `key`.
    pub key: String,
    /// `cards`.
    pub cards: BoardCards,
    /// `traits`.
    pub traits: BoardTraits,
    /// `lines`: the cheapest found to it, cheapest first.
    pub lines: Vec<MapLine>,
    /// `starters`: every starting hand found to reach it, smallest first.
    pub starters: Vec<Vec<i32>>,
    /// `found`.
    pub found: i64,
    /// `run`.
    pub run: i32,
    /// `stale`: the deck changed and no run since has reached it again.
    pub stale: bool,
}

/// `BoardLibrary`: a deck's library, with the deck's and the scripts' prints when last run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardLibrary {
    /// `version`.
    pub version: i32,
    /// `deckId`.
    pub deck_id: String,
    /// `deck`.
    pub deck: String,
    /// `library`.
    pub library: String,
    /// `first`.
    pub first: bool,
    /// `boards`.
    pub boards: Vec<BoardEntry>,
    /// `runs`.
    pub runs: i32,
    /// `keys`: the key version its boards are keyed by.
    pub keys: i32,
}

impl Default for BoardLibrary {
    fn default() -> Self {
        Self {
            version: 1,
            deck_id: String::new(),
            deck: String::new(),
            library: String::new(),
            first: true,
            boards: Vec::new(),
            runs: 0,
            keys: board_read::VERSION,
        }
    }
}

/// A `LinkedHashMap` of boards by key: in the order first put, a later put in place.
struct ByKey(Vec<BoardEntry>, HashMap<String, usize>);

impl ByKey {
    fn of(boards: &[BoardEntry]) -> Self {
        let mut out = Self(Vec::new(), HashMap::new());
        for b in boards {
            out.put(b.clone());
        }
        out
    }

    fn get(&self, key: &str) -> Option<&BoardEntry> {
        self.1.get(key).map(|i| &self.0[*i])
    }

    fn put(&mut self, e: BoardEntry) {
        if let Some(i) = self.1.get(&e.key) {
            self.0[*i] = e;
        } else {
            self.1.insert(e.key.clone(), self.0.len());
            self.0.push(e);
        }
    }

    fn sorted(self) -> Vec<BoardEntry> {
        let mut out = self.0;
        out.sort_by(|a, b| kotlin::compare(&a.key, &b.key));
        out
    }
}

fn line_order(a: &MapLine, b: &MapLine) -> std::cmp::Ordering {
    a.cost().cmp(&b.cost()).then_with(|| kotlin::compare(&a.text(), &b.text()))
}

fn starter_order(a: &Vec<i32>, b: &Vec<i32>) -> std::cmp::Ordering {
    let text = |v: &Vec<i32>| v.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    a.len().cmp(&b.len()).then_with(|| kotlin::compare(&text(a), &text(b)))
}

/// `distinct()`: each once, in the order first met.
fn distinct<T: PartialEq + Clone>(list: Vec<T>) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for x in list {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

fn kept_lines(lines: Vec<MapLine>) -> Vec<MapLine> {
    let mut out = distinct(lines);
    out.sort_by(line_order);
    out.truncate(LINES);
    out
}

fn kept_starters(starters: Vec<Vec<i32>>) -> Vec<Vec<i32>> {
    let mut out = distinct(starters);
    out.sort_by(starter_order);
    out
}

/// `a + b` on maps: `b`'s values win.
fn plus(a: &BTreeMap<String, i32>, b: &BTreeMap<String, i32>) -> BTreeMap<String, i32> {
    let mut out = a.clone();
    out.extend(b.iter().map(|(k, v)| (k.clone(), *v)));
    out
}

impl BoardLibrary {
    /// `byKey[key]`: the board with `key`; of two with one key, the last.
    #[must_use]
    pub fn by_key(&self, key: &str) -> Option<&BoardEntry> {
        self.boards.iter().rev().find(|b| b.key == key)
    }

    /// `live`: the boards still reachable.
    #[must_use]
    pub fn live(&self) -> Vec<&BoardEntry> {
        self.boards.iter().filter(|b| !b.stale).collect()
    }

    /// `add(deal, ends, run, at)`: a new board joins; a known one gains the line if it is cheaper and the starter if
    /// it is new, and is no longer stale. Boards come out in key order.
    ///
    /// # Errors
    ///
    /// A deal on the other side of the turn, where Kotlin's `require` throws.
    pub fn add(&self, deal: &MapDeal, ends: &[MapEnd], run: i32, at: i64) -> Result<Self, String> {
        if deal.first != self.first {
            let side = |f: bool| if f { "first" } else { "second" };
            return Err(format!("a deal going {} added to the library going {}", side(deal.first), side(self.first)));
        }
        let mut out = ByKey::of(&self.boards);
        for e in ends {
            let line = MapLine { deck: self.deck.clone(), ..e.line.clone() };
            let mut starter = deal.hand.clone();
            starter.sort_unstable();
            let next = match out.get(&e.key) {
                None => BoardEntry {
                    key: e.key.clone(),
                    cards: e.cards.clone(),
                    traits: e.traits.clone(),
                    lines: vec![line],
                    starters: vec![starter],
                    found: at,
                    run,
                    stale: false,
                },
                Some(old) => {
                    let mut lines: Vec<MapLine> = old.lines.iter().filter(|l| l.deck == self.deck).cloned().collect();
                    lines.push(line);
                    let mut starters = old.starters.clone();
                    starters.push(starter);
                    BoardEntry {
                        traits: BoardTraits {
                            through: plus(&old.traits.through, &e.traits.through),
                            ..e.traits.clone()
                        },
                        lines: kept_lines(lines),
                        starters: kept_starters(starters),
                        stale: false,
                        ..old.clone()
                    }
                }
            };
            out.put(next);
        }
        Ok(Self { boards: out.sorted(), runs: self.runs.max(run), ..self.clone() })
    }

    /// `admits(ends, againstLibrary)`: the ends of one map the library takes: every board it holds already, and each
    /// new board no other board of its field beats, among the library's live boards and the map's own.
    #[must_use]
    pub fn admits(&self, ends: &[MapEnd], against_library: bool) -> Vec<MapEnd> {
        let known = |k: &str| self.boards.iter().any(|b| b.key == k);
        let mut fronts: Vec<(BoardCards, Vec<Vec<f64>>)> = Vec::new();
        let front_of = |fronts: &mut Vec<(BoardCards, Vec<Vec<f64>>)>, f: &BoardCards| -> usize {
            if let Some(i) = fronts.iter().position(|(c, _)| c == f) {
                return i;
            }
            fronts.push((f.clone(), Vec::new()));
            fronts.len() - 1
        };
        if against_library {
            for e in self.live() {
                let i = front_of(&mut fronts, &field(&e.cards));
                fronts[i].1.push(judged(&e.cards, &e.traits));
            }
        }
        let mut fresh: Vec<&MapEnd> = Vec::new();
        for e in ends {
            if !known(&e.key) && !fresh.iter().any(|f| f.key == e.key) {
                fresh.push(e);
            }
        }
        fresh.sort_by(|a, b| line_order(&a.line, &b.line));
        let vectors: Vec<Vec<f64>> = fresh.iter().map(|e| judged(&e.cards, &e.traits)).collect();
        let fields: Vec<BoardCards> = fresh.iter().map(|e| field(&e.cards)).collect();
        let mut out: Vec<MapEnd> = ends.iter().filter(|e| known(&e.key)).cloned().collect();
        for (i, e) in fresh.iter().enumerate() {
            let v = &vectors[i];
            let beaten =
                (0..fresh.len()).any(|o| o != i && fields[o] == fields[i] && pareto::dominates(&vectors[o], v));
            if beaten {
                continue;
            }
            let f = front_of(&mut fronts, &fields[i]);
            if fronts[f].1.iter().any(|w| same_doubles(w, v) || pareto::dominates(w, v)) {
                continue;
            }
            fronts[f].1.push(v.clone());
            out.push((*e).clone());
        }
        out
    }

    /// `adopted(from, to)`: the library under the deck's print now when it was made under an earlier print of it.
    #[must_use]
    pub fn adopted(&self, from: &[String], to: &str) -> Self {
        if !from.contains(&self.deck) || to.is_empty() {
            return self.clone();
        }
        let boards =
            self.boards
                .iter()
                .map(|e| BoardEntry {
                    lines: e
                        .lines
                        .iter()
                        .map(|l| {
                            if from.contains(&l.deck) {
                                MapLine { deck: to.to_string(), ..l.clone() }
                            } else {
                                l.clone()
                            }
                        })
                        .collect(),
                    ..e.clone()
                })
                .collect();
        Self { deck: to.to_string(), boards, ..self.clone() }
    }

    /// `rebased(deck, library)`: every board stale and its stress results forgotten, when either print moved.
    #[must_use]
    pub fn rebased(&self, deck: &str, library: &str) -> Self {
        if deck == self.deck && library == self.library {
            return self.clone();
        }
        let boards =
            self.boards.iter().map(|b| BoardEntry { stale: true, traits: b.traits.untested(), ..b.clone() }).collect();
        Self { deck: deck.to_string(), library: library.to_string(), boards, ..self.clone() }
    }

    /// `through(key, suite, interruptions)`: a stress result recorded on `key`'s board.
    #[must_use]
    pub fn through(&self, key: &str, suite: &str, interruptions: i32) -> Self {
        let boards = self
            .boards
            .iter()
            .map(|b| {
                if b.key == key {
                    let mut through = b.traits.through.clone();
                    through.insert(suite.to_string(), interruptions);
                    BoardEntry { traits: BoardTraits { through, ..b.traits.clone() }, ..b.clone() }
                } else {
                    b.clone()
                }
            })
            .collect();
        Self { boards, ..self.clone() }
    }

    /// `merged(other)`: this library and another device's of the same deck together.
    #[must_use]
    pub fn merged(&self, other: &Self) -> Self {
        if other.first != self.first || other.boards.is_empty() {
            return self.clone();
        }
        let o = other.rekeyed();
        let same = o.deck == self.deck && o.library == self.library;
        let mut out = ByKey::of(&self.boards);
        for e in &o.boards {
            let theirs = if same {
                e.clone()
            } else {
                BoardEntry {
                    stale: true,
                    lines: e.lines.iter().filter(|l| l.deck == self.deck).cloned().collect(),
                    traits: e.traits.untested(),
                    ..e.clone()
                }
            };
            let next = match out.get(&e.key) {
                None => theirs,
                Some(old) => {
                    let mut lines = old.lines.clone();
                    lines.extend(theirs.lines.iter().filter(|l| l.deck == self.deck).cloned());
                    let mut starters = old.starters.clone();
                    starters.extend(theirs.starters.iter().cloned());
                    BoardEntry {
                        traits: BoardTraits {
                            through: plus(&theirs.traits.through, &old.traits.through),
                            ..old.traits.clone()
                        },
                        lines: kept_lines(lines),
                        starters: kept_starters(starters),
                        stale: old.stale && theirs.stale,
                        found: old.found.min(theirs.found),
                        ..old.clone()
                    }
                }
            };
            out.put(next);
        }
        Self { boards: out.sorted(), runs: self.runs.max(o.runs), ..self.clone() }
    }

    /// `rekeyed()`: keyed by the current key version, two boards that now share a key merged.
    #[must_use]
    pub fn rekeyed(&self) -> Self {
        if self.keys == board_read::VERSION {
            return self.clone();
        }
        let mut out = ByKey(Vec::new(), HashMap::new());
        for e in &self.boards {
            let k = board_read::key(&e.cards, &e.traits);
            let next = match out.get(&k) {
                None => BoardEntry { key: k.clone(), ..e.clone() },
                Some(old) => {
                    let mut lines = old.lines.clone();
                    lines.extend(e.lines.iter().cloned());
                    let mut starters = old.starters.clone();
                    starters.extend(e.starters.iter().cloned());
                    BoardEntry {
                        lines: kept_lines(lines),
                        starters: kept_starters(starters),
                        stale: old.stale && e.stale,
                        found: old.found.min(e.found),
                        ..old.clone()
                    }
                }
            };
            out.put(next);
        }
        Self { boards: out.sorted(), keys: board_read::VERSION, ..self.clone() }
    }
}

/// `DoubleArray.contentEquals`: equal by bits, as `Double.equals` compares.
fn same_doubles(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()))
}

/// `field(c)`: what a player sees of a board, the hand, the GY, the banished cards and the LP left aside.
#[must_use]
pub fn field(c: &BoardCards) -> BoardCards {
    BoardCards { hand: Vec::new(), gy: Vec::new(), banished: Vec::new(), lp: 0, ..c.clone() }
}

/// `judged(c, t)`: what boards of one field are judged by, more being better.
#[must_use]
pub fn judged(c: &BoardCards, t: &BoardTraits) -> Vec<f64> {
    let mut out: Vec<f64> = MORE_IS_BETTER.iter().map(|h| t.get(h).unwrap_or(0.0)).collect();
    out.push(f64::from(t.hand));
    out.push(f64::from(c.lp));
    out
}
