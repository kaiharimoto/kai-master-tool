//! `core/duel/mapper/stress/StressSearch.kt`: the stress tests' search, one turn between two players. Seat 0 plays its
//! hand to keep one measured trait of its end board; seat 1, holding interruptions, answers to take it away.
//!
//! - **A proof, a threshold at a time**: "can seat 0 keep at least g?" is an AND-OR search, an OR over seat 0's moves
//!   and an AND over the other seat's answers. A test cut short is unknown, so the guarantee is then a lower bound.
//! - **A choice is made by whoever the engine says makes it**: seat 0's answers inside a move are an OR, the other
//!   seat's an AND, the move played again once per answer.
//! - A transposition table per threshold, keyed by the table and whether the other seat's moment is open.
//!
//! Kotlin builds its ANDs and ORs over lazy sequences of lambdas and stops at the first child that decides; here each
//! is a loop that stops at the same child, so the engine moves spent and the tables remembered are Kotlin's. Its
//! `maxByOrNull` asks nothing of a lone candidate, and neither does this. Kotlin stops by throwing; the port returns
//! [`Stop`]. Its memos are hash maps only looked up and counted.
//!
//! Parity lane: `mapper-stress`.

// Kotlin's own names, kept so the two read side by side: t a table, m a move, r a run, j a decision, g a guarantee and
// d a depth.
#![allow(clippy::many_single_char_names)]

use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::effects::fx_engine::{self, CANCEL, Chooser, Decision, FxMove, FxPlay};
use crate::duel::effects::fx_rules;
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::effects::goldfish::table_key::{Options, TableKey};
use crate::duel::quick::{QuickMap, QuickSet};
use crate::duel::rules;
use crate::duel::search::deciders;
use crate::duel::state::ZoneKind;

use super::super::board_read::{self, BoardCards, BoardTraits};
use super::super::map_line::MapLine;
use super::super::map_moves;
use crate::duel::word::Word;

/// `StressSearch.YOU`.
pub const YOU: i32 = 0;
/// `StressSearch.THEM`.
pub const THEM: i32 = 1;
/// `StressSearch.DEFAULT_TRAIT`: the board's interruptions.
pub const DEFAULT_TRAIT: &str = "interruptions";
/// `StressSearch.DEFAULT_DEPTH`: seat 0's 60 moves with the other seat's passes between them.
pub const DEFAULT_DEPTH: i32 = 160;
/// `StressSearch.DEFAULT_BUDGET`.
pub const DEFAULT_BUDGET: i32 = 100_000;
/// How far past a table's own measure an answer's aftermath is tested when nothing caps it.
const MAX_GAIN: i32 = 8;

/// `StressStep`: `seat` made `mv` with `answers`; `card` the card it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StressStep {
    /// `seat`.
    pub seat: i32,
    /// `move`.
    pub mv: FxMove,
    /// `answers`.
    pub answers: Vec<Vec<i32>>,
    /// `card`.
    pub card: Option<i32>,
    /// `effect`.
    pub effect: String,
}

impl StressStep {
    /// `choke`: the other seat spending an interruption.
    #[must_use]
    pub fn choke(&self) -> bool {
        self.seat == THEM && matches!(self.mv, FxMove::Activate { .. })
    }
}

/// `StressResult`: what a stress test found for one hand against one set of interruptions.
#[derive(Debug, Clone)]
pub struct StressResult {
    /// `trait`.
    pub trait_: String,
    /// `guarantee`.
    pub guarantee: i32,
    /// `complete`.
    pub complete: bool,
    /// `line`.
    pub line: Vec<StressStep>,
    /// `end`.
    pub end: Option<BoardCards>,
    /// `endTraits`.
    pub end_traits: Option<BoardTraits>,
    /// `unopposed`.
    pub unopposed: Option<i32>,
    /// `ifTheyPass`.
    pub if_they_pass: Option<i32>,
    /// `moves`.
    pub moves: i32,
    /// `positions`.
    pub positions: usize,
}

impl StressResult {
    /// `chokes`: where the other seat spends an interruption.
    #[must_use]
    pub fn chokes(&self) -> Vec<usize> {
        (0..self.line.len()).filter(|i| self.line[*i].choke()).collect()
    }

    /// `cost`: the unopposed best less what this line reaches when they pass.
    #[must_use]
    pub fn cost(&self) -> Option<i32> {
        match (self.unopposed, self.if_they_pass) {
            (Some(u), Some(p)) => Some(u.wrapping_sub(p).max(0)),
            _ => None,
        }
    }
}

/// `Through`: what a board's line keeps, the step their worst answer comes before, and that answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Through {
    /// `keeps`.
    pub keeps: i32,
    /// `complete`.
    pub complete: bool,
    /// `at`.
    pub at: Option<usize>,
    /// `answer`.
    pub answer: Option<StressStep>,
    /// `replayed`.
    pub replayed: bool,
}

impl Through {
    fn not_replayed() -> Self {
        Self { keeps: 0, complete: false, at: None, answer: None, replayed: false }
    }
}

/// A test stopped: out of its budget, or cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stop;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Proof {
    Yes,
    No,
    Unknown,
}

/// `Key(a, b, window)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    a: i64,
    b: i64,
    window: bool,
}

/// `Run`: one play of a move along a prefix.
#[derive(Clone)]
struct Run {
    taken: Vec<Vec<i32>>,
    alts: Vec<Vec<Vec<i32>>>,
    makers: Vec<i32>,
    cut: i32,
    next: Option<FxTable>,
}

/// `StressSearch`'s settings.
#[derive(Clone)]
pub struct Settings {
    /// `trait`.
    pub trait_: String,
    /// `budget`.
    pub budget: i32,
    /// `depth`.
    pub depth: i32,
    /// `cancelled`.
    pub cancelled: Rc<dyn Fn() -> bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            trait_: DEFAULT_TRAIT.to_string(),
            budget: DEFAULT_BUDGET,
            depth: DEFAULT_DEPTH,
            cancelled: Rc::new(|| false),
        }
    }
}

type Found<T> = Result<T, Stop>;

/// `StressSearch(kit, trait, budget, depth, cancelled)`.
pub struct StressSearch<'k> {
    kit: &'k GoldfishKit,
    set: Settings,
    spent: i32,
    limit: i32,
    options: Options,
    memo: QuickMap<i32, QuickMap<Key, bool>>,
    on_path: QuickSet<Key>,
    sets_cut: bool,
    fodder: Vec<i32>,
    hopes: QuickMap<Key, Option<i32>>,
}

impl<'k> StressSearch<'k> {
    /// `StressSearch(kit, …)`.
    #[must_use]
    pub fn new(kit: &'k GoldfishKit, set: Settings) -> Self {
        let limit = set.budget;
        Self {
            kit,
            set,
            spent: 0,
            limit,
            options: Options::new(false),
            memo: QuickMap::default(),
            on_path: QuickSet::default(),
            sets_cut: false,
            fodder: Vec::new(),
            hopes: QuickMap::default(),
        }
    }

    /// `trait`.
    #[must_use]
    pub fn trait_(&self) -> &str {
        &self.set.trait_
    }

    /// `spentMoves`: engine moves spent so far, over every test.
    #[must_use]
    pub fn spent_moves(&self) -> i32 {
        self.spent
    }

    /// `test(t, fodder, ceiling)`: the guarantee, its line and what it costs.
    pub fn test(&mut self, t: &FxTable, fodder: &[i32], ceiling: Option<i32>) -> StressResult {
        self.fodder = fodder.to_vec();
        self.hopes.clear();
        let mut g = 0;
        let mut complete = true;
        let mut refuted = false;
        loop {
            if ceiling.is_some_and(|c| g >= c) {
                break;
            }
            match self.prove(t, g + 1, true, 0) {
                Ok(Proof::Yes) => g += 1,
                Ok(Proof::No) => {
                    refuted = true;
                    break;
                }
                Ok(Proof::Unknown) | Err(Stop) => {
                    complete = false;
                    break;
                }
            }
        }
        if self.options.truncated || self.sets_cut {
            complete = false;
        }
        self.limit = self.set.budget + self.set.budget / 5;
        let mut line: Vec<StressStep> = Vec::new();
        let mut end: Option<FxTable> = None;
        let mut if_they_pass: Option<i32> = None;
        let drawn = self.walk(t, g, if refuted { Some(g + 1) } else { None }, &mut line, false).and_then(|e| {
            end = e;
            self.pass_best(t, g, 0)
        });
        match drawn {
            Ok(p) => if_they_pass = p,
            Err(Stop) => complete = false,
        }
        StressResult {
            trait_: self.set.trait_.clone(),
            guarantee: g,
            complete,
            line,
            end: end.as_ref().map(|e| BoardCards::of(e, YOU, &self.fodder)),
            end_traits: end.as_ref().map(|e| board_read::of(e, YOU, &self.fodder)),
            unopposed: ceiling,
            if_they_pass,
            moves: self.spent,
            positions: self.memo.values().map(QuickMap::len).sum(),
        }
    }

    /// `through(t, line, fodder)`: what a kept line keeps when the other seat answers at the worst point of it.
    pub fn through(&mut self, t: &FxTable, line: &MapLine, fodder: &[i32]) -> Through {
        self.fodder = fodder.to_vec();
        let mut cur = t.clone();
        let mut window = true;
        let mut keeps = i32::MAX;
        let mut at: Option<usize> = None;
        let mut answer: Option<StressStep> = None;
        let mut complete = true;
        let mut set_done = line.sets.is_empty();
        let walked: Found<Option<Through>> = (|| {
            for (i, step) in line.steps.iter().enumerate() {
                let Some(mv) = step.mv() else { return Ok(Some(Through::not_replayed())) };
                loop {
                    let open = fx_rules::open(&cur);
                    if window && open && cur.state.phase != DuelPhase::End {
                        let theirs = self.their_quick(&cur);
                        self.answers(&cur, i, &theirs, &mut keeps, &mut at, &mut answer, &mut complete)?;
                        window = false;
                        continue;
                    }
                    if !open && fx_engine::next(&cur) == THEM {
                        let theirs = fx_engine::moves(&cur, THEM);
                        self.answers(&cur, i, &theirs, &mut keeps, &mut at, &mut answer, &mut complete)?;
                        match self.play(&cur, THEM, &FxMove::Pass, &[])? {
                            Some(next) => cur = next,
                            None => return Ok(Some(Through::not_replayed())),
                        }
                        continue;
                    }
                    break;
                }
                if !set_done && mv == FxMove::Phase(DuelPhase::End) {
                    set_done = true;
                    match sets(&cur, &line.sets) {
                        Some(next) => cur = next,
                        None => return Ok(Some(Through::not_replayed())),
                    }
                }
                match self.play(&cur, step.seat, &mv, &step.answers)? {
                    Some(next) => cur = next,
                    None => return Ok(Some(Through::not_replayed())),
                }
                window = true;
            }
            while !fx_rules::open(&cur) {
                let seat = fx_engine::next(&cur);
                if seat == THEM {
                    let theirs = fx_engine::moves(&cur, THEM);
                    self.answers(&cur, line.steps.len(), &theirs, &mut keeps, &mut at, &mut answer, &mut complete)?;
                    match self.play(&cur, THEM, &FxMove::Pass, &[])? {
                        Some(next) => cur = next,
                        None => break,
                    }
                } else {
                    let Some(m) =
                        fx_engine::moves(&cur, YOU).into_iter().find(|m| *m == FxMove::Pass || *m == FxMove::Resolve)
                    else {
                        break;
                    };
                    match self.play(&cur, YOU, &m, &[])? {
                        Some(next) => cur = next,
                        None => break,
                    }
                }
            }
            Ok(None)
        })();
        match walked {
            Ok(Some(early)) => return early,
            Ok(None) => {}
            Err(Stop) => complete = false,
        }
        let own = self.value(&cur);
        if own < keeps {
            keeps = own;
            at = None;
            answer = None;
        }
        Through { keeps, complete: complete && !self.options.truncated, at, answer, replayed: true }
    }

    /// Every answer the other seat has at `cur` now, each tested against the least found so far.
    #[allow(clippy::too_many_arguments)]
    fn answers(
        &mut self,
        cur: &FxTable,
        step: usize,
        moves: &[FxMove],
        keeps: &mut i32,
        at: &mut Option<usize>,
        answer: &mut Option<StressStep>,
        complete: &mut bool,
    ) -> Found<()> {
        for m in moves {
            let FxMove::Activate { uid, effect } = m else { continue };
            let cap = if *keeps == i32::MAX { None } else { Some(*keeps) };
            let Some(v) = self.value_after(cur, m, cap)? else {
                *complete = false;
                continue;
            };
            if v.0 < *keeps {
                *keeps = v.0;
                *at = Some(step);
                *answer = Some(StressStep {
                    seat: THEM,
                    mv: m.clone(),
                    answers: Vec::new(),
                    card: cur.code(*uid),
                    effect: effect.to_string(),
                });
            }
            if !v.1 {
                *complete = false;
            }
        }
        Ok(())
    }

    // ---- the proof --------------------------------------------------------------------------------------------

    fn prove(&mut self, t: &FxTable, g: i32, window: bool, d: i32) -> Found<Proof> {
        if g <= 0 {
            return Ok(Proof::Yes);
        }
        if (self.set.cancelled)() {
            return Err(Stop);
        }
        let open = fx_rules::open(t);
        if open && t.state.phase == DuelPhase::End {
            return Ok(if self.value(t) >= g { Proof::Yes } else { Proof::No });
        }
        let theirs = if window && open { self.their_quick(t) } else { Vec::new() };
        let tk = TableKey::new(t, false).key();
        let key = Key { a: tk.a, b: tk.b, window: !theirs.is_empty() };
        if let Some(known) = self.memo.get(&g).and_then(|m| m.get(&key)) {
            return Ok(if *known { Proof::Yes } else { Proof::No });
        }
        if d >= self.set.depth || self.on_path.contains(&key) {
            return Ok(Proof::Unknown);
        }
        self.on_path.insert(key);
        let r = self.prove_children(t, g, d, open, &theirs);
        self.on_path.remove(&key);
        let r = r?.unwrap_or(Proof::No);
        if r != Proof::Unknown {
            self.memo.entry(g).or_default().insert(key, r == Proof::Yes);
        }
        Ok(r)
    }

    fn prove_children(&mut self, t: &FxTable, g: i32, d: i32, open: bool, theirs: &[FxMove]) -> Found<Option<Proof>> {
        if !theirs.is_empty() {
            let mut acc = Gate::new(false);
            for m in theirs {
                if acc.feed(self.mv(t, THEM, m, g, d)?) {
                    return Ok(acc.result());
                }
            }
            acc.feed(Some(self.prove(t, g, false, d)?));
            return Ok(acc.result());
        }
        if fx_engine::next(t) == YOU {
            let mut acc = Gate::new(true);
            for (m, from) in self.yours(t, open) {
                if acc.feed(self.mv(&from, YOU, &m, g, d)?) {
                    break;
                }
            }
            return Ok(acc.result());
        }
        let mut moves: Vec<FxMove> = map_moves::distinct(t, THEM, false, false)
            .into_iter()
            .filter(|m| matches!(m, FxMove::Activate { .. }) || *m == FxMove::Pass || *m == FxMove::Resolve)
            .collect();
        // Their answers first: a refutation is likelier there, and an AND stops at the first.
        moves.sort_by_key(|m| i32::from(!matches!(m, FxMove::Activate { .. })));
        let mut acc = Gate::new(false);
        for m in &moves {
            if acc.feed(self.mv(t, THEM, m, g, d)?) {
                break;
            }
        }
        Ok(acc.result())
    }

    /// Seat 0's moves on `t`, each with the table it is made from (the End Phase once per way of Setting before it).
    fn yours(&mut self, t: &FxTable, open: bool) -> Vec<(FxMove, FxTable)> {
        let mut out: Vec<(FxMove, FxTable)> = Vec::new();
        for m in map_moves::distinct(t, YOU, open, false) {
            if m == FxMove::Phase(DuelPhase::End) {
                let c = map_moves::set_choices(t, self.kit, YOU);
                if c.cut {
                    self.sets_cut = true;
                }
                out.extend(c.ways.into_iter().map(|(_, table)| (m.clone(), table)));
            } else {
                out.push((m, t.clone()));
            }
        }
        out
    }

    /// The other seat's Quick Effects it could use at an open table now, never an inert card's.
    fn their_quick(&self, t: &FxTable) -> Vec<FxMove> {
        map_moves::distinct(t, THEM, false, false)
            .into_iter()
            .filter(|m| matches!(m, FxMove::Activate { uid, .. } if !self.kit.inert_uid(*uid, t)))
            .collect()
    }

    /// `move(t, mover, m, g, d)`: every way `m` can be made, each answer chosen by whoever makes it.
    fn mv(&mut self, t: &FxTable, mover: i32, m: &FxMove, g: i32, d: i32) -> Found<Option<Proof>> {
        let r = self.run(t, mover, m, &[])?;
        self.node(t, mover, m, &r, 0, g, d)
    }

    #[allow(clippy::too_many_arguments)]
    fn node(&mut self, t: &FxTable, mover: i32, m: &FxMove, r: &Run, j: usize, g: i32, d: i32) -> Found<Option<Proof>> {
        let at = i32::try_from(j).expect("a few choices");
        if at > r.cut {
            return Ok(None);
        }
        if j == r.taken.len() {
            return match &r.next {
                Some(next) => Ok(Some(self.prove(next, g, true, d + 1)?)),
                None => Ok(None),
            };
        }
        let mut acc = Gate::new(r.makers[j] == YOU);
        for o in &r.alts[j] {
            let p = if *o == r.taken[j] {
                if at == r.cut { None } else { self.node(t, mover, m, r, j + 1, g, d)? }
            } else {
                let mut prefix = r.taken[..j].to_vec();
                prefix.push(o.clone());
                let c = self.run(t, mover, m, &prefix)?;
                self.node(t, mover, m, &c, j + 1, g, d)?
            };
            if acc.feed(p) {
                break;
            }
        }
        Ok(acc.result())
    }

    // ---- the line -----------------------------------------------------------------------------------------

    fn walk(
        &mut self,
        t: &FxTable,
        g: i32,
        refute: Option<i32>,
        out: &mut Vec<StressStep>,
        they_pass: bool,
    ) -> Found<Option<FxTable>> {
        let mut cur = t.clone();
        let mut window = true;
        let mut d = 0;
        loop {
            if d > self.set.depth {
                return Ok(None);
            }
            let open = fx_rules::open(&cur);
            if open && cur.state.phase == DuelPhase::End {
                return Ok(Some(cur));
            }
            let theirs = if window && open { self.their_quick(&cur) } else { Vec::new() };
            if !theirs.is_empty() {
                let mut chosen: Option<FxMove> = None;
                if let (false, Some(r)) = (they_pass, refute) {
                    for m in &theirs {
                        if self.mv(&cur, THEM, m, r, d)? == Some(Proof::No) {
                            chosen = Some(m.clone());
                            break;
                        }
                    }
                }
                let Some(m) = chosen else {
                    window = false;
                    continue;
                };
                match self.step(&cur, THEM, &m, g, refute, d, out)? {
                    Some(next) => cur = next,
                    None => return Ok(None),
                }
            } else if fx_engine::next(&cur) == YOU {
                let ways = self.yours(&cur, open);
                let mut keeping: Vec<(FxMove, FxTable)> = Vec::new();
                for (m, from) in ways {
                    if self.mv(&from, YOU, &m, g, d)? == Some(Proof::Yes) {
                        keeping.push((m, from));
                    }
                }
                let pick = if keeping.is_empty() {
                    let mut found: Option<(FxMove, FxTable)> = None;
                    for (m, from) in self.yours(&cur, open) {
                        if self.mv(&from, YOU, &m, 0, d)?.is_some() {
                            found = Some((m, from));
                            break;
                        }
                    }
                    found
                } else {
                    let mut scored: Vec<Option<i32>> = Vec::new();
                    if keeping.len() > 1 {
                        for (m, from) in &keeping {
                            let r = self.run(from, YOU, m, &[])?;
                            scored.push(self.move_best(from, YOU, m, &r, 0, g, d)?);
                        }
                    }
                    Some(keeping.swap_remove(best_of(&scored)))
                };
                let Some((m, from)) = pick else { return Ok(None) };
                match self.step(&from, YOU, &m, g, refute, d, out)? {
                    Some(next) => cur = next,
                    None => return Ok(None),
                }
            } else {
                let moves = map_moves::distinct(&cur, THEM, false, false);
                let mut chosen: Option<FxMove> = None;
                if let (false, Some(r)) = (they_pass, refute) {
                    for m in &moves {
                        if matches!(m, FxMove::Activate { .. }) && self.mv(&cur, THEM, m, r, d)? == Some(Proof::No) {
                            chosen = Some(m.clone());
                            break;
                        }
                    }
                }
                let m =
                    chosen.or_else(|| moves.iter().find(|m| **m == FxMove::Pass || **m == FxMove::Resolve).cloned());
                let Some(m) = m else { return Ok(None) };
                match self.step(&cur, THEM, &m, g, refute, d, out)? {
                    Some(next) => cur = next,
                    None => return Ok(None),
                }
            }
            window = true;
            d += 1;
        }
    }

    /// `step`: `m` by `mover` made on `t` with the answers the line chooses; the step kept in `out`.
    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        t: &FxTable,
        mover: i32,
        m: &FxMove,
        g: i32,
        refute: Option<i32>,
        d: i32,
        out: &mut Vec<StressStep>,
    ) -> Found<Option<FxTable>> {
        let mut r = self.run(t, mover, m, &[])?;
        let mut j = 0;
        while j < r.taken.len() {
            let at = i32::try_from(j).expect("a few choices");
            if at > r.cut {
                return Ok(None);
            }
            let maker = r.makers[j];
            let mut cands: Vec<Run> = Vec::new();
            for o in &r.alts[j] {
                if *o == r.taken[j] && at != r.cut {
                    cands.push(r.clone());
                } else if *o == r.taken[j] {
                } else {
                    let mut prefix = r.taken[..j].to_vec();
                    prefix.push(o.clone());
                    cands.push(self.run(t, mover, m, &prefix)?);
                }
            }
            let mut chosen: Option<Run> = None;
            if maker == YOU {
                let mut keeping: Vec<Run> = Vec::new();
                for c in cands {
                    if self.node(t, mover, m, &c, j + 1, g, d)? == Some(Proof::Yes) {
                        keeping.push(c);
                    }
                }
                if !keeping.is_empty() {
                    let mut scored: Vec<Option<i32>> = Vec::new();
                    if keeping.len() > 1 {
                        for c in &keeping {
                            scored.push(self.move_best(t, mover, m, c, j + 1, g, d)?);
                        }
                    }
                    chosen = Some(keeping.swap_remove(best_of(&scored)));
                }
            } else {
                for c in cands {
                    let ok = match refute {
                        None => true,
                        Some(rf) => self.node(t, mover, m, &c, j + 1, rf, d)? == Some(Proof::No),
                    };
                    if ok {
                        chosen = Some(c);
                        break;
                    }
                }
            }
            if chosen.is_none() {
                for o in &r.alts[j] {
                    let cand = if *o == r.taken[j] && at != r.cut {
                        Some(r.clone())
                    } else if *o == r.taken[j] {
                        None
                    } else {
                        let mut prefix = r.taken[..j].to_vec();
                        prefix.push(o.clone());
                        Some(self.run(t, mover, m, &prefix)?)
                    };
                    if let Some(c) = cand
                        && self.node(t, mover, m, &c, j + 1, 0, d)?.is_some()
                    {
                        chosen = Some(c);
                        break;
                    }
                }
            }
            let Some(c) = chosen else { return Ok(None) };
            r = c;
            j += 1;
        }
        let Some(next) = r.next.clone() else { return Ok(None) };
        let effect = if let FxMove::Activate { effect, .. } = m { effect.clone() } else { Word::default() }.to_string();
        out.push(StressStep { seat: mover, mv: m.clone(), answers: r.taken.clone(), card: card_of(t, m), effect });
        Ok(Some(next))
    }

    /// `passBest(t, g, d)`: the most seat 0 reaches from `t` when the other seat never uses its cards, keeping `g`.
    fn pass_best(&mut self, t: &FxTable, g: i32, d: i32) -> Found<Option<i32>> {
        if (self.set.cancelled)() {
            return Err(Stop);
        }
        let open = fx_rules::open(t);
        if open && t.state.phase == DuelPhase::End {
            return Ok(Some(self.value(t)));
        }
        if d > self.set.depth {
            return Ok(None);
        }
        let tk = TableKey::new(t, false).key();
        let key = Key { a: tk.a, b: tk.b, window: false };
        if let Some(known) = self.hopes.get(&key) {
            return Ok(*known);
        }
        self.hopes.insert(key, None);
        let r = if fx_engine::next(t) == YOU {
            let mut most: Option<i32> = None;
            for (m, from) in self.yours(t, open) {
                if self.mv(&from, YOU, &m, g, d)? == Some(Proof::Yes) {
                    let run = self.run(&from, YOU, &m, &[])?;
                    if let Some(v) = self.move_best(&from, YOU, &m, &run, 0, g, d)? {
                        most = Some(most.map_or(v, |x| x.max(v)));
                    }
                }
            }
            most
        } else {
            match map_moves::distinct(t, THEM, false, false)
                .into_iter()
                .find(|m| *m == FxMove::Pass || *m == FxMove::Resolve)
            {
                Some(m) => {
                    let run = self.run(t, THEM, &m, &[])?;
                    self.move_best(t, THEM, &m, &run, 0, g, d)?
                }
                None => None,
            }
        };
        self.hopes.insert(key, r);
        Ok(r)
    }

    #[allow(clippy::too_many_arguments)]
    fn move_best(
        &mut self,
        t: &FxTable,
        mover: i32,
        m: &FxMove,
        r: &Run,
        j: usize,
        g: i32,
        d: i32,
    ) -> Found<Option<i32>> {
        let at = i32::try_from(j).expect("a few choices");
        if at > r.cut {
            return Ok(None);
        }
        if j == r.taken.len() {
            return match &r.next {
                Some(next) => self.pass_best(next, g, d + 1),
                None => Ok(None),
            };
        }
        let mut values: Vec<i32> = Vec::new();
        for o in &r.alts[j] {
            let c = if *o == r.taken[j] {
                if at == r.cut { None } else { Some(r.clone()) }
            } else {
                let mut prefix = r.taken[..j].to_vec();
                prefix.push(o.clone());
                Some(self.run(t, mover, m, &prefix)?)
            };
            let Some(c) = c else { continue };
            if r.makers[j] == YOU && self.node(t, mover, m, &c, j + 1, g, d)? != Some(Proof::Yes) {
                continue;
            }
            if let Some(v) = self.move_best(t, mover, m, &c, j + 1, g, d)? {
                values.push(v);
            }
        }
        Ok(if r.makers[j] == YOU { values.into_iter().max() } else { values.into_iter().min() })
    }

    // ---- through ------------------------------------------------------------------------------------------

    /// `valueAfter(t, m, cap)`: what seat 0 can still guarantee after the other seat makes `m`, tested from `cap` down.
    fn value_after(&mut self, t: &FxTable, m: &FxMove, cap: Option<i32>) -> Found<Option<(i32, bool)>> {
        let top = match cap {
            Some(c) => c,
            None => self.value(t) + MAX_GAIN,
        };
        let mut g = top;
        let mut complete = true;
        while g > 0 {
            match self.mv(t, THEM, m, g, 0)? {
                Some(Proof::Yes) => return Ok(Some((g, complete))),
                Some(Proof::Unknown) => {
                    complete = false;
                    g -= 1;
                }
                Some(Proof::No) => g -= 1,
                None => return Ok(None),
            }
        }
        Ok(Some((0, complete)))
    }

    // ---- the engine ---------------------------------------------------------------------------------------

    fn run(&mut self, t: &FxTable, mover: i32, m: &FxMove, prefix: &[Vec<i32>]) -> Found<Run> {
        if self.spent >= self.limit || (self.set.cancelled)() {
            return Err(Stop);
        }
        self.spent += 1;
        let kit = self.kit;
        let mut tape = Tape::new(t, kit, mover, &mut self.options, prefix);
        let p = fx_engine::play(t, mover, m, &mut tape);
        let Tape { taken, alts, makers, cut, violated, .. } = tape;
        let next = match p {
            FxPlay::Done(done) if !violated => Some(FxTable { state: done.state, fx: Rc::new(done.fx), ..t.clone() }),
            _ => None,
        };
        Ok(Run { taken, alts, makers, cut, next })
    }

    /// Plays `m` with `answers` as given; none when it is not made.
    fn play(&mut self, t: &FxTable, seat: i32, m: &FxMove, answers: &[Vec<i32>]) -> Found<Option<FxTable>> {
        if self.spent >= self.limit || (self.set.cancelled)() {
            return Err(Stop);
        }
        self.spent += 1;
        let mut queue = Queue { answers, i: 0 };
        Ok(match fx_engine::play(t, seat, m, &mut queue) {
            FxPlay::Done(done) => Some(FxTable { state: done.state, fx: Rc::new(done.fx), ..t.clone() }),
            _ => None,
        })
    }

    /// The measure of seat 0's board on `t`.
    fn value(&self, t: &FxTable) -> i32 {
        board_read::of(t, YOU, &self.fodder).get(&self.set.trait_).map_or(0, crate::layout::double_to_int)
    }
}

/// The first of the highest, as `maxByOrNull` keeps it; a missing value below every other. With one candidate nothing
/// was scored, and it is the one.
fn best_of(scored: &[Option<i32>]) -> usize {
    let mut best = 0;
    let value = |v: Option<i32>| v.unwrap_or(i32::MIN);
    for (i, v) in scored.iter().enumerate().skip(1) {
        if value(scored[best]) < value(*v) {
            best = i;
        }
    }
    best
}

/// An OR (`any`) or an AND over children, each a proof or none (the child cannot be made); `feed` says when it is
/// decided.
struct Gate {
    or: bool,
    any: bool,
    unknown: bool,
    decided: Option<Proof>,
}

impl Gate {
    fn new(or: bool) -> Self {
        Self { or, any: false, unknown: false, decided: None }
    }

    fn feed(&mut self, p: Option<Proof>) -> bool {
        match p {
            Some(Proof::Yes) if self.or => {
                self.decided = Some(Proof::Yes);
                true
            }
            Some(Proof::No) if !self.or => {
                self.decided = Some(Proof::No);
                true
            }
            Some(Proof::Unknown) => {
                self.unknown = true;
                self.any = true;
                false
            }
            Some(_) => {
                self.any = true;
                false
            }
            None => false,
        }
    }

    fn result(&self) -> Option<Proof> {
        if let Some(d) = self.decided {
            return Some(d);
        }
        if !self.any {
            None
        } else if self.unknown {
            Some(Proof::Unknown)
        } else if self.or {
            Some(Proof::No)
        } else {
            Some(Proof::Yes)
        }
    }
}

/// `uids` Set face-down before the End Phase, as the line's own end Set them.
fn sets(t: &FxTable, uids: &[i32]) -> Option<FxTable> {
    let mut s = t.state.clone();
    for u in uids {
        let zone = *s.free_zones(YOU, ZoneKind::Spell).ok()?.first()?;
        let mv = DuelAction::Move(action::Move {
            uid: *u,
            to: Place::Zone(zone),
            pos: Some(CardPosition::FaceDownDef),
            how: Some(Word::Known("set")),
            over: false,
        });
        s = rules::apply_all(&s, &[mv], Some(YOU)).ok()?.ok()?;
    }
    let mut fx = (*t.fx).clone();
    fx.set_cards.extend(uids.iter().copied());
    Some(FxTable { state: s, fx: Rc::new(fx), ..t.clone() })
}

fn card_of(t: &FxTable, m: &FxMove) -> Option<i32> {
    match m {
        FxMove::Activate { uid, .. } | FxMove::NormalSummon { uid, .. } | FxMove::Procedure { uid, .. } => t.code(*uid),
        _ => None,
    }
}

struct Queue<'a> {
    answers: &'a [Vec<i32>],
    i: usize,
}

impl Chooser for Queue<'_> {
    fn choose(&mut self, _: &Decision) -> Vec<i32> {
        let a = self.answers.get(self.i).cloned().unwrap_or_else(|| CANCEL.to_vec());
        self.i += 1;
        a
    }

    fn reads_words(&self) -> bool {
        false
    }
}

/// The tape: answers from the prefix, then each decision's first option; every decision's options and who made it.
struct Tape<'t, 'o> {
    t: &'t FxTable,
    key: TableKey<'t>,
    kit: &'t GoldfishKit,
    options: &'o mut Options,
    prefix: &'t [Vec<i32>],
    mover: i32,
    taken: Vec<Vec<i32>>,
    alts: Vec<Vec<Vec<i32>>>,
    makers: Vec<i32>,
    violated: bool,
    cut: i32,
}

impl<'t, 'o> Tape<'t, 'o> {
    fn new(t: &'t FxTable, kit: &'t GoldfishKit, mover: i32, options: &'o mut Options, prefix: &'t [Vec<i32>]) -> Self {
        Self {
            t,
            key: TableKey::new(t, false),
            kit,
            options,
            prefix,
            mover,
            taken: Vec::new(),
            alts: Vec::new(),
            makers: Vec::new(),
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
        self.makers.push(deciders::of(d, &self.t.state, self.mover));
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
