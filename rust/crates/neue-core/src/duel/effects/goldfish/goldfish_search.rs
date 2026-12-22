//! `core/duel/effects/goldfish/GoldfishSearch.kt`: a hand's search for its end board, depth first over the engine's own
//! moves, each table once; the cards Set before the turn ends (`EndSets`); and a line's steps, one move each, with the
//! cards whose written effect it used.
//!
//! Parity lanes: `goldfish-run`, `mapper-run` (the steps).

use std::cmp::Reverse;
use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::effects::card_script::{CardType, FxTag};
use crate::duel::effects::fx_engine::{self, Done, FxMove, FxPlay};
use crate::duel::effects::fx_rules;
use crate::duel::effects::fx_state::FxTable;
use crate::duel::mapper::map_search::{Tape, push_alternatives};
use crate::duel::quick::{QuickMap, QuickSet};
use crate::duel::rules;
use crate::duel::state::ZoneKind;
use crate::duel::word::Word;
use crate::kotlin;

use super::end_board::{self, BoardCond, EndBoard};
use super::goldfish_result::HandEnd;
use super::kit::GoldfishKit;
use super::table_key::{Key, Options, TableKey};

/// `GoldfishSearch.DEFAULT_DEPTH`.
pub const DEFAULT_DEPTH: i32 = 60;
/// `GoldfishSearch.DEFAULT_BUDGET`.
pub const DEFAULT_BUDGET: i32 = 20_000;

/// `LineStep`: `seat` made `mv`, its choices answered with `answers` in the order they were asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineStep {
    /// `seat`.
    pub seat: i32,
    /// `move`.
    pub mv: FxMove,
    /// `answers`.
    pub answers: Vec<Vec<i32>>,
    /// `card`: the canonical passcode of the card the move is about; none for a pass or a phase.
    pub card: Option<i32>,
    /// `touched`: cards played as inert this move moved, canonical, in the order met.
    pub touched: Vec<i32>,
    /// `effects`: the cards whose written effect or procedure the move used, canonical, in the order met.
    pub effects: Vec<i32>,
}

/// `usedBy(p, before, after, kit)`: the cards `p`'s tags say were activated or summoned by procedure, canonical, read
/// on `after` else `before`, each once in the order met.
#[must_use]
pub fn used_by(p: &Done, before: &FxTable, after: &FxTable, kit: &GoldfishKit) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for tag in &p.tags {
        if tag.part != FxTag::ACTIVATE && tag.part != FxTag::PROC {
            continue;
        }
        if let Some(c) = after.code(tag.uid).or_else(|| before.code(tag.uid)).map(|c| kit.canonical(c))
            && !out.contains(&c)
        {
            out.push(c);
        }
    }
    out
}

/// The canonical passcode of the card a move is about; none for a pass or a phase.
pub(crate) fn card_of(t: &FxTable, m: &FxMove) -> Option<i32> {
    match m {
        FxMove::Activate { uid, .. } | FxMove::NormalSummon { uid, .. } | FxMove::Procedure { uid, .. } => t.code(*uid),
        FxMove::Phase(_) | FxMove::Pass | FxMove::Resolve => None,
    }
}

/// The cards played as inert a move's actions moved, canonical, each once in the order met.
pub(crate) fn touched(p: &Done, t: &FxTable, kit: &GoldfishKit) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for a in &p.actions {
        let DuelAction::Move(m) = a else { continue };
        if kit.inert_uid(m.uid, t)
            && let Some(c) = t.code(m.uid)
            && !out.contains(&c)
        {
            out.push(c);
        }
    }
    out
}

/// `GoldfishSearch.Found`: how the hand ended, the line that got there, the cards Set at its end, and the end board.
#[derive(Debug, Clone)]
pub struct Found {
    /// `end`.
    pub end: HandEnd,
    /// `line`.
    pub line: Vec<LineStep>,
    /// `sets`: the cards Set before the End Phase.
    pub sets: Vec<i32>,
    /// `moves`: engine moves spent.
    pub moves: i32,
    /// `board`.
    pub board: Option<FxTable>,
}

impl Found {
    /// `Found(end, line, moves = moves)`.
    #[must_use]
    pub fn new(end: HandEnd, line: Vec<LineStep>, moves: i32) -> Self {
        Self { end, line, sets: Vec::new(), moves, board: None }
    }
}

/// What bounds a search, and what the deck's scripts make it mind.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy)]
pub struct Bounds<'a> {
    /// `budget`: engine moves.
    pub budget: i32,
    /// `depth`.
    pub depth: i32,
    /// `ordered`: a script reads the Deck's order.
    pub ordered: bool,
    /// `zonesMatter`.
    pub zones_matter: bool,
    /// `endTriggers`.
    pub end_triggers: bool,
    /// `finishOnly`: only what ends the turn.
    pub finish_only: bool,
    /// `cancelled`.
    pub cancelled: &'a dyn Fn() -> bool,
}

/// The search's bounds spent, or a stop asked for.
#[derive(Debug, Clone, Copy)]
struct Stop;

/// `GoldfishSearch`.
pub struct GoldfishSearch<'a> {
    target: &'a EndBoard,
    kit: &'a GoldfishKit,
    set: Bounds<'a>,
    spent: i32,
    options: Options,
    seen: QuickMap<Key, i32>,
    path: Vec<LineStep>,
    found: Option<Found>,
}

struct Leaf {
    table: FxTable,
    key: Key,
    step: LineStep,
}

impl<'a> GoldfishSearch<'a> {
    /// `GoldfishSearch(target, kit, …)`.
    #[must_use]
    pub fn new(target: &'a EndBoard, kit: &'a GoldfishKit, set: Bounds<'a>) -> Self {
        Self {
            target,
            kit,
            set,
            spent: 0,
            options: Options::new(set.zones_matter),
            seen: QuickMap::default(),
            path: Vec::new(),
            found: None,
        }
    }

    /// `search(t)`: a line from `t` to the target, no line when every way was tried, else undecided.
    #[must_use]
    pub fn search(mut self, t: &FxTable) -> Found {
        let key = TableKey::new(t, self.set.ordered).key();
        let stopped = self.dfs(t, key, 0).is_err();
        if !stopped && let Some(found) = self.found {
            return found;
        }
        let end = if stopped || self.options.truncated { HandEnd::Undecided } else { HandEnd::NoLine };
        Found::new(end, Vec::new(), self.spent)
    }

    /// Whether a line was found from `t`, whose key is `key` (a move's leaves were told apart by it already).
    fn dfs(&mut self, t: &FxTable, key: Key, d: i32) -> Result<bool, Stop> {
        if (self.set.cancelled)() {
            return Err(Stop);
        }
        if self.seen.get(&key).is_some_and(|before| *before <= d) {
            return Ok(false);
        }
        self.seen.insert(key, d);
        let open = fx_rules::open(t);
        if open && t.state.phase == DuelPhase::End {
            let Some((sets, board)) = end_sets(t, self.target, self.kit) else { return Ok(false) };
            let line = self.path.clone();
            self.found = Some(Found { end: HandEnd::Reached, line, sets, moves: self.spent, board: Some(board) });
            return Ok(true);
        }
        if d >= self.set.depth {
            return Ok(false);
        }
        let seat = fx_engine::next(t);
        for m in self.moves(t, seat, open) {
            for leaf in self.leaves(t, seat, &m)? {
                self.path.push(leaf.step);
                if self.dfs(&leaf.table, leaf.key, d + 1)? {
                    return Ok(true);
                }
                self.path.pop();
            }
        }
        Ok(false)
    }

    /// `ordered(t, seat, open)`: the moves worth trying, each once, the end of the turn first when the board is met.
    fn moves(&self, t: &FxTable, seat: i32, open: bool) -> Vec<FxMove> {
        let key = TableKey::new(t, self.set.ordered);
        let mut sorted: Vec<(i32, String, FxMove)> = Vec::new();
        let mut end: Option<FxMove> = None;
        for m in fx_engine::moves(t, seat) {
            let owed = |uid: i32, effect: &str| t.fx.pending.iter().any(|p| p.uid == uid && p.effect == *effect);
            let finishes = match &m {
                FxMove::Pass | FxMove::Resolve | FxMove::Phase(DuelPhase::End) => true,
                FxMove::Activate { uid, effect } => owed(*uid, effect),
                _ => false,
            };
            if self.set.finish_only && !finishes {
                continue;
            }
            let (rank, k) = match &m {
                FxMove::Resolve => (0, "r".to_string()),
                FxMove::Pass => (1, "x".to_string()),
                FxMove::Procedure { uid, proc } => (2, format!("{}:{proc}", key.token(*uid))),
                FxMove::NormalSummon { uid, set } => (if *set { 5 } else { 3 }, format!("{}:{set}", key.token(*uid))),
                FxMove::Activate { uid, effect } => (4, format!("{}:{effect}", key.token(*uid))),
                FxMove::Phase(to) => {
                    if *to == DuelPhase::End {
                        end = Some(m);
                    }
                    continue;
                }
            };
            if !sorted.iter().any(|(r, o, _)| *r == rank && *o == k) {
                sorted.push((rank, k, m));
            }
        }
        sorted.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| kotlin::compare(&a.1, &b.1)));
        let mut rest: Vec<FxMove> = sorted.into_iter().map(|(_, _, m)| m).collect();
        let Some(end) = end.filter(|_| open) else { return rest };
        if end_sets(t, self.target, self.kit).is_some() {
            rest.insert(0, end);
        } else if rest.is_empty() || self.set.end_triggers || self.set.finish_only {
            rest.push(end);
        }
        rest
    }

    /// `leaves(t, seat, m)`: every way `m` can be made on `t`, one per table it leads to, the nearest to the target
    /// first.
    fn leaves(&mut self, t: &FxTable, seat: i32, m: &FxMove) -> Result<Vec<Leaf>, Stop> {
        let mut out: Vec<(usize, Leaf)> = Vec::new();
        let mut keys: QuickSet<Key> = QuickSet::default();
        let mut stack: Vec<Vec<Vec<i32>>> = vec![Vec::new()];
        while let Some(prefix) = stack.pop() {
            if self.spent >= self.set.budget || (self.set.cancelled)() {
                return Err(Stop);
            }
            let mut tape = Tape::new(t, self.kit, self.set.ordered, &mut self.options, &prefix);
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
            let step = LineStep {
                seat,
                mv: m.clone(),
                answers: taken,
                card: card_of(t, m),
                touched: touched(&done, t, self.kit),
                effects: used_by(&done, t, &next, self.kit),
            };
            let hand = next.state.seat(0).expect("a seat of the table").hand.len();
            let score = end_board::met(&next, 0, self.target) * 10_000 + (end_board::field(&next, 0).len() + hand) * 10;
            out.push((score, Leaf { table: next, key, step }));
        }
        out.sort_by_key(|(score, _)| Reverse(*score));
        Ok(out.into_iter().map(|(_, l)| l).collect())
    }
}

/// `EndSets.MOST`: ways to Set tried before the search gives up on them.
const MOST_SETS: usize = 64;

/// `EndSets.best(t, target, kit)`: the fewest cards Set from the hand that meet the target on `t`, and the table after;
/// none when no way does.
pub(crate) fn end_sets(t: &FxTable, target: &EndBoard, kit: &GoldfishKit) -> Option<(Vec<i32>, FxTable)> {
    if end_board::meets(t, 0, target) {
        return Some((Vec::new(), t.clone()));
    }
    if !target.all.iter().any(sets_help) {
        return None;
    }
    let free = t.state.free_zones(0, ZoneKind::Spell).expect("a seat of the table");
    if free.is_empty() {
        return None;
    }
    let key = TableKey::new(t, false);
    let mut settable: Vec<(String, Vec<i32>)> = Vec::new();
    for u in t.state.seat(0).expect("a seat of the table").hand.iter().copied() {
        let Some(c) = t.card(u) else { continue };
        let sets = c.type_ == CardType::Trap || (c.type_ == CardType::Spell && !c.is_spell_sub("Field"));
        if !sets || kit.inert_uid(u, t) {
            continue;
        }
        let k = key.token(u);
        match settable.iter_mut().find(|(o, _)| *o == k) {
            Some(g) => g.1.push(u),
            None => settable.push((k, vec![u])),
        }
    }
    settable.sort_by(|a, b| kotlin::compare(&a.0, &b.0));
    let groups: Vec<Vec<i32>> = settable.into_iter().map(|(_, g)| g).collect();
    let held: usize = groups.iter().map(Vec::len).sum();
    let mut tried = 0;
    for n in 1..=free.len().min(held) {
        let mut picks: Vec<Vec<i32>> = Vec::new();
        pick(&groups, n, 0, &mut Vec::new(), &mut picks);
        for p in picks {
            tried += 1;
            if tried > MOST_SETS {
                return None;
            }
            if let Some(next) = set_down(t, &p, &free)
                && end_board::meets(&next, 0, target)
            {
                return Some((p, next));
            }
        }
    }
    None
}

/// `uids` Set face-down from the hand into the first of the `free` zones; none when the table refuses.
pub(crate) fn set_down(t: &FxTable, uids: &[i32], free: &[action::Zone]) -> Option<FxTable> {
    let moves: Vec<DuelAction> = uids.iter().zip(free).map(|(u, z)| set_move(*u, *z)).collect();
    let state = rules::apply_all(&t.state, &moves, Some(0)).expect("moves the physics reads").ok()?;
    let mut fx = (*t.fx).clone();
    fx.set_cards.extend(uids.iter().copied());
    Some(FxTable { state, fx: Rc::new(fx), ..t.clone() })
}

/// A card Set face-down into `zone`.
pub(crate) fn set_move(uid: i32, zone: action::Zone) -> DuelAction {
    DuelAction::Move(action::Move {
        uid,
        to: Place::Zone(zone),
        pos: Some(CardPosition::FaceDownDef),
        how: Some(Word::Known("set")),
        over: false,
    })
}

fn sets_help(c: &BoardCond) -> bool {
    match c {
        BoardCond::SetCards(_) | BoardCond::Interruptions(_) => true,
        BoardCond::AnyOf(a) => a.any.iter().any(sets_help),
        _ => false,
    }
}

fn pick(groups: &[Vec<i32>], left: usize, from: usize, acc: &mut Vec<i32>, out: &mut Vec<Vec<i32>>) {
    if out.len() > MOST_SETS {
        return;
    }
    if left == 0 {
        out.push(acc.clone());
        return;
    }
    for (g, group) in groups.iter().enumerate().skip(from) {
        for k in (1..=left.min(group.len())).rev() {
            let n = acc.len();
            acc.extend_from_slice(&group[..k]);
            pick(groups, left - k, g + 1, acc, out);
            acc.truncate(n);
        }
    }
}
