//! `core/duel/mapper/MapSearch.kt`: every end board seat 0 can reach in one turn from a table, each with its best
//! line, and `MovePrior`, the order a search tries moves in.
//!
//! - Every open table may end the turn, and a table reached again no deeper is merged (its key, [`TableKey`]).
//! - Ends are kept by their key ([`board_read::key`]), each with its shortest line, the first in text among equals.
//! - Before the End Phase the Traps and Quick-Play Spells the engine knows are Set from the hand, every distinct choice
//!   its own end.
//! - Bounded by engine moves a line and a map; a map that ran out of either is incomplete.
//!
//! Kotlin stops a map by throwing; the port returns [`Stop`]. Its tables of what was seen are hash maps only looked up
//! and counted, so they are hash maps here too. The ends are kept in the order first met, as Kotlin's `LinkedHashMap`
//! keeps them, and come out in key order.
//!
//! **A prior may only reorder.** Only the hand-written order, `MovePrior.NONE`, is here: the playbook's order reads
//! Ai's data (R6), and the network's is R7's. So [`MovePrior`] is the seam a later stage fills.
//!
//! Parity lanes: `search-turn` (the prior), `mapper-run`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::board::board_card::DuelPhase;
use crate::duel::effects::fx_engine::{self, CANCEL, Chooser, Decision, FxMove, FxPlay};
use crate::duel::effects::fx_rules;
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::goldfish_search::{self, LineStep};
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::effects::goldfish::table_key::{Key, Options, TableKey};
use crate::duel::quick::{QuickMap, QuickSet};
use crate::kotlin;

use super::board_query::pareto;
use super::board_read::{self, BoardCards, BoardTraits, MORE_IS_BETTER, THROUGH};
use super::map_moves;

/// `MapSearch.SET_CHOICES`: ways of Setting before the End Phase tried from one table; past it a search is incomplete.
pub const SET_CHOICES: usize = 16;

/// `MapSearch.DEFAULT_DEPTH`: a line holds at most the goldfish's 60 engine moves.
pub const DEFAULT_DEPTH: i32 = 60;

/// `MapSearch.DEFAULT_BUDGET`: five goldfish budgets a hand.
pub const DEFAULT_BUDGET: i32 = 100_000;

/// `TrainingExport.MOST_RECORDS`: the decision tables a traced map keeps at most.
pub(crate) const MOST_RECORDS: usize = 2_000;

/// `MovePrior`: `moves` (seat `seat`'s on `t`) in the order to try them, the same moves, every one.
pub trait MovePrior {
    /// `order(t, seat, moves, step)`, `step` the search's depth.
    fn order(&self, t: &FxTable, seat: i32, moves: &[FxMove], step: i32) -> Vec<FxMove>;

    /// `at(root, seat)`: the prior for one search from `root`.
    fn at(self: Rc<Self>, root: &FxTable, seat: i32) -> Rc<dyn MovePrior>;

    /// Whether this is `MovePrior.NONE`, which a search tells apart by identity.
    fn none(&self) -> bool {
        false
    }
}

/// `MovePrior.NONE`: the hand-written order, the moves as the engine lists them.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoPrior;

impl MovePrior for NoPrior {
    fn order(&self, _: &FxTable, _: i32, moves: &[FxMove], _: i32) -> Vec<FxMove> {
        moves.to_vec()
    }

    fn at(self: Rc<Self>, _: &FxTable, _: i32) -> Rc<dyn MovePrior> {
        self
    }

    fn none(&self) -> bool {
        true
    }
}

/// `MovePrior.NONE`.
#[must_use]
pub fn none() -> Rc<dyn MovePrior> {
    Rc::new(NoPrior)
}

/// A map stopped: out of its budget, or cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stop;

/// `End`: an end board found, its key, cards, traits, table, best line, the Sets made at its end, and the engine moves
/// spent when it was first met.
#[derive(Debug, Clone)]
pub struct End {
    /// `key`.
    pub key: String,
    /// `cards`.
    pub cards: BoardCards,
    /// `traits`.
    pub traits: BoardTraits,
    /// `board`.
    pub board: FxTable,
    /// `line`.
    pub line: Vec<LineStep>,
    /// `sets`.
    pub sets: Vec<i32>,
    /// `at`.
    pub at: i32,
}

/// `Node`: a decision on the way, when tracing: the table, the seat, the depth, the moves tried and the ends below
/// each (indexes into the map's ends, sorted).
#[derive(Debug, Clone)]
pub struct Node {
    /// `table`.
    pub table: FxTable,
    /// `seat`.
    pub seat: i32,
    /// `step`.
    pub step: i32,
    /// `moves`.
    pub moves: Vec<FxMove>,
    /// `reach`.
    pub reach: Vec<Vec<usize>>,
}

/// `Mapped`: the map's ends in key order, whether it covered everything, the engine moves spent and the tables
/// visited.
#[derive(Debug, Clone)]
pub struct Mapped {
    /// `ends`.
    pub ends: Vec<End>,
    /// `complete`.
    pub complete: bool,
    /// `moves`.
    pub moves: i32,
    /// `positions`.
    pub positions: usize,
    /// `nodes`.
    pub nodes: Vec<Node>,
    /// `priorRefused`.
    pub prior_refused: i32,
    /// `reachExact`: complete, and no table was ever cut at the depth bound.
    pub reach_exact: bool,
}

impl Mapped {
    /// `found`: each end's key and the engine moves spent when it was first found.
    #[must_use]
    pub fn found(&self) -> Vec<(String, i32)> {
        self.ends.iter().map(|e| (e.key.clone(), e.at)).collect()
    }

    /// `front()`: the keys of the ends no other end beats on every trait where more is plainly better, in the ends'
    /// order.
    #[must_use]
    pub fn front(&self) -> Vec<String> {
        let mut keys: Vec<String> = Vec::new();
        for e in &self.ends {
            for k in e.traits.through.keys() {
                if !keys.contains(k) {
                    keys.push(k.clone());
                }
            }
        }
        keys.sort_by(|a, b| kotlin::compare(a, b));
        let mut dims: Vec<String> = MORE_IS_BETTER.iter().map(ToString::to_string).collect();
        dims.extend(keys.into_iter().map(|k| format!("{THROUGH}{k}")));
        let points: Vec<Vec<f64>> = self
            .ends
            .iter()
            .map(|e| dims.iter().map(|d| e.traits.get(d).unwrap_or(f64::NEG_INFINITY)).collect())
            .collect();
        pareto::front(&points).into_iter().map(|i| self.ends[i].key.clone()).collect()
    }
}

/// `MapSearch`'s settings, as Kotlin's constructor takes them.
#[derive(Clone)]
pub struct Settings {
    /// `budget`.
    pub budget: i32,
    /// `depth`.
    pub depth: i32,
    /// `ordered`: tables that differ only in the Deck's order are told apart.
    pub ordered: bool,
    /// `zonesMatter`.
    pub zones_matter: bool,
    /// `prior`.
    pub prior: Rc<dyn MovePrior>,
    /// `trace`: keep the decision tables.
    pub trace: bool,
    /// `traceMost`.
    pub trace_most: usize,
    /// `cancelled`.
    pub cancelled: Rc<dyn Fn() -> bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            budget: DEFAULT_BUDGET,
            depth: DEFAULT_DEPTH,
            ordered: false,
            zones_matter: false,
            prior: none(),
            trace: false,
            trace_most: MOST_RECORDS,
            cancelled: Rc::new(|| false),
        }
    }
}

/// `MapSearch(kit, …)`.
pub struct MapSearch<'k> {
    kit: &'k GoldfishKit,
    set: Settings,
    spent: i32,
    options: Options,
    seen: QuickMap<Key, i32>,
    reach_of: QuickMap<Key, Vec<usize>>,
    path: Vec<LineStep>,
    ends: Vec<End>,
    end_index: HashMap<String, usize>,
    nodes: Vec<Option<Node>>,
    slot_of: QuickMap<Key, usize>,
    cut_keys: QuickSet<Key>,
    ever_cut: bool,
    sets_cut: bool,
    refused: i32,
    fodder: Vec<i32>,
    active: Rc<dyn MovePrior>,
    sets: Vec<i32>,
}

impl<'k> MapSearch<'k> {
    /// `MapSearch(kit, budget, depth, ordered, zonesMatter, prior, trace, traceMost, cancelled)`.
    #[must_use]
    pub fn new(kit: &'k GoldfishKit, set: Settings) -> Self {
        let active = set.prior.clone();
        Self {
            kit,
            options: Options::new(set.zones_matter),
            set,
            spent: 0,
            seen: QuickMap::default(),
            reach_of: QuickMap::default(),
            path: Vec::new(),
            ends: Vec::new(),
            end_index: HashMap::new(),
            nodes: Vec::new(),
            slot_of: QuickMap::default(),
            cut_keys: QuickSet::default(),
            ever_cut: false,
            sets_cut: false,
            refused: 0,
            fodder: Vec::new(),
            active,
            sets: Vec::new(),
        }
    }

    /// `map(t, fodder)`: maps from `t`, seat 0's Main Phase 1; `fodder` left out of every board.
    pub fn map(&mut self, t: &FxTable, fodder: &[i32]) -> Mapped {
        self.fodder = fodder.to_vec();
        self.active = self.set.prior.clone().at(t, 0);
        let stopped = self.dfs(t, TableKey::new(t, self.set.ordered).key(), 0).is_err();
        let mut order: Vec<usize> = (0..self.ends.len()).collect();
        order.sort_by(|a, b| kotlin::compare(&self.ends[*a].key, &self.ends[*b].key));
        let mut renumber = vec![0_usize; self.end_index.len()];
        for (i, at) in order.iter().enumerate() {
            renumber[self.end_index[&self.ends[*at].key]] = i;
        }
        let nodes: Vec<Node> = self
            .nodes
            .iter()
            .flatten()
            .map(|n| Node {
                reach: n
                    .reach
                    .iter()
                    .map(|r| {
                        let mut v: Vec<usize> = r.iter().map(|x| renumber[*x]).collect();
                        v.sort_unstable();
                        v
                    })
                    .collect(),
                ..n.clone()
            })
            .collect();
        let ends: Vec<End> = order.iter().map(|i| self.ends[*i].clone()).collect();
        let complete = !stopped && self.cut_keys.is_empty() && !self.sets_cut && !self.options.truncated;
        Mapped {
            ends,
            complete,
            moves: self.spent,
            positions: self.seen.len(),
            nodes,
            prior_refused: self.refused,
            reach_exact: complete && !self.ever_cut,
        }
    }

    /// The ends reachable from `t` (their indexes in discovery order, sorted), when tracing; else none. `key` is `t`'s
    /// own, which a move's leaves were told apart by already.
    fn dfs(&mut self, t: &FxTable, key: Key, d: i32) -> Result<Vec<usize>, Stop> {
        if (self.set.cancelled)() {
            return Err(Stop);
        }
        debug_assert_eq!(key, TableKey::new(t, self.set.ordered).key(), "another table's key");
        if let Some(before) = self.seen.get(&key)
            && *before <= d
        {
            return Ok(self.reach_of.get(&key).cloned().unwrap_or_default());
        }
        self.seen.insert(key, d);
        let open = fx_rules::open(t);
        if open && t.state.phase == DuelPhase::End {
            let i = self.record(t);
            if self.set.trace {
                self.reach_of.insert(key, vec![i]);
                return Ok(vec![i]);
            }
            return Ok(Vec::new());
        }
        if d >= self.set.depth {
            self.cut_keys.insert(key);
            self.ever_cut = true;
            return Ok(Vec::new());
        }
        self.cut_keys.remove(&key);
        let seat = fx_engine::next(t);
        let mine = map_moves::distinct(t, seat, open, self.set.ordered);
        let moves = if self.active.none() {
            mine
        } else {
            let o = self.active.order(t, seat, &mine, d);
            let same =
                o.len() == mine.len() && o.iter().all(|m| mine.contains(m)) && mine.iter().all(|m| o.contains(m));
            if same {
                o
            } else {
                self.refused += 1;
                mine
            }
        };
        let slot = if !self.set.trace || moves.len() < 2 {
            None
        } else if let Some(s) = self.slot_of.get(&key) {
            Some(*s)
        } else if self.nodes.len() < self.set.trace_most {
            let s = self.nodes.len();
            self.nodes.push(None);
            self.slot_of.insert(key, s);
            Some(s)
        } else {
            None
        };
        let mut reach: Vec<Vec<usize>> = Vec::with_capacity(moves.len());
        let mut all: HashSet<usize> = HashSet::new();
        for m in &moves {
            let mut below: HashSet<usize> = HashSet::new();
            let from = if *m == FxMove::Phase(DuelPhase::End) {
                self.set_choices(t)
            } else {
                vec![(self.sets.clone(), t.clone())]
            };
            let outer = self.sets.clone();
            for (chosen, table) in from {
                self.sets = chosen;
                for (next, key, step) in self.leaves(&table, seat, m)? {
                    self.path.push(step);
                    let r = self.dfs(&next, key, d + 1)?;
                    if self.set.trace {
                        below.extend(r);
                    }
                    self.path.pop();
                }
            }
            self.sets = outer;
            if self.set.trace {
                let mut b: Vec<usize> = below.iter().copied().collect();
                b.sort_unstable();
                all.extend(b.iter().copied());
                reach.push(b);
            }
        }
        if !self.set.trace {
            return Ok(Vec::new());
        }
        let mut union: Vec<usize> = all.into_iter().collect();
        union.sort_unstable();
        self.reach_of.insert(key, union.clone());
        if let Some(s) = slot {
            self.nodes[s] = Some(Node { table: t.clone(), seat, step: d, moves, reach });
        }
        Ok(union)
    }

    /// `record(t)`: the end board on `t`, keeping the better line; its index.
    fn record(&mut self, t: &FxTable) -> usize {
        let cards = BoardCards::of(t, 0, &self.fodder);
        let traits = board_read::of(t, 0, &self.fodder);
        let k = board_read::key(&cards, &traits);
        // The ends and their index are both in the order first met, so an end's index is its place.
        match self.end_index.get(&k).copied() {
            None => self.ends.push(End {
                key: k.clone(),
                cards,
                traits,
                board: t.clone(),
                line: self.path.clone(),
                sets: self.sets.clone(),
                at: self.spent,
            }),
            Some(i) => {
                if better(&self.path, &self.sets, &self.ends[i]) {
                    let at = self.ends[i].at;
                    self.ends[i] = End {
                        key: k.clone(),
                        cards,
                        traits,
                        board: t.clone(),
                        line: self.path.clone(),
                        sets: self.sets.clone(),
                        at,
                    };
                }
            }
        }
        let n = self.end_index.len();
        *self.end_index.entry(k).or_insert(n)
    }

    /// `setChoices(t)`: the ways to Set before the End Phase; past [`SET_CHOICES`] the map is incomplete.
    fn set_choices(&mut self, t: &FxTable) -> Vec<(Vec<i32>, FxTable)> {
        let c = map_moves::set_choices(t, self.kit, 0);
        if c.cut {
            self.sets_cut = true;
        }
        c.ways
    }

    /// `leaves(t, seat, m)`: every way `m` can be made on `t`, one per table it leads to, in the tape's order.
    fn leaves(&mut self, t: &FxTable, seat: i32, m: &FxMove) -> Result<Vec<(FxTable, Key, LineStep)>, Stop> {
        let mut out: Vec<(FxTable, Key, LineStep)> = Vec::new();
        let mut keys: QuickSet<Key> = QuickSet::default();
        let mut stack: Vec<Vec<Vec<i32>>> = vec![Vec::new()];
        while let Some(prefix) = stack.pop() {
            if self.spent >= self.set.budget || (self.set.cancelled)() {
                return Err(Stop);
            }
            let kit = self.kit;
            let mut tape = Tape::new(t, kit, self.set.ordered, &mut self.options, &prefix);
            let p = fx_engine::play(t, seat, m, &mut tape);
            let Tape { taken, alts, violated, cut, .. } = tape;
            self.spent += 1;
            push_alternatives(&mut stack, &taken, &alts, cut, prefix.len());
            let FxPlay::Done(done) = p else { continue };
            if violated {
                continue;
            }
            let next = FxTable { state: done.state.clone(), fx: Rc::new(done.fx.clone()), ..t.clone() };
            let key = TableKey::new(&next, self.set.ordered).key();
            if !keys.insert(key) {
                continue;
            }
            let card = match m {
                FxMove::Activate { uid, .. } | FxMove::NormalSummon { uid, .. } | FxMove::Procedure { uid, .. } => {
                    t.code(*uid)
                }
                _ => None,
            };
            let effects = goldfish_search::used_by(&done, t, &next, kit);
            out.push((next, key, LineStep { seat, mv: m.clone(), answers: taken, card, touched: Vec::new(), effects }));
        }
        Ok(out)
    }
}

/// The tape's other answers pushed for later, the last decision's last answer first out: for `j` from the last
/// decision (or the one refused) down to the prefix's end, every answer but the first.
pub(crate) fn push_alternatives(
    stack: &mut Vec<Vec<Vec<i32>>>,
    taken: &[Vec<i32>],
    alts: &[Vec<Vec<i32>>],
    cut: i32,
    from: usize,
) {
    let last = i32::try_from(taken.len()).expect("a few choices") - 1;
    let top = last.min(cut);
    let Ok(top) = usize::try_from(top) else { return };
    for j in (from..=top).rev() {
        for a in (1..alts[j].len()).rev() {
            let mut next = taken[..j].to_vec();
            next.push(alts[j][a].clone());
            stack.push(next);
        }
    }
}

/// `better(a, aSets, old)`: shorter, or as short and first in text.
fn better(a: &[LineStep], a_sets: &[i32], old: &End) -> bool {
    a.len() < old.line.len() || (a.len() == old.line.len() && text_order(a, a_sets, &old.line, &old.sets).is_lt())
}

/// Two lines as long, in the order of their texts ([`line_text`]), written only as far as they differ: the steps they
/// begin with alike are left out, and the first two that differ settle it unless one's text begins the other's.
fn text_order(a: &[LineStep], a_sets: &[i32], b: &[LineStep], b_sets: &[i32]) -> std::cmp::Ordering {
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    if let (Some(x), Some(y)) = (a.get(same), b.get(same)) {
        let (x, y) = (step_text(x), step_text(y));
        if !x.starts_with(&y) && !y.starts_with(&x) {
            return kotlin::compare(&x, &y);
        }
    }
    kotlin::compare(&line_text(&a[same..], a_sets), &line_text(&b[same..], b_sets))
}

/// A step's seat, move and answers as Kotlin writes them.
fn step_text(s: &LineStep) -> String {
    format!("{}{}{}", s.seat, crate::duel::search::turn_line::move_text(&s.mv), super::map_line::list_text(&s.answers))
}

/// `text(line, sets)`: each step's text, then the Sets.
fn line_text(line: &[LineStep], sets: &[i32]) -> String {
    let steps: Vec<String> = line.iter().map(step_text).collect();
    format!("{}|[{}]", steps.join(";"), sets.iter().map(i32::to_string).collect::<Vec<_>>().join(", "))
}

/// The mapper's tape: answers from the prefix, then each decision's first option, every decision's options noted.
pub(crate) struct Tape<'t, 'o> {
    t: &'t FxTable,
    key: TableKey<'t>,
    kit: &'t GoldfishKit,
    options: &'o mut Options,
    prefix: &'t [Vec<i32>],
    /// `taken`.
    pub taken: Vec<Vec<i32>>,
    /// `alts`.
    pub alts: Vec<Vec<Vec<i32>>>,
    /// `violated`.
    pub violated: bool,
    /// `cut`.
    pub cut: i32,
}

impl<'t, 'o> Tape<'t, 'o> {
    pub(crate) fn new(
        t: &'t FxTable,
        kit: &'t GoldfishKit,
        ordered: bool,
        options: &'o mut Options,
        prefix: &'t [Vec<i32>],
    ) -> Self {
        Self {
            t,
            key: TableKey::new(t, ordered),
            kit,
            options,
            prefix,
            taken: Vec::new(),
            alts: Vec::new(),
            violated: false,
            cut: i32::MAX,
        }
    }

    fn refuse(&mut self, at: i32) {
        self.violated = true;
        self.cut = self.cut.min(at);
    }
}

impl Chooser for Tape<'_, '_> {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        let i = self.taken.len();
        let at = i32::try_from(i).expect("a few choices");
        let (t, kit) = (self.t, self.kit);
        let inert = move |uid: i32| kit.inert_uid(uid, t);
        let opts = self.options.of(&self.key, d, &inert);
        if opts.is_empty() {
            self.refuse(at - 1);
            return CANCEL.to_vec();
        }
        let a = if i < self.prefix.len() { self.prefix[i].clone() } else { opts[0].clone() };
        self.alts.push(opts);
        self.taken.push(a.clone());
        if Options::inert_use(d, &a, &inert) {
            self.refuse(at);
        }
        a
    }

    fn reads_words(&self) -> bool {
        false
    }

    fn told(&mut self, d: &Decision, answer: &[i32]) {
        let (t, kit) = (self.t, self.kit);
        let inert = move |uid: i32| kit.inert_uid(uid, t);
        if Options::inert_use(d, answer, &inert) {
            let at = i32::try_from(self.taken.len()).expect("a few choices") - 1;
            self.refuse(at);
        }
    }
}
