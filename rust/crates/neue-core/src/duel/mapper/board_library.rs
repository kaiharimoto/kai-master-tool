//! `core/duel/mapper/BoardLibrary.kt`: every distinct end board any run has found for a deck, with what it measures
//! and the lines that reach it. Runs only add to it; the person's filters and weights choose from it.
//!
//! Kotlin keys its boards in a `LinkedHashMap` that is always read back sorted by key, so the order it was filled in is
//! never seen.
//!
//! Parity lanes: `mapper-run`, `mapper-library`, `mapper-replay` (`revalidated`), `duel-stores` (its file).

use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::kotlin;

use super::board_query::pareto;
use super::board_read::{self, BoardCards, BoardTraits, MORE_IS_BETTER};
use super::map_deal::MapDeal;
use super::map_line::MapLine;
use super::map_replay;
use super::map_work::MapEnd;

/// `BoardLibrary.LINES`: lines kept a board.
pub const LINES: usize = 3;

kotlinx_class! {
    /// `BoardEntry`: one board of the library.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct BoardEntry {
        /// `key`.
        "key" => pub key: String,
        /// `cards`.
        "cards" => pub cards: BoardCards,
        /// `traits`.
        "traits" => pub traits: BoardTraits,
        /// `lines`: the cheapest found to it, cheapest first.
        "lines" => pub lines: Vec<MapLine> = Vec::new(),
        /// `starters`: every starting hand found to reach it, smallest first.
        "starters" => pub starters: Vec<Vec<i32>> = Vec::new(),
        /// `found`.
        "found" => pub found: i64 = 0,
        /// `run`.
        "run" => pub run: i32 = 0,
        /// `stale`: the deck changed and no run since has reached it again.
        "stale" => pub stale: bool = false,
    }
}

kotlinx_class! {
    /// `BoardLibrary`: a deck's library, with the deck's and the scripts' prints when last run.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct BoardLibrary {
        /// `version`.
        "version" => pub version: i32 = 1,
        /// `deckId`.
        "deckId" => pub deck_id: String = String::new(),
        /// `deck`.
        "deck" => pub deck: String = String::new(),
        /// `library`.
        "library" => pub library: String = String::new(),
        /// `first`.
        "first" => pub first: bool = true,
        /// `boards`.
        "boards" => pub boards: Vec<BoardEntry> = Vec::new(),
        /// `runs`.
        "runs" => pub runs: i32 = 0,
        /// `keys`: the key version its boards are keyed by.
        "keys" always => pub keys: i32 = board_read::VERSION,
    }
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

    fn get_mut(&mut self, key: &str) -> Option<&mut BoardEntry> {
        self.1.get(key).map(|i| &mut self.0[*i])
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
    a.cost().cmp(&b.cost()).then_with(|| a.text_order(b))
}

/// Smallest first, then by text. Two starters as long read the same as far as their cards are the same, so only the
/// first card that differs is written out: what follows it, a comma or nothing, sorts below a digit, as the shorter
/// number does.
pub(crate) fn starter_order(a: &[i32], b: &[i32]) -> std::cmp::Ordering {
    let differ = || {
        let (x, y) = a.iter().zip(b).find(|(x, y)| x != y)?;
        Some(kotlin::compare(&x.to_string(), &y.to_string()))
    };
    a.len().cmp(&b.len()).then_with(|| differ().unwrap_or(std::cmp::Ordering::Equal))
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
    out.sort_by(|a, b| starter_order(a, b));
    out
}

/// [`kept_starters`] of `starters` and `one` more: put where it belongs when they are kept in order already, as every
/// board a run has reached keeps them.
fn with_starter(mut starters: Vec<Vec<i32>>, one: Vec<i32>) -> Vec<Vec<i32>> {
    if !starters.is_sorted_by(|a, b| starter_order(a, b).is_lt()) {
        starters.push(one);
        return kept_starters(starters);
    }
    if let Err(at) = starters.binary_search_by(|s| starter_order(s, &one)) {
        starters.insert(at, one);
    }
    starters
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
        let mut out = self.clone();
        // Kotlin's map by key, read back in key order: the boards in that order, those a run adds joined in at the end.
        if !out.boards.is_sorted_by(|a, b| kotlin::compare(&a.key, &b.key).is_lt()) {
            out.boards = ByKey::of(&out.boards).sorted();
        }
        let mut joined = ByKey(Vec::new(), HashMap::new());
        for e in ends {
            let line = MapLine { deck: self.deck.clone(), ..e.line.clone() };
            let mut starter = deal.hand.clone();
            starter.sort_unstable();
            let old = match out.boards.binary_search_by(|b| kotlin::compare(&b.key, &e.key)) {
                Ok(i) => Some(&mut out.boards[i]),
                Err(_) => joined.get_mut(&e.key),
            };
            match old {
                None => joined.put(BoardEntry {
                    key: e.key.clone(),
                    cards: e.cards.clone(),
                    traits: e.traits.clone(),
                    lines: vec![line],
                    starters: vec![starter],
                    found: at,
                    run,
                    stale: false,
                }),
                Some(old) => {
                    let mut lines = std::mem::take(&mut old.lines);
                    lines.retain(|l| l.deck == self.deck);
                    lines.push(line);
                    old.lines = kept_lines(lines);
                    old.starters = with_starter(std::mem::take(&mut old.starters), starter);
                    let through = plus(&old.traits.through, &e.traits.through);
                    old.traits = BoardTraits { through, ..e.traits.clone() };
                    old.stale = false;
                }
            }
        }
        if !joined.0.is_empty() {
            out.boards.append(&mut joined.0);
            out.boards.sort_by(|a, b| kotlin::compare(&a.key, &b.key));
        }
        out.runs = self.runs.max(run);
        Ok(out)
    }

    /// `admits(ends, againstLibrary)`: the ends of one map the library takes: every board it holds already, and each
    /// new board no other board of its field beats, among the library's live boards and the map's own.
    #[must_use]
    pub fn admits(&self, ends: &[MapEnd], against_library: bool) -> Vec<MapEnd> {
        Standing::of(self, against_library).admits(ends)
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

    /// `revalidated(main, extra, kit)`: every line played again on the deck as it is: one that still ends on its board is
    /// kept and stamped with the deck, one that does not is dropped, and a board with none left is stale.
    #[must_use]
    pub fn revalidated(&self, main: &[i32], extra: &[i32], kit: &GoldfishKit) -> Self {
        self.revalidated_telling(main, extra, kit, &|| false, &mut |_, _| {}).unwrap_or_default()
    }

    /// [`Self::revalidated`], told after each board, and none once `stop` says so: a library half gone over is no library.
    #[must_use]
    pub fn revalidated_telling(
        &self,
        main: &[i32],
        extra: &[i32],
        kit: &GoldfishKit,
        stop: &dyn Fn() -> bool,
        progress: &mut dyn FnMut(usize, usize),
    ) -> Option<Self> {
        let mut boards: Vec<BoardEntry> = Vec::with_capacity(self.boards.len());
        for b in &self.boards {
            let mut lines: Vec<MapLine> = Vec::new();
            for l in &b.lines {
                if stop() {
                    return None;
                }
                if map_replay::of(l, main, extra, kit).key().as_deref() == Some(b.key.as_str()) {
                    lines.push(MapLine { deck: self.deck.clone(), ..l.clone() });
                }
            }
            boards.push(BoardEntry { stale: lines.is_empty(), lines, ..b.clone() });
            progress(boards.len(), self.boards.len());
        }
        Some(Self { boards, ..self.clone() })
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

    /// `encode()`.
    ///
    /// # Errors
    ///
    /// None in practice: it holds whole numbers and words.
    pub fn encode(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &JSON)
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

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `BoardLibrary.decode(text)`: none for a file that does not read, never an empty library, so nothing is written over what
/// could not be read. One keyed by another key version is keyed again.
#[must_use]
pub fn decode(text: &str) -> Option<BoardLibrary> {
    kotlinx::decode::<BoardLibrary>(text, &JSON).ok().map(|l| l.rekeyed())
}

/// What a library's boards are measured by as a map's are admitted: the boards it holds, and for each field what its
/// live boards are judged by.
///
/// Kotlin reads both off the library for every map. A run keeps them from one map to the next ([`Standing::took`]), so
/// a run into a library of thousands of boards does not read them all again for each hand it dealt.
pub(crate) struct Standing {
    known: HashMap<String, Held>,
    /// The library held two boards of one key, which the first add makes one.
    doubled: bool,
    fronts: HashMap<BoardCards, Vec<Vec<f64>>>,
}

/// A board the library holds: whether it is live, and what it is judged by.
struct Held {
    live: bool,
    judged: Vec<f64>,
}

impl Standing {
    /// Of the library's boards, the live ones standing in their fields' fronts when `against_library`.
    pub(crate) fn of(library: &BoardLibrary, against_library: bool) -> Self {
        let held = |b: &BoardEntry| Held { live: !b.stale, judged: judged(&b.cards, &b.traits) };
        let known: HashMap<String, Held> = library.boards.iter().map(|b| (b.key.clone(), held(b))).collect();
        let doubled = known.len() != library.boards.len();
        let mut fronts: HashMap<BoardCards, Vec<Vec<f64>>> = HashMap::new();
        if against_library {
            for e in library.live() {
                fronts.entry(field(&e.cards)).or_default().push(judged(&e.cards, &e.traits));
            }
        }
        Self { known, doubled, fronts }
    }

    /// Whether the library holds the board `key`.
    pub(crate) fn knows(&self, key: &str) -> bool {
        self.known.contains_key(key)
    }

    /// `admits(ends, againstLibrary)`.
    pub(crate) fn admits(&mut self, ends: &[MapEnd]) -> Vec<MapEnd> {
        let mut met: HashSet<&str> = HashSet::new();
        let mut fresh: Vec<&MapEnd> = ends.iter().filter(|e| !self.knows(&e.key) && met.insert(&e.key)).collect();
        fresh.sort_by(|a, b| line_order(&a.line, &b.line));
        let vectors: Vec<Vec<f64>> = fresh.iter().map(|e| judged(&e.cards, &e.traits)).collect();
        // Each board's field by number: two boards are of one field when their numbers are.
        let mut numbered: HashMap<BoardCards, usize> = HashMap::new();
        let fields: Vec<usize> = fresh
            .iter()
            .map(|e| {
                let n = numbered.len();
                *numbered.entry(field(&e.cards)).or_insert(n)
            })
            .collect();
        let mut out: Vec<MapEnd> = ends.iter().filter(|e| self.knows(&e.key)).cloned().collect();
        for (i, e) in fresh.iter().enumerate() {
            let v = &vectors[i];
            let beaten =
                (0..fresh.len()).any(|o| o != i && fields[o] == fields[i] && pareto::dominates(&vectors[o], v));
            if beaten {
                continue;
            }
            let front = self.fronts.entry(field(&e.cards)).or_default();
            if front.iter().any(|w| same_doubles(w, v) || pareto::dominates(w, v)) {
                continue;
            }
            front.push(v.clone());
            out.push((*e).clone());
        }
        out
    }

    /// Whether the two stand alike: the same boards held and live, each field's front of the same measures in any order.
    #[cfg(test)]
    pub(crate) fn stands_as(&self, other: &Self) -> bool {
        let sorted = |front: &Vec<Vec<f64>>| {
            let mut all: Vec<Vec<u64>> = front.iter().map(|v| v.iter().map(|x| x.to_bits()).collect()).collect();
            all.sort_unstable();
            all
        };
        let alike =
            |(k, a): (&String, &Held)| other.known.get(k).is_some_and(|b| a.live == b.live && a.judged == b.judged);
        self.known.len() == other.known.len()
            && self.known.iter().all(alike)
            && self.fronts.len() == other.fronts.len()
            && self.fronts.iter().all(|(f, front)| other.fronts.get(f).is_some_and(|o| sorted(front) == sorted(o)))
    }

    /// `library` is what [`BoardLibrary::add`] made of the ends this admitted, `taken`: they are held from now on, and
    /// live. A board already live that is judged otherwise now leaves its field's front to be read again, whole.
    pub(crate) fn took(&mut self, library: &BoardLibrary, taken: &[MapEnd]) {
        if self.doubled {
            *self = Self::of(library, true);
            return;
        }
        for e in taken {
            let now = judged(&e.cards, &e.traits);
            match self.known.get_mut(&e.key) {
                None => {
                    self.known.insert(e.key.clone(), Held { live: true, judged: now });
                }
                Some(held) if held.live && same_doubles(&held.judged, &now) => {}
                Some(_) => {
                    *self = Self::of(library, true);
                    return;
                }
            }
        }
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
