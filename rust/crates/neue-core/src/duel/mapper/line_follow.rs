//! `core/duel/mapper/LineFollow.kt`: a written line followed card by card on the engine: every step made in its order by
//! the engine's own moves, only what has no choice in it between them, and the turn ended on the line's own board. What
//! falls short of any step, or of the board, is not followed; and neither is a line that leans on a card dealt beside
//! its needs, or goes only through a script with a warning open.
//!
//! Parity lane: `line-follow`.

use std::rc::Rc;

use crate::duel::action::{self, Place};
use crate::duel::effects::card_script::{Area, Filter, FxTag, Pick, Proc, ProcKind, Rel};
use crate::duel::effects::fx_engine::{self, Cards, Chooser, Decision, Done, FxMove, FxPlay};
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::fx_walk;
use crate::duel::effects::goldfish::deck::picks;
use crate::duel::effects::goldfish::end_board::{self, EndBoard};
use crate::duel::effects::goldfish::goldfish_result::HandEnd;
use crate::duel::effects::goldfish::goldfish_search::{
    self, Bounds, GoldfishSearch, LineStep, card_of, set_down, used_by,
};
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::effects::goldfish::table_key::{Key, Options, TableKey};
use crate::duel::log::{DuelHeader, SeatSetup};
use crate::duel::quick::{QuickMap, QuickSet};
use crate::duel::state::{PileKind, ZoneKind};

use super::map_deal::{MapDeal, deal, table_of};
use super::map_moves;
use super::map_search::{Tape, push_alternatives};
use crate::ai::playbook::line_read::{BoardCard, StepRead, Verb};

/// `LineFollow.BUDGET`.
pub const BUDGET: i32 = goldfish_search::DEFAULT_BUDGET;
/// `LineFollow.MOST_FILLERS`: moves no step names between two steps.
pub const MOST_FILLERS: i32 = 4;
/// `LineFollow.FINISH_DEPTH`: moves the turn's end may take.
pub const FINISH_DEPTH: i32 = 20;

/// `MapDeal.bare(main, extra, kit)`: the deal's hand alone, its fodder at the bottom of the Deck.
///
/// # Errors
///
/// A deal the deck cannot make, or the table refuses.
pub fn bare(d: &MapDeal, main: &[i32], extra: &[i32], kit: &GoldfishKit) -> Result<FxTable, String> {
    let mut deck = d.hand.clone();
    deck.extend(d.order(main)?.into_iter().skip(d.dealt().len()));
    deck.extend_from_slice(&d.fodder);
    let mut extra = extra.to_vec();
    extra.sort_unstable();
    let header = DuelHeader {
        id: format!("line-check-{}", d.seed),
        seed: d.seed,
        seats: vec![SeatSetup { main: deck, extra, ..SeatSetup::default() }, SeatSetup::default()],
        first: 0,
        solo: true,
        hand_size: 0,
        ..DuelHeader::default()
    };
    let g = deal(header, d.first, d.hand.len(), None, "the line check's deal was refused")?;
    Ok(table_of(&g, kit))
}

/// `LineFollow.Outcome`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// `reached`: every step made in order and the board met.
    pub reached: bool,
    /// `line`.
    pub line: Vec<LineStep>,
    /// `used`: the cards the line's moves were about or used the effect of.
    pub used: Vec<i32>,
    /// `warned`: the first way that got there only through these, whose warnings are open.
    pub warned: Vec<i32>,
    /// `furthest`: the most steps any way made.
    pub furthest: usize,
    /// `complete`: every way was searched.
    pub complete: bool,
    /// `moves`.
    pub moves: i32,
    /// `cut`: what cut it short.
    pub cut: Option<String>,
    /// `spare`: cards beside its needs it spent where any card would do.
    pub spare: usize,
    /// `leaned`: it got there only by a card beside its needs that an effect asked for by its kind.
    pub leaned: bool,
}

/// What a line is followed by: its steps and board as read, its bounds and the cards dealt beside its needs.
#[derive(Clone, Copy)]
pub struct Line<'a> {
    /// `kit`.
    pub kit: &'a GoldfishKit,
    /// `steps`.
    pub steps: &'a [StepRead],
    /// `target`: its board, but for what is Set.
    pub target: &'a EndBoard,
    /// `sets`: what is Set on it.
    pub sets: &'a [BoardCard],
    /// `budget`.
    pub budget: i32,
    /// `depth`.
    pub depth: i32,
    /// `ordered`.
    pub ordered: bool,
    /// `zonesMatter`.
    pub zones_matter: bool,
    /// `cancelled`.
    pub cancelled: &'a dyn Fn() -> bool,
    /// `fodder`: uids.
    pub fodder: &'a [i32],
}

#[derive(Debug, Clone, Copy)]
struct Stop;

/// A card a move brought to the field: how it was summoned, when it was, and the card whose effect brought it.
#[derive(Clone, Copy)]
struct Arrival {
    card: i32,
    kind: Option<ProcKind>,
    by: Option<i32>,
}

/// A move made one way: the table after it, the effects activated inside it, and the cards that came to the field.
struct Leaf {
    table: FxTable,
    key: Key,
    step: LineStep,
    inside: Vec<i32>,
    arrived: Vec<Arrival>,
    leaned: bool,
    spare: Vec<i32>,
}

/// A move of the way being tried, as the line keeps it.
struct Made {
    step: LineStep,
    leaned: bool,
    spare: Vec<i32>,
}

/// Where a search has been: the table, the step it was on, and the moves since it no step names.
type Spot = (Key, usize, i32);

struct Follow<'a> {
    of: Line<'a>,
    spent: i32,
    options: Options,
    seen: QuickMap<Spot, i32>,
    cut_keys: QuickSet<Spot>,
    finished: QuickSet<Key>,
    way: Vec<Made>,
    fodder_codes: Vec<i32>,
    leaned: bool,
    found_spare: usize,
    furthest: usize,
    finish_open: bool,
    found: Option<Vec<LineStep>>,
    found_used: Vec<i32>,
    warned: Option<Vec<i32>>,
}

/// Takes the first `x` out; whether there was one.
fn take_out(all: &mut Vec<i32>, x: i32) -> bool {
    let at = all.iter().position(|y| *y == x);
    if let Some(i) = at {
        all.remove(i);
    }
    at.is_some()
}

/// A card's arrival taken from these, for a step that says no kind of summon; for one that says Fusion or Ritual, the arrival
/// summoned so, of the card or made by its effect: a card that only reached the field was not Summoned that way.
fn spend(arrived: &mut Vec<Arrival>, card: i32, verb: Option<Verb>) -> bool {
    let kind = match verb {
        Some(Verb::Fusion) => Some(ProcKind::Fusion),
        Some(Verb::Ritual) => Some(ProcKind::Ritual),
        _ => None,
    };
    let at = arrived.iter().position(|a| match kind {
        None => a.card == card,
        Some(_) => a.kind == kind && (a.card == card || a.by == Some(card)),
    });
    if let Some(i) = at {
        arrived.remove(i);
    }
    at.is_some()
}

fn put(all: &mut Vec<i32>, x: i32) {
    if !all.contains(&x) {
        all.push(x);
    }
}

/// `LineFollow(…).follow(t)`.
#[must_use]
pub fn follow(of: Line<'_>, t: &FxTable) -> Outcome {
    let mut fodder_codes = Vec::new();
    for c in of.fodder.iter().filter_map(|u| t.code(*u)) {
        put(&mut fodder_codes, c);
    }
    let mut f = Follow {
        spent: 0,
        options: Options::new(of.zones_matter),
        seen: QuickMap::default(),
        cut_keys: QuickSet::default(),
        finished: QuickSet::default(),
        way: Vec::new(),
        fodder_codes,
        leaned: false,
        found_spare: 0,
        furthest: 0,
        finish_open: false,
        found: None,
        found_used: Vec::new(),
        warned: None,
        of,
    };
    let stopped = f.dfs(t, TableKey::new(t, of.ordered).key(), 0, 0, 0).is_err();
    let cut = if f.found.is_some() {
        None
    } else if stopped && (of.cancelled)() {
        Some("it was stopped (the time allowed ran out)".to_string())
    } else if stopped {
        Some(format!("it spent its {} engine moves", of.budget))
    } else if !f.cut_keys.is_empty() {
        Some(format!("a way ran past {} engine moves", of.depth))
    } else if f.options.truncated {
        Some("a choice had more answers than it tries".to_string())
    } else if f.finish_open {
        Some("the turn's end could not be searched to the end".to_string())
    } else {
        None
    };
    let reached = f.found.is_some();
    Outcome {
        reached,
        line: f.found.unwrap_or_default(),
        used: f.found_used,
        warned: f.warned.unwrap_or_default(),
        furthest: f.furthest,
        complete: cut.is_none(),
        moves: f.spent,
        cut,
        spare: f.found_spare,
        leaned: !reached && f.leaned,
    }
}

impl Follow<'_> {
    /// Whether the line was found from `t` (its key `key`), `i` steps made and `f` moves since that no step names.
    fn dfs(&mut self, t: &FxTable, key: Key, i: usize, f: i32, depth: i32) -> Result<bool, Stop> {
        if (self.of.cancelled)() {
            return Err(Stop);
        }
        self.furthest = self.furthest.max(i);
        let steps = self.of.steps;
        if i == steps.len() {
            return self.finish(t, key);
        }
        let spot = (key, i, f);
        if self.seen.get(&spot).is_some_and(|before| *before <= depth) {
            return Ok(false);
        }
        self.seen.insert(spot, depth);
        if depth >= self.of.depth {
            self.cut_keys.insert(spot);
            return Ok(false);
        }
        self.cut_keys.remove(&spot);
        let seat = fx_engine::next(t);
        for m in map_moves::distinct(t, seat, false, self.of.ordered) {
            if matches!(m, FxMove::Phase(_)) {
                continue;
            }
            let own = card_of(t, &m);
            // A card that Fusion or Ritual Summons is activated first, and its step is made as that resolves.
            let begins = own == Some(steps[i].card)
                && matches!(m, FxMove::Activate { .. })
                && matches!(steps[i].verb, Some(Verb::Fusion | Verb::Ritual));
            let fill = f < MOST_FILLERS && (begins || self.filler(t, &m, i));
            if !fill && own != Some(steps[i].card) {
                continue;
            }
            for leaf in self.leaves(t, seat, &m)? {
                let k = self.advance(i, &m, own, &leaf, t);
                self.way.push(Made { step: leaf.step, leaned: leaf.leaned, spare: leaf.spare });
                if k > i && self.dfs(&leaf.table, leaf.key, k, 0, depth + 1)? {
                    return Ok(true);
                }
                if fill && self.dfs(&leaf.table, leaf.key, i, f + 1, depth + 1)? {
                    return Ok(true);
                }
                self.way.pop();
            }
        }
        Ok(false)
    }

    /// Every step made: the turn ended by what has no choice in it, and the board judged.
    fn finish(&mut self, t: &FxTable, key: Key) -> Result<bool, Stop> {
        let of = self.of;
        if !self.finished.insert(key) {
            return Ok(false);
        }
        let set = Bounds {
            budget: (of.budget - self.spent).max(1),
            depth: FINISH_DEPTH,
            ordered: of.ordered,
            zones_matter: of.zones_matter,
            end_triggers: true,
            finish_only: true,
            cancelled: of.cancelled,
        };
        let end = GoldfishSearch::new(of.target, of.kit, set).search(t);
        self.spent += end.moves;
        match end.end {
            HandEnd::Reached => {}
            HandEnd::Undecided => {
                if (of.cancelled)() || self.spent >= of.budget {
                    return Err(Stop);
                }
                self.finish_open = true;
                return Ok(false);
            }
            HandEnd::NoLine => return Ok(false),
        }
        let Some(board) = end.board.and_then(|b| self.set_named(b)) else { return Ok(false) };
        if !end_board::meets(&board, 0, of.target) {
            return Ok(false);
        }
        // A card besides the needs spent where an effect asked for a kind of card is luck, never proof.
        let ended = self.spent_at_end(t, &end.line).filter(|_| !self.way.iter().any(|m| m.leaned));
        let Some(ended) = ended else {
            self.leaned = true;
            return Ok(false);
        };
        let line: Vec<LineStep> = self.way.iter().map(|m| m.step.clone()).chain(end.line).collect();
        let mut used: Vec<i32> = Vec::new();
        for c in line.iter().flat_map(|s| s.card.iter().chain(&s.effects)) {
            put(&mut used, *c);
        }
        let warns: Vec<i32> = used.iter().copied().filter(|c| !of.kit.trust.open_warnings(*c).is_empty()).collect();
        if !warns.is_empty() {
            self.warned.get_or_insert(warns);
            return Ok(false);
        }
        let mut spare: Vec<i32> = Vec::new();
        for u in self.way.iter().flat_map(|m| &m.spare).chain(&ended) {
            put(&mut spare, *u);
        }
        self.found = Some(line);
        self.found_used = used;
        self.found_spare = spare.len();
        Ok(true)
    }

    /// The cards besides the needs that the turn's end spends from `t`, where any card would do; none when one of them was asked
    /// for by its kind. The goldfish's search says which blanks its moves moved, never why, so those are made again.
    fn spent_at_end(&mut self, t: &FxTable, line: &[LineStep]) -> Option<Vec<i32>> {
        let mut out = Vec::new();
        if !line.iter().flat_map(|s| &s.touched).any(|c| self.fodder_codes.contains(c)) {
            return Some(out);
        }
        let mut cur = t.clone();
        for s in line {
            let tape = Tape::new(&cur, self.of.kit, self.of.ordered, &mut self.options, &s.answers);
            let mut leaning = Leaning { tape, t: &cur, fodder: self.of.fodder, leaned: false };
            let FxPlay::Done(done) = fx_engine::play(&cur, s.seat, &s.mv, &mut leaning) else { return None };
            // Only the very same play tells: one that refused an answer, or asked more or less than was answered, is another.
            let same = !leaning.tape.violated && leaning.tape.taken.len() == s.answers.len();
            if leaning.leaned || !same {
                return None;
            }
            spares(&done, self.of.fodder, &mut out);
            cur = FxTable { state: done.state.clone(), fx: Rc::new(done.fx.clone()), ..cur.clone() };
        }
        Some(out)
    }

    /// The board's Set cards Set from the hand where they are not on it already; none when they cannot be.
    fn set_named(&self, t: FxTable) -> Option<FxTable> {
        let mut cur = t;
        for s in self.of.sets {
            let st = cur.state.clone();
            let side = st.seat(0).expect("a seat of the table");
            let mine = |u: i32| st.card(u).is_some_and(|c| c.controller == 0);
            let down = |uids: &mut dyn Iterator<Item = i32>| {
                uids.filter(|u| st.card(*u).is_some_and(|c| !c.face_up()) && cur.code(*u) == Some(s.card)).count()
            };
            let held = |n: usize| i32::try_from(n).expect("a few cards");
            if self.of.kit.facts.get(s.card).is_some_and(|f| f.monster()) {
                let emz = st.emz.iter().flatten().copied().filter(|u| mine(*u));
                if held(down(&mut side.monsters.iter().flatten().copied().chain(emz))) < s.n {
                    return None;
                }
                continue;
            }
            let need = s.n - held(down(&mut side.spells.iter().flatten().copied()));
            let Some(need) = usize::try_from(need).ok().filter(|n| *n > 0) else { continue };
            let in_hand: Vec<i32> =
                side.hand.iter().copied().filter(|u| cur.code(*u) == Some(s.card)).take(need).collect();
            let free = st.free_zones(0, ZoneKind::Spell).expect("a seat of the table");
            if in_hand.len() < need || free.len() < need {
                return None;
            }
            cur = set_down(&cur, &in_hand, &free)?;
        }
        Some(cur)
    }

    /// A move no step names that has no choice of the line's in it: a pass, a resolution, or an effect already owed.
    fn filler(&self, t: &FxTable, m: &FxMove, i: usize) -> bool {
        match m {
            FxMove::Pass | FxMove::Resolve => true,
            FxMove::Activate { uid, effect } => {
                let owed = t.fx.pending.iter().any(|p| p.uid == *uid && p.effect == *effect);
                let steps = self.of.steps;
                owed && t
                    .code(*uid)
                    .is_some_and(|c| steps[i..].iter().all(|s| s.card != c) || (i > 0 && steps[i - 1].card == c))
            }
            _ => false,
        }
    }

    /// `advance(i, m, own, leaf, t)`: the steps made once `leaf` is: the one it is, and those that came with it.
    fn advance(&self, i: usize, m: &FxMove, own: Option<i32>, leaf: &Leaf, t: &FxTable) -> usize {
        let mut inside = leaf.inside.clone();
        let mut arrived = leaf.arrived.clone();
        let steps = self.of.steps;
        let step = &steps[i];
        let owns = own == Some(step.card);
        let set = |want: bool| matches!(m, FxMove::NormalSummon { set, .. } if *set == want);
        let own_move = match step.verb {
            None => owns && !set(true),
            Some(Verb::NormalSummon) => owns && set(false),
            Some(Verb::Set) => owns && set(true),
            Some(v @ (Verb::Link | Verb::Synchro | Verb::Xyz)) => owns && procedure(t, m) == Some(v),
            Some(Verb::Fusion | Verb::Ritual) => false,
            Some(Verb::Activate) => owns && matches!(m, FxMove::Activate { .. }),
        };
        let made = if own_move {
            spend(&mut arrived, step.card, None);
            true
        } else {
            match step.verb {
                // Its own Set is no play of it, and nor is its coming to the field by that Set.
                None => {
                    take_out(&mut inside, step.card) || (!owns || !set(true)) && spend(&mut arrived, step.card, None)
                }
                Some(Verb::Fusion | Verb::Ritual) => spend(&mut arrived, step.card, step.verb),
                Some(Verb::Activate) => take_out(&mut inside, step.card),
                Some(_) => false,
            }
        };
        if !made {
            return i;
        }
        let more = |next: &StepRead, inside: &mut Vec<i32>, arrived: &mut Vec<Arrival>| match next.verb {
            None => take_out(inside, next.card) || spend(arrived, next.card, None),
            Some(Verb::Fusion | Verb::Ritual) => spend(arrived, next.card, next.verb),
            Some(Verb::Activate) => take_out(inside, next.card),
            Some(_) => false,
        };
        let mut k = i + 1;
        while k < steps.len() && more(&steps[k], &mut inside, &mut arrived) {
            k += 1;
        }
        k
    }

    fn leaves(&mut self, t: &FxTable, seat: i32, m: &FxMove) -> Result<Vec<Leaf>, Stop> {
        let of = self.of;
        let mut out: Vec<Leaf> = Vec::new();
        let mut keys: QuickSet<Key> = QuickSet::default();
        let mut stack: Vec<Vec<Vec<i32>>> = vec![Vec::new()];
        let here = end_board::field(t, 0);
        while let Some(prefix) = stack.pop() {
            if self.spent >= of.budget || (of.cancelled)() {
                return Err(Stop);
            }
            let tape = Tape::new(t, of.kit, of.ordered, &mut self.options, &prefix);
            let mut leaning = Leaning { tape, t, fodder: of.fodder, leaned: false };
            let p = fx_engine::play(t, seat, m, &mut leaning);
            let Leaning { tape: Tape { taken, alts, violated, cut, .. }, leaned, .. } = leaning;
            self.spent += 1;
            push_alternatives(&mut stack, &taken, &alts, cut, prefix.len());
            let FxPlay::Done(done) = p else { continue };
            if violated {
                continue;
            }
            let next = FxTable { state: done.state.clone(), fx: Rc::new(done.fx.clone()), ..t.clone() };
            let key = TableKey::new(&next, of.ordered).key();
            if !keys.insert(key) {
                continue;
            }
            let mut acts: Vec<&FxTag> = Vec::new();
            for tag in done.tags.iter().filter(|tag| tag.part == FxTag::ACTIVATE) {
                if !acts.iter().any(|a| a.uid == tag.uid && a.effect == tag.effect && a.link == tag.link) {
                    acts.push(tag);
                }
            }
            if let FxMove::Activate { uid, effect } = m
                && let Some(own) = acts.iter().position(|a| a.uid == *uid && a.effect == *effect)
            {
                acts.remove(own);
            }
            let arrived = arrivals(t, &here, &next, &done);
            let mut spare: Vec<i32> = Vec::new();
            spares(&done, of.fodder, &mut spare);
            out.push(Leaf {
                inside: acts.iter().filter_map(|a| next.code(a.uid).or_else(|| t.code(a.uid))).collect(),
                step: LineStep {
                    seat,
                    mv: m.clone(),
                    answers: taken,
                    card: card_of(t, m),
                    touched: Vec::new(),
                    effects: used_by(&done, t, &next, of.kit),
                },
                table: next,
                key,
                arrived,
                leaned,
                spare,
            });
        }
        Ok(out)
    }
}

fn procedure(t: &FxTable, m: &FxMove) -> Option<Verb> {
    let FxMove::Procedure { uid, proc } = m else { return None };
    let at = usize::try_from(*proc).ok()?;
    match t.script(*uid)?.summon.as_ref()?.procs.get(at)? {
        Proc::Link(_) => Some(Verb::Link),
        Proc::Synchro(_) => Some(Verb::Synchro),
        Proc::Xyz(_) => Some(Verb::Xyz),
        _ => None,
    }
}

/// The cards besides the needs that a move moved, each once.
fn spares(done: &Done, fodder: &[i32], out: &mut Vec<i32>) {
    for a in &done.actions {
        if let action::DuelAction::Move(mv) = a
            && fodder.contains(&mv.uid)
        {
            put(out, mv.uid);
        }
    }
}

/// The cards a move brought to the field: those there after it and not before.
fn arrivals(t: &FxTable, here: &[i32], next: &FxTable, done: &Done) -> Vec<Arrival> {
    // The one whose effect summoned a card, by the engine's tags, one an action.
    let by = |uid: i32| {
        let mut made = done.actions.iter().zip(&done.tags).rev();
        let (_, tag) = made.find(|(a, _)| matches!(a, action::DuelAction::Move(m) if m.uid == uid))?;
        if tag.part == FxTag::RESOLVE { next.code(tag.uid).or_else(|| t.code(tag.uid)) } else { None }
    };
    end_board::field(next, 0)
        .into_iter()
        .filter(|u| !here.contains(u))
        .filter_map(|u| Some(Arrival { card: next.code(u)?, kind: next.fx.summoned.get(&u).copied(), by: by(u) }))
        .collect()
}

/// The search's tape, noting an answer that spends a card dealt beside the needs where its kind was asked for.
struct Leaning<'t, 'o> {
    tape: Tape<'t, 'o>,
    t: &'t FxTable,
    fodder: &'t [i32],
    leaned: bool,
}

impl Leaning<'_, '_> {
    fn lean(&mut self, d: &Decision, answer: &[i32]) {
        let Decision::Cards(d) = d else { return };
        for i in answer {
            let Ok(i) = usize::try_from(*i) else { continue };
            let Some(u) = d.among.get(i) else { continue };
            if self.fodder.contains(u) && !any_card(self.t, d, d.from.get(i).and_then(Option::as_ref)) {
                self.leaned = true;
            }
        }
    }
}

impl Chooser for Leaning<'_, '_> {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        let made = self.tape.taken.len();
        let a = self.tape.choose(d);
        if self.tape.taken.len() > made {
            self.lean(d, &a);
        }
        a
    }

    /// Where a card spent stood is among the words, and says whether any card would do.
    fn reads_words(&self) -> bool {
        !self.fodder.is_empty()
    }

    fn told(&mut self, d: &Decision, answer: &[i32]) {
        self.tape.told(d, answer);
        self.lean(d, answer);
    }
}

/// `anyCard(t, d, from)`: every pick the effect makes from there takes any card at all.
fn any_card(t: &FxTable, d: &Cards, from: Option<&Place>) -> bool {
    let Some(area) = from.and_then(area) else { return false };
    let Some(script) = d.effect.as_ref().and_then(|e| t.script(e.uid)) else { return false };
    let there = |p: &Pick| {
        p.ref_.is_none() && p.from.iter().any(|s| s.area == area && (s.rel == Rel::You || s.rel == Rel::Any))
    };
    let mut asked: Vec<bool> = Vec::new();
    for e in &script.effects {
        asked.extend(e.targets.iter().filter(|p| there(p)).map(|p| any_filter(&p.where_)));
        for st in fx_walk::effect_steps(e) {
            asked.extend(picks(&st.op).into_iter().filter(|p| there(p)).map(|p| any_filter(&p.where_)));
        }
    }
    for p in script.summon.iter().flat_map(|s| &s.procs) {
        let Proc::Inherent(p) = p else { continue };
        for st in fx_walk::steps(&p.cost) {
            asked.extend(picks(&st.op).into_iter().filter(|p| there(p)).map(|p| any_filter(&p.where_)));
        }
    }
    !asked.is_empty() && asked.iter().all(|any| *any)
}

fn any_filter(f: &Filter) -> bool {
    match f {
        Filter::Any | Filter::NotSelf => true,
        Filter::All(a) => a.all.iter().all(any_filter),
        _ => false,
    }
}

fn area(p: &Place) -> Option<Area> {
    Some(match p {
        Place::Pile(p) => match p.kind {
            PileKind::Hand => Area::Hand,
            PileKind::Deck => Area::Deck,
            PileKind::Extra => Area::Extra,
            PileKind::Gy => Area::Gy,
            PileKind::Banished => Area::Banished,
        },
        Place::Zone(z) => match z.kind {
            ZoneKind::Monster | ZoneKind::Emz => Area::Monsters,
            ZoneKind::Spell => Area::Spells,
            ZoneKind::Field => Area::Field,
        },
        Place::Under(_) => Area::Materials,
        Place::Void => return None,
    })
}
