//! `core/duel/search/TurnSearch.kt`: a whole turn by search. The seat's Main Phase 1 by the engine, every move of its
//! written effects as the Mapper tries them (`MapMoves`), then from any open table the End Phase or the Battle Phase
//! planned whole (`BattlePlan`) and the End Phase after it, valued at the turn's end by a [`TurnValue`].
//!
//! The search counts engine moves, never time, so a budget cuts it at the same move on any device. Kotlin stops a
//! search by throwing (`Stop`); the port returns it ([`Stop`]) and leaves each table it was searching as Kotlin's
//! `finally` does. Kotlin's transposition table is a `HashMap` keyed by `TableKey` and is only looked up and counted,
//! so it is a hash map here too; the tables a battle's ends come to are keyed by the table's own equality, and a null
//! result is not kept there, as Kotlin's `getOrPut` keeps none.
//!
//! Parity lane: `search-turn`.

use std::rc::Rc;

use crate::board::board_card::DuelPhase;
use crate::duel::action::DuelAction;
use crate::duel::effects::fx_engine::{self, CANCEL, Chooser, Decision, FxMove, FxPlay};
use crate::duel::effects::fx_fold;
use crate::duel::effects::fx_rules;
use crate::duel::effects::fx_state::{FxState, FxTable};
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::effects::goldfish::table_key::{Key, Options, TableKey};
use crate::duel::log::DuelEntry;
use crate::duel::mapper::map_moves;
use crate::duel::mapper::map_search::{self, MovePrior};
use crate::duel::mapper::puzzle::board_goal::{self, BoardGoal};
use crate::duel::quick::{QuickMap, QuickSet};
use crate::duel::rules::{self, Outcome};
use crate::duel::state::DuelState;

use super::battle_plan::{self, Field, StateMap, Steps};
use super::deciders;
use super::turn_value::{Parts, TurnValue};

/// A search stopped: out of its budget, or cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stop;

/// `TurnStep`: one step of a turn's line.
#[derive(Debug, Clone, PartialEq)]
pub enum TurnStep {
    /// `Move`: a move of the engine's by `seat` with `answers`; `card` the card it is about (canonical).
    Move {
        /// `seat`.
        seat: i32,
        /// `move`.
        mv: FxMove,
        /// `answers`.
        answers: Vec<Vec<i32>>,
        /// `card`.
        card: Option<i32>,
    },
    /// `Sets`: the Traps and Quick-Plays Set before the End Phase.
    Sets(Vec<i32>),
    /// `Attack`: an attack and what battle made of it.
    Attack(battle_plan::Step),
}

/// `TurnResult`: the best whole turn the search found.
#[derive(Debug, Clone)]
pub struct TurnResult {
    /// `steps`.
    pub steps: Vec<TurnStep>,
    /// `value`.
    pub value: f64,
    /// `end`.
    pub end: Option<FxTable>,
    /// `parts`.
    pub parts: Option<Parts>,
    /// `complete`.
    pub complete: bool,
    /// `moves`: the engine moves spent.
    pub moves: i32,
    /// `positions`: the tables kept.
    pub positions: i32,
}

/// Whether both `seat` and whoever's turn it is sit at the table: a damaged duel may say that nobody goes first, or a third
/// (B1154), and then there is no turn to search.
fn seated(t: &FxTable, seat: i32) -> bool {
    t.state.seat(seat).is_ok() && t.state.seat(t.state.active).is_ok()
}

/// Whether triggers alone wait on `t`, with no chain standing: what a battle fought by hand leaves where it set one off.
fn waits(t: &FxTable) -> bool {
    t.state.chain.is_empty() && !t.fx.pending.is_empty()
}

/// Whether one of `seat`'s waits on it.
fn waits_for(t: &FxTable, seat: i32) -> bool {
    waits(t) && t.fx.pending.iter().any(|p| p.seat == seat)
}

/// `t` with those of `seat` let go, or of both, as the next move by hand lets them go.
fn let_go(t: &FxTable, seat: Option<i32>) -> FxTable {
    let mut fx = FxState::clone(&t.fx);
    fx.pending.retain(|p| seat.is_some_and(|seat| p.seat != seat));
    FxTable { fx: Rc::new(fx), ..t.clone() }
}

/// `Root`: one way on from a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Root {
    /// `Move`.
    Move(FxMove),
    /// `End`: the End Phase after Setting these.
    End(Vec<i32>),
    /// `Battle`: the Battle Phase planned whole.
    Battle,
    /// `LetGo`: the other seat lets the moment go.
    LetGo,
    /// `Attack`.
    Attack {
        /// `attacker`.
        attacker: i32,
        /// `target`: none, directly.
        target: Option<i32>,
    },
}

/// `TurnOption`: one way on and what it comes to for the turn player, with the line it was valued by.
#[derive(Debug, Clone)]
pub struct TurnOption {
    /// `root`.
    pub root: Root,
    /// `value`.
    pub value: f64,
    /// `steps`.
    pub steps: Vec<TurnStep>,
}

/// `DEFAULT_BUDGET`: engine moves for one turn.
pub const DEFAULT_BUDGET: i32 = 50_000;
/// `DEFAULT_DEPTH`.
pub const DEFAULT_DEPTH: i32 = 160;

#[derive(Clone)]
struct Best {
    value: f64,
    steps: Steps<TurnStep>,
    end: Option<FxTable>,
}

impl Best {
    fn after(step: TurnStep, b: Self) -> Self {
        Self { value: b.value, steps: b.steps.after(step), end: b.end }
    }
}

/// The positions a battle's plan may visit though its search's share is spent: with fewer, a way that fights last was valued by
/// battles never looked at, and fighting at once came before it.
const LEAST_POSITIONS: i32 = 50;

type Found = Result<Option<Best>, Stop>;

/// A way on, made when it is valued: Kotlin's lambdas.
#[derive(Clone)]
enum Way {
    /// Main Phase 2 from the Battle Phase, then on to the turn's end.
    Finish,
    /// An attack made by hand, the rest of the battle planned after it.
    Attack(battle_plan::Step),
    /// `move(t, mover, m)`.
    Move(i32, FxMove),
    /// The End Phase on the table its Sets make.
    End(Vec<i32>, FxTable, FxMove),
    /// The Battle Phase planned whole.
    Battle,
    /// The moment let go: the table searched as it is.
    LetGo,
}

/// `Run`: one make of a move, its answers, the answers each choice had, who made each, where it was refused.
struct Run {
    taken: Vec<Vec<i32>>,
    alts: Vec<Vec<Vec<i32>>>,
    makers: Vec<i32>,
    cut: i32,
    next: Option<FxTable>,
}

/// `TurnSearch`'s settings, as Kotlin's constructor takes them.
#[derive(Clone)]
pub struct Settings {
    /// `value`.
    pub value: TurnValue,
    /// `budget`.
    pub budget: i32,
    /// `depth`.
    pub depth: i32,
    /// `cancelled`.
    pub cancelled: Rc<dyn Fn() -> bool>,
    /// `answers`: the other seat answers with what it holds.
    pub answers: bool,
    /// `soft`: past its budget, an open table is valued as if the turn ended there.
    pub soft: bool,
    /// `hold`: the other seat cannot see the seat's hand, and keeps a live answer with this chance.
    pub hold: Option<f64>,
    /// `prior`: the order the turn player's moves are tried in.
    pub prior: Rc<dyn MovePrior>,
    /// The goal a puzzle's `GoalValue` values a turn's end by, in place of `value` alone (R4.4).
    pub goal: Option<Rc<BoardGoal>>,
    /// `bare`: [`TurnSearch::options`] weighs ending the turn with nothing Set as a way of its own (B174), where the search
    /// always Sets what it can: for a review of somebody who did.
    pub bare: bool,
}

impl Settings {
    /// `value.of(t, seat, fodder)`: a `GoalValue`'s when a goal is set, the plain value's otherwise.
    fn value_of(&self, t: &FxTable, seat: i32, fodder: &[i32]) -> f64 {
        match &self.goal {
            Some(g) => board_goal::goal_value(g, &self.value, t, seat, fodder),
            None => self.value.of_table(t, seat, fodder),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            value: TurnValue::default(),
            budget: DEFAULT_BUDGET,
            depth: DEFAULT_DEPTH,
            cancelled: Rc::new(|| false),
            answers: false,
            soft: false,
            hold: None,
            bare: false,
            prior: map_search::none(),
            goal: None,
        }
    }
}

/// `TurnSearch(kit, …)`.
pub struct TurnSearch<'k> {
    kit: &'k GoldfishKit,
    set: Settings,
    spent: i32,
    cut: bool,
    limit: i32,
    options: Options,
    /// Whether a search cut short keeps the best line it had (B175): never for a puzzle, whose answer is a proof or none.
    keeps: bool,
    /// It was cut short, and what goes up from here is the best of what was looked at, never kept as a table's own value.
    halted: bool,
    memo: QuickMap<(Key, bool), Best>,
    on_path: QuickSet<(Key, bool)>,
    seat: i32,
    fodder: Vec<i32>,
    active: Rc<dyn MovePrior>,
    refused: i32,
}

impl<'k> TurnSearch<'k> {
    /// `TurnSearch(kit, value, budget, depth, cancelled, answers, soft, hold, prior)`.
    #[must_use]
    pub fn new(kit: &'k GoldfishKit, set: Settings) -> Self {
        let limit = set.budget;
        Self {
            kit,
            set,
            spent: 0,
            cut: false,
            limit,
            options: Options::new(false),
            keeps: false,
            halted: false,
            memo: QuickMap::default(),
            on_path: QuickSet::default(),
            seat: 0,
            fodder: Vec::new(),
            active: map_search::none(),
            refused: 0,
        }
    }

    /// `spentMoves`: engine moves spent so far, over every call.
    #[must_use]
    pub fn spent_moves(&self) -> i32 {
        self.spent
    }

    /// `priorRefused`: tables where the prior's order was not the same moves.
    #[must_use]
    pub fn prior_refused(&self) -> i32 {
        self.refused
    }

    /// `complete`: everything asked so far was searched to its end.
    #[must_use]
    pub fn complete(&self) -> bool {
        !self.cut && !self.options.truncated
    }

    /// `search(t, seat, fodder)`: the best turn for `seat` from `t`. Cut short, the best it had found, or the turn ended where
    /// it is when nothing found is worth more.
    pub fn search(&mut self, t: &FxTable, seat: i32, fodder: &[i32]) -> TurnResult {
        self.seat = seat;
        self.fodder = fodder.to_vec();
        if !seated(t, seat) {
            return TurnResult {
                steps: Vec::new(),
                value: f64::NEG_INFINITY,
                end: None,
                parts: None,
                complete: false,
                moves: 0,
                positions: 0,
            };
        }
        self.active = self.set.prior.clone().at(t, seat);
        (self.keeps, self.halted) = (!self.set.answers, false);
        let found = self.dfs(t, 0, false);
        self.keeps = false;
        self.halted |= found.is_err();
        self.cut |= self.halted;
        let mut best = found.unwrap_or(None);
        if self.halted && !self.set.answers && fx_rules::open(t) {
            let as_it_is = self.set.value_of(t, seat, &self.fodder);
            if best.as_ref().is_none_or(|b| b.value <= as_it_is) {
                best = Some(Best { value: as_it_is, steps: Steps::none(), end: Some(t.clone()) });
            }
        }
        let end = best.as_ref().and_then(|b| b.end.clone());
        let parts = end.as_ref().map(|e| self.set.value.parts(e, seat, &self.fodder));
        TurnResult {
            steps: best.as_ref().map(|b| b.steps.to_vec()).unwrap_or_default(),
            value: best.as_ref().map_or(f64::NEG_INFINITY, |b| b.value),
            end,
            parts,
            complete: !self.cut && !self.options.truncated,
            moves: self.spent,
            positions: i32::try_from(self.memo.len()).expect("a count the size of an Int"),
        }
    }

    /// `options(t, seat, decider, fodder)`: every way `decider` may go on from `t` in `seat`'s turn, each valued for
    /// `seat`. A way the budget did not reach is left out.
    pub fn options(&mut self, t: &FxTable, seat: i32, decider: i32, fodder: &[i32]) -> Vec<TurnOption> {
        self.seat = seat;
        self.fodder = fodder.to_vec();
        if !seated(t, seat) {
            self.cut = true;
            return Vec::new();
        }
        self.active = self.set.prior.clone().at(t, seat);
        let mut out: Vec<TurnOption> = Vec::new();
        let mut listed: Vec<Root> = Vec::new();
        let tried = self.options_in(t, seat, decider, &mut out, &mut listed);
        if tried.is_err() {
            self.cut = true;
        }
        self.limit = self.set.budget;
        // Tried in the prior's order, given back in the engine's: a decision's ties go to the first way listed.
        if !self.active.none() && listed.len() > 1 {
            let at = |r: &Root| listed.iter().position(|x| x == r).unwrap_or(usize::MAX);
            out.sort_by_key(|o| at(&o.root));
        }
        out
    }

    fn options_in(
        &mut self,
        t: &FxTable,
        seat: i32,
        decider: i32,
        out: &mut Vec<TurnOption>,
        listed: &mut Vec<Root>,
    ) -> Result<(), Stop> {
        let open = fx_rules::open(t);
        // Where triggers alone wait, a second list: what is done by hand, by which they are let go.
        let mut after: Option<(FxTable, Vec<(Root, Way)>)> = None;
        let ways: Vec<(Root, Way)> = if decider == seat {
            if waits(t) {
                let gone = let_go(t, None);
                let by_hand =
                    |(_, way): &(Root, Way)| !matches!(way, Way::Move(_, m) if !matches!(m, FxMove::Phase(_)));
                let ways = self.ways(&gone, 0, true).into_iter().filter(by_hand).collect();
                after = Some((gone, ways));
            }
            let all = self.ways(t, 0, open);
            *listed = all.iter().map(|(r, _)| r.clone()).collect();
            self.tried(t, all, 0)
        } else if open {
            let mut ws: Vec<(Root, Way)> =
                self.their_quick(t).into_iter().map(|m| (Root::Move(m.clone()), Way::Move(decider, m))).collect();
            ws.push((Root::LetGo, Way::LetGo));
            ws
        } else {
            if waits_for(t, decider) && !t.fx.pending.iter().any(|p| p.seat == decider && p.mandatory) {
                after = Some((let_go(t, Some(decider)), vec![(Root::LetGo, Way::LetGo)]));
            }
            self.their_chain(t, decider).into_iter().map(|m| (Root::Move(m.clone()), Way::Move(decider, m))).collect()
        };
        let share = if self.set.soft {
            let n = ways.len() + after.as_ref().map_or(0, |(_, ways)| ways.len());
            ((self.set.budget - self.spent) / i32::try_from(n).expect("a few ways").max(1)).max(1)
        } else {
            0
        };
        let unset = Root::End(Vec::new());
        let ends = |(r, _): &(Root, Way)| matches!(r, Root::End(_));
        let bare = self.set.bare && decider == seat && ways.iter().any(ends) && !ways.iter().any(|(r, _)| *r == unset);
        let also = bare.then(|| (unset, Way::Move(seat, FxMove::Phase(DuelPhase::End))));
        let first = ways.into_iter().chain(also).map(|way| (t, way));
        let (gone, later) = after.unzip();
        let then = later.unwrap_or_default().into_iter().map(|way| (gone.as_ref().unwrap_or(t), way));
        for (t, (root, way)) in first.chain(then) {
            if self.set.soft {
                self.limit = self.spent + share;
            }
            if let Some(b) = self.way(t, way, 0)? {
                out.push(TurnOption { root, value: b.value, steps: b.steps.to_vec() });
            }
        }
        Ok(())
    }

    fn way(&mut self, t: &FxTable, way: Way, d: i32) -> Found {
        match way {
            Way::Finish => self.finish(t, d),
            Way::Attack(step) => {
                let Some(f) = self.folded(t, &step.actions) else { return Ok(None) };
                Ok(self.fought(&f, d)?.map(|b| Best::after(TurnStep::Attack(step), b)))
            }
            Way::Move(mover, m) => self.mv(t, mover, &m, d),
            Way::End(sets, table, m) => {
                let b = self.mv(&table, self.seat, &m, d)?;
                Ok(b.map(|b| if sets.is_empty() { b } else { Best::after(TurnStep::Sets(sets), b) }))
            }
            Way::Battle => self.battle(t, d),
            Way::LetGo => self.dfs(t, 0, false),
        }
    }

    fn dfs(&mut self, t: &FxTable, d: i32, window: bool) -> Found {
        if (self.set.cancelled)() {
            return Err(Stop);
        }
        let open = fx_rules::open(t);
        let phase = t.state.phase;
        if open && phase == DuelPhase::End {
            return Ok(Some(Best {
                value: self.set.value_of(t, self.seat, &self.fodder),
                steps: Steps::none(),
                end: Some(t.clone()),
            }));
        }
        // Past a soft search's share: the table as if the turn ended here, never kept as the table's own value.
        if self.set.soft && open && self.spent >= self.limit {
            self.cut = true;
            return Ok(Some(Best {
                value: self.set.value_of(t, self.seat, &self.fodder),
                steps: Steps::none(),
                end: Some(t.clone()),
            }));
        }
        let theirs = if self.set.answers && window && open { self.their_quick(t) } else { Vec::new() };
        let key = (TableKey::new(t, false).key(), !theirs.is_empty());
        if let Some(b) = self.memo.get(&key) {
            return Ok(Some(b.clone()));
        }
        if d >= self.set.depth || self.on_path.contains(&key) {
            self.cut = true;
            return Ok(None);
        }
        self.on_path.insert(key);
        let found = self.at(t, d, &theirs);
        self.on_path.remove(&key);
        let best = found?;
        if let Some(b) = best.as_ref().filter(|_| !self.halted) {
            self.memo.insert(key, b.clone());
        }
        Ok(best)
    }

    /// The body of `dfs`, between Kotlin's `try` and its `finally`.
    fn at(&mut self, t: &FxTable, d: i32, theirs: &[FxMove]) -> Found {
        let seat = self.seat;
        let mover = fx_engine::next(t);
        if waits(t) {
            return self.waited(t, d, |search, gone| search.dfs(gone, d, false));
        }
        if !theirs.is_empty() {
            // Their moment at an open table: each Quick Effect they hold, or letting it go, the worst for the seat.
            let mut uses = Vec::new();
            for m in theirs {
                uses.push(self.mv(t, 1 - seat, m, d)?);
            }
            let let_go = self.dfs(t, d, false)?;
            return Ok(self.answered(uses, let_go));
        }
        if mover != seat && self.set.answers {
            let ms = self.their_chain(t, mover);
            let mut uses = Vec::new();
            for m in ms.iter().filter(|m| matches!(m, FxMove::Activate { .. })) {
                uses.push(self.mv(t, mover, m, d)?);
            }
            let mut rest = Vec::new();
            for m in ms.iter().filter(|m| !matches!(m, FxMove::Activate { .. })) {
                rest.push(self.mv(t, mover, m, d)?);
            }
            let rest = worst(rest);
            return Ok(self.answered(uses, rest));
        }
        if mover != seat {
            // The other seat lets every moment go.
            let Some(m) = fx_engine::moves(t, mover).into_iter().find(|m| *m == FxMove::Pass || *m == FxMove::Resolve)
            else {
                return Ok(None);
            };
            let Some(next) = self.play(t, mover, &m, &[])? else { return Ok(None) };
            let step = TurnStep::Move { seat: mover, mv: m, answers: Vec::new(), card: None };
            return Ok(self.dfs(&next, d + 1, true)?.map(|b| Best::after(step, b)));
        }
        let open = fx_rules::open(t);
        let all = self.ways(t, d, open);
        let mut best: Option<Best> = None;
        for (_, way) in self.tried(t, all, d) {
            let got = match self.way(t, way, d) {
                Ok(got) => got,
                Err(_) if self.keeps && best.is_some() => {
                    self.halted = true;
                    None
                }
                Err(stop) => return Err(stop),
            };
            if let Some(g) = got
                && best.as_ref().is_none_or(|b| g.value > b.value)
            {
                best = Some(g);
            }
            if self.halted {
                break;
            }
        }
        Ok(best)
    }

    /// `tried(t, ways, d)`: `ways` in the order the prior tries their moves; `ways` itself when there is no prior,
    /// nothing to order, or the prior's order is not the same moves (refused, and counted).
    fn tried(&mut self, t: &FxTable, ways: Vec<(Root, Way)>, d: i32) -> Vec<(Root, Way)> {
        let p = self.active.clone();
        if p.none() || ways.len() < 2 || t.state.phase == DuelPhase::Battle {
            return ways;
        }
        let mut listed: Vec<FxMove> = Vec::new();
        for (root, _) in &ways {
            if let Some(m) = move_of(root)
                && !listed.contains(&m)
            {
                listed.push(m);
            }
        }
        if listed.len() < 2 {
            return ways;
        }
        let o = p.order(t, self.seat, &listed, d);
        let same =
            o.len() == listed.len() && o.iter().all(|m| listed.contains(m)) && listed.iter().all(|m| o.contains(m));
        if !same {
            self.refused += 1;
            return ways;
        }
        let rank = |r: &Root| move_of(r).and_then(|m| o.iter().position(|x| *x == m)).unwrap_or(usize::MAX);
        let mut sorted = ways;
        sorted.sort_by_key(|(r, _)| rank(r));
        sorted
    }

    /// The seat's ways on from `t`: its moves, an End Phase per way of Setting, the Battle Phase.
    fn ways(&mut self, t: &FxTable, d: i32, open: bool) -> Vec<(Root, Way)> {
        let _ = d;
        let seat = self.seat;
        let mut out: Vec<(Root, Way)> = Vec::new();
        // In the Battle Phase: Main 2 first, so an attack that changes nothing is not made; then each attack the rules
        // allow, the rest planned whole after it.
        if open && t.state.phase == DuelPhase::Battle {
            out.push((Root::Move(FxMove::Phase(DuelPhase::Main2)), Way::Finish));
            for step in battle_plan::attacks_now(&t.state, seat, &self.kit.catalog) {
                out.push((
                    Root::Attack { attacker: step.attack.attacker, target: step.attack.target },
                    Way::Attack(step),
                ));
            }
            return out;
        }
        let main2 = t.state.phase == DuelPhase::Main2;
        for m in map_moves::distinct(t, seat, open, false) {
            let end = m == FxMove::Phase(DuelPhase::End);
            if main2 && !end {
                continue;
            }
            if end {
                let ways = map_moves::set_choices(t, self.kit, seat);
                if ways.cut {
                    self.cut = true;
                }
                for (sets, table) in ways.ways {
                    out.push((Root::End(sets.clone()), Way::End(sets, table, m.clone())));
                }
            } else {
                out.push((Root::Move(m.clone()), Way::Move(seat, m)));
            }
        }
        if open
            && t.state.phase == DuelPhase::Main1
            && fx_rules::phase_refusal(&t.state, DuelPhase::Battle, t.state.chain.is_empty()).is_none()
        {
            out.push((Root::Battle, Way::Battle));
        }
        out
    }

    /// `answered(uses, letGo)`: the other seat's moment, the worst for the seat knowing everything; not seeing the
    /// seat's hand, its worst answer with chance 1 − hold, the moment let go otherwise, the likelier line kept.
    fn answered(&self, uses: Vec<Option<Best>>, let_go: Option<Best>) -> Option<Best> {
        let Some(h) = self.set.hold else {
            let mut all = uses;
            all.push(let_go);
            return worst(all);
        };
        let Some(answer) = worst(uses) else { return let_go };
        let Some(let_go) = let_go else { return Some(answer) };
        let value = (1.0 - h) * answer.value + h * let_go.value;
        let line = if h < 0.5 { answer } else { let_go };
        Some(Best { value, steps: line.steps, end: line.end })
    }

    /// `theirQuick(t)`: the other seat's Quick Effects at an open table now, never an inert card's.
    fn their_quick(&self, t: &FxTable) -> Vec<FxMove> {
        map_moves::distinct(t, 1 - self.seat, false, false)
            .into_iter()
            .filter(|m| matches!(m, FxMove::Activate { uid, .. } if !self.kit.inert_uid(*uid, t)))
            .collect()
    }

    /// `theirChain(t, mover)`: `mover`'s moves at a chain's priority: answer it, pass, or resolve.
    fn their_chain(&self, t: &FxTable, mover: i32) -> Vec<FxMove> {
        map_moves::distinct(t, mover, false, false)
            .into_iter()
            .filter(|m| match m {
                FxMove::Activate { uid, .. } => !self.kit.inert_uid(*uid, t),
                FxMove::Pass | FxMove::Resolve => true,
                _ => false,
            })
            .collect()
    }

    /// `move(t, mover, m, d)`: every way `m` can be made, the seat's answers the best for it, the other's the worst.
    fn mv(&mut self, t: &FxTable, mover: i32, m: &FxMove, d: i32) -> Found {
        let r = self.run(t, mover, m, &[])?;
        self.node(t, mover, m, &Rc::new(r), 0, d)
    }

    #[allow(clippy::many_single_char_names)] // Kotlin's own short names: the table, the move, the run, the choice.
    fn node(&mut self, t: &FxTable, mover: i32, m: &FxMove, r: &Rc<Run>, j: usize, d: i32) -> Found {
        let at = i32::try_from(j).expect("a few choices");
        if at > r.cut {
            return Ok(None);
        }
        if j == r.taken.len() {
            let Some(next) = r.next.clone() else { return Ok(None) };
            let step = TurnStep::Move { seat: mover, mv: m.clone(), answers: r.taken.clone(), card: card_of(t, m) };
            return Ok(self.dfs(&next, d + 1, true)?.map(|b| Best::after(step, b)));
        }
        let mine = r.makers[j] == self.seat;
        let mut best: Option<Best> = None;
        for o in &r.alts[j] {
            let c: Option<Rc<Run>> = if *o == r.taken[j] {
                if at == r.cut { None } else { Some(r.clone()) }
            } else {
                let mut prefix = r.taken[..j].to_vec();
                prefix.push(o.clone());
                Some(Rc::new(self.run(t, mover, m, &prefix)?))
            };
            let Some(c) = c else { continue };
            let Some(b) = self.node(t, mover, m, &c, j + 1, d)? else { continue };
            let better = best.as_ref().is_none_or(|x| if mine { b.value > x.value } else { b.value < x.value });
            if better {
                best = Some(b);
            }
        }
        Ok(best)
    }

    /// The Battle Phase from `t`: entered, planned whole, then Main Phase 2's Sets and the End Phase.
    fn battle(&mut self, t: &FxTable, d: i32) -> Found {
        let enter = FxMove::Phase(DuelPhase::Battle);
        let Some(b) = self.play(t, self.seat, &enter, &[])? else { return Ok(None) };
        if !fx_rules::open(&b) {
            return Ok(None);
        }
        let step = TurnStep::Move { seat: self.seat, mv: enter, answers: Vec::new(), card: None };
        Ok(self.fought(&b, d)?.map(|x| Best::after(step, x)))
    }

    /// The rest of a Battle Phase from `b`, planned whole, then Main Phase 2's Sets and the End Phase.
    fn fought(&mut self, b: &FxTable, d: i32) -> Found {
        struct Fight<'s, 'k> {
            search: &'s mut TurnSearch<'k>,
            after: StateMap<(), Option<Best>>,
            d: i32,
        }
        impl Fight<'_, '_> {
            /// `rest(f)`: `after.getOrPut(f.state) { finish(f, d) }`, a null result never kept.
            fn rest(&mut self, f: &FxTable) -> Found {
                let hash = battle_plan::state_hash(&f.state);
                if let Some(Some(b)) = self.after.get(hash, &f.state, &()) {
                    return Ok(Some(b));
                }
                let got = self.search.finish(f, self.d)?;
                if got.is_some() {
                    self.after.put(hash, &f.state, (), got.clone());
                }
                Ok(got)
            }
        }
        impl Field<FxTable, Stop> for Fight<'_, '_> {
            fn state(&self, n: &FxTable) -> Rc<DuelState> {
                n.state.clone()
            }
            fn apply(&mut self, n: &FxTable, step: &battle_plan::Step) -> Result<Option<FxTable>, Stop> {
                // The turn goes on, so theirs were let go.
                let on = if waits(n) { &let_go(n, Some(1 - self.search.seat)) } else { n };
                Ok(self.search.folded(on, &step.actions))
            }
            fn value(&mut self, n: &FxTable) -> Result<f64, Stop> {
                Ok(self.rest(n)?.map_or(f64::NEG_INFINITY, |b| b.value))
            }
            fn answered(&mut self, n: &FxTable, best: f64) -> Result<f64, Stop> {
                let on = Best { value: best, steps: Steps::none(), end: None };
                Ok(self.search.met(n, self.d, Some(on))?.map_or(best, |b| b.value))
            }
        }
        let seat = self.seat;
        let kit = self.kit;
        // A position costs a move at least, so a soft search plans few more of them than its share has left.
        let left = if self.set.soft { self.limit.saturating_sub(self.spent).max(0) } else { i32::MAX };
        let most = battle_plan::MOST_POSITIONS.min(left.max(LEAST_POSITIONS));
        let mut fight = Fight { search: self, after: StateMap::new(), d };
        let plan = battle_plan::best_on(b.clone(), &mut fight, seat, &kit.catalog, most)?;
        let Some(rest) = fight.rest(&plan.end)? else { return Ok(None) };
        let steps = plan.steps.into_iter().rev().fold(rest.steps, |on, step| on.after(TurnStep::Attack(step)));
        Ok(Some(Best { value: plan.value, steps, end: rest.end }))
    }

    /// A table where triggers alone wait: each player uses theirs or lets them go, and the turn goes on from there by `on`. No turn
    /// went on from it at all, so an attack that set one off was no attack (B1808).
    fn waited(&mut self, t: &FxTable, d: i32, on: impl FnOnce(&mut Self, &FxTable) -> Found) -> Found {
        let best = self.used(t, d, on)?;
        self.met(t, d, best)
    }

    /// The seat's own: the best of using one and of letting all go.
    fn used(&mut self, t: &FxTable, d: i32, on: impl FnOnce(&mut Self, &FxTable) -> Found) -> Found {
        let mut best = on(self, &let_go(t, None))?;
        if waits_for(t, self.seat) && !self.past() {
            let mine = let_go(t, Some(1 - self.seat));
            for (_, way) in self.ways(&mine, d, false) {
                let used = self.way(&mine, way, d)?;
                if let Some(used) = used.filter(|used| best.as_ref().is_none_or(|b| used.value > b.value)) {
                    best = Some(used);
                }
            }
        }
        Ok(best)
    }

    /// The other player's: `best`, what comes of it where they let theirs go, against what comes of it where they use it.
    fn met(&mut self, t: &FxTable, d: i32, best: Option<Best>) -> Found {
        let other = 1 - self.seat;
        if !waits_for(t, other) || !self.set.answers || self.past() {
            return Ok(best);
        }
        let theirs = let_go(t, Some(self.seat));
        let mut uses = Vec::new();
        for m in self.their_quick(&theirs) {
            uses.push(self.mv(&theirs, other, &m, d)?);
        }
        let must = theirs.fx.pending.iter().any(|p| p.mandatory) && uses.iter().any(Option::is_some);
        Ok(if must { worst(uses) } else { self.answered(uses, best) })
    }

    /// Whether a soft search's share is spent.
    fn past(&self) -> bool {
        self.set.soft && self.spent >= self.limit
    }

    /// From the Battle Phase to Main Phase 2, then on to the turn's end.
    ///
    /// Past a soft search's share a battle's end is valued as it stands, as any open table is: one way with many battles to plan
    /// spent what all the others were to be weighed with, and they were left out, the turn's end with them (B1709). What the other
    /// player's triggers do to it is the plan's to weigh.
    fn finish(&mut self, f: &FxTable, d: i32) -> Found {
        if waits(f) {
            return self.used(f, d, |search, gone| search.finish(gone, d));
        }
        if !fx_rules::open(f) {
            return Ok(None);
        }
        if self.past() {
            self.cut = true;
            let value = self.set.value_of(f, self.seat, &self.fodder);
            return Ok(Some(Best { value, steps: Steps::none(), end: Some(f.clone()) }));
        }
        let m2 = FxMove::Phase(DuelPhase::Main2);
        let Some(next) = self.play(f, self.seat, &m2, &[])? else { return Ok(None) };
        let step = TurnStep::Move { seat: self.seat, mv: m2, answers: Vec::new(), card: None };
        Ok(self.dfs(&next, d + 2, true)?.map(|b| Best::after(step, b)))
    }

    /// `actions` made by hand on `t`, the engine's state folded as the log will fold them; none when one is refused.
    fn folded(&self, t: &FxTable, actions: &[DuelAction]) -> Option<FxTable> {
        let mut at = t.clone();
        for a in actions {
            let Ok(Outcome::Ok(next)) = rules::apply(&at.state, a, Some(self.seat)) else { return None };
            let entry =
                DuelEntry { i: 0, at: 0, seat: Some(self.seat), group: 0, action: a.clone(), by: None, fx: None };
            let fx = fx_fold::step(&at.fx, &at.state, &entry, &next, &at.book, &at.facts);
            at = FxTable { state: next, fx: Rc::new(fx), ..at };
        }
        Some(at)
    }

    /// The most engine moves this search makes: its budget, or twice it for a soft search resolving what stands.
    fn most(&self) -> i32 {
        if self.set.soft { self.set.budget.wrapping_mul(2) } else { self.set.budget }
    }

    fn run(&mut self, t: &FxTable, mover: i32, m: &FxMove, prefix: &[Vec<i32>]) -> Result<Run, Stop> {
        if self.spent >= self.most() || (self.set.cancelled)() {
            return Err(Stop);
        }
        self.spent += 1;
        let mut tape = Tape {
            t,
            key: TableKey::new(t, false),
            kit: self.kit,
            options: &mut self.options,
            prefix,
            mover,
            taken: Vec::new(),
            alts: Vec::new(),
            makers: Vec::new(),
            violated: false,
            cut: i32::MAX,
        };
        let p = fx_engine::play(t, mover, m, &mut tape);
        let next = match p {
            FxPlay::Done(done) if !tape.violated => Some(FxTable {
                state: done.state,
                fx: Rc::new(done.fx),
                book: t.book.clone(),
                facts: t.facts.clone(),
                seed: t.seed,
            }),
            _ => None,
        };
        Ok(Run { taken: tape.taken, alts: tape.alts, makers: tape.makers, cut: tape.cut, next })
    }

    fn play(&mut self, t: &FxTable, mover: i32, m: &FxMove, answers: &[Vec<i32>]) -> Result<Option<FxTable>, Stop> {
        if self.spent >= self.most() || (self.set.cancelled)() {
            return Err(Stop);
        }
        self.spent += 1;
        let mut queue = Queue { answers, i: 0 };
        Ok(match fx_engine::play(t, mover, m, &mut queue) {
            FxPlay::Done(done) => Some(FxTable {
                state: done.state,
                fx: Rc::new(done.fx),
                book: t.book.clone(),
                facts: t.facts.clone(),
                seed: t.seed,
            }),
            _ => None,
        })
    }
}

/// The lowest of `bs` for the seat, the first of equals: the other seat's choice.
fn worst(bs: Vec<Option<Best>>) -> Option<Best> {
    let mut out: Option<Best> = None;
    for b in bs.into_iter().flatten() {
        if out.as_ref().is_none_or(|o| b.value < o.value) {
            out = Some(b);
        }
    }
    out
}

/// The engine's move a way on is made by: its own, or the End Phase for a way of Setting; none for the Battle Phase.
fn move_of(root: &Root) -> Option<FxMove> {
    match root {
        Root::Move(m) => Some(m.clone()),
        Root::End(_) => Some(FxMove::Phase(DuelPhase::End)),
        _ => None,
    }
}

fn card_of(t: &FxTable, m: &FxMove) -> Option<i32> {
    match m {
        FxMove::Activate { uid, .. } | FxMove::NormalSummon { uid, .. } | FxMove::Procedure { uid, .. } => t.code(*uid),
        _ => None,
    }
}

/// Answers from a list in turn, then cancels.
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

/// `Tape`: a move made with the answers of `prefix`, then each choice's first answer, every choice noted.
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

impl Tape<'_, '_> {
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
