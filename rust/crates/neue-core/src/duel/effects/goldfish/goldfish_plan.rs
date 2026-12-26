//! `core/duel/effects/goldfish/GoldfishPlan.kt`: a recorded combo played out on a dealt hand, each step the engine's own
//! moves to the table the step leaves, then the turn ended; and the cards it needs that are played as inert.
//!
//! Parity lane: `goldfish-run`.

use std::rc::Rc;

use crate::duel::Thrown;
use crate::duel::action::{DuelAction, Place};
use crate::duel::ai::combos::{self, Combo, Playing};
use crate::duel::effects::fx_engine::{self, First, FxMove, FxPlay};
use crate::duel::effects::fx_state::FxTable;
use crate::duel::mapper::map_search::{Tape, push_alternatives};
use crate::duel::rules;
use crate::duel::shortcuts::Shortcuts;
use crate::duel::state::DuelState;
use crate::duel::text::command::{self, Parsed};
use crate::duel::text::shortcut_line;
use crate::kotlin;

use super::end_board::EndBoard;
use super::goldfish_result::HandEnd;
use super::goldfish_search::{Bounds, Found, GoldfishSearch, LineStep, card_of, touched, used_by};
use super::kit::GoldfishKit;
use super::table_key::Options;

/// `GoldfishPlan.MATCH_DEPTH`: engine moves one step may take.
pub const MATCH_DEPTH: usize = 3;

/// `GoldfishPlan`.
pub struct GoldfishPlan<'a> {
    /// `combo`.
    pub combo: &'a Combo,
    /// `target`.
    pub target: &'a EndBoard,
    /// `kit`.
    pub kit: &'a GoldfishKit,
    /// Its bounds; `endTriggers` and `finishOnly` are the plan's own.
    pub set: Bounds<'a>,
}

type Made = (Vec<LineStep>, FxTable);

impl GoldfishPlan<'_> {
    /// `play(t)`: the steps made in order, then the turn ended on the target.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws reading a step.
    pub fn play(&self, t: &FxTable) -> Result<Found, Thrown> {
        let catalog = &self.kit.catalog;
        if !combos::missing(&t.state, 0, &self.combo.needs, catalog)?.is_empty() {
            return Ok(Found::new(HandEnd::NoLine, Vec::new(), 0));
        }
        let mut spent = 0;
        let mut cur = t.clone();
        let mut line: Vec<LineStep> = Vec::new();
        for (i, text) in self.combo.steps.iter().enumerate() {
            if combos::says_it_again(&self.combo.steps, i, &cur.state)? {
                continue;
            }
            let Some(expected) = self.expected(&cur, text)? else {
                return Ok(Found::new(HandEnd::NoLine, line, spent));
            };
            let want = self.signature(&expected);
            let mut options = Options::new(self.set.zones_matter);
            let Some((steps, next)) = self.made(&cur, 0, &[], &want, &mut options, &mut spent) else {
                let end = if spent >= self.set.budget { HandEnd::Undecided } else { HandEnd::NoLine };
                return Ok(Found::new(end, line, spent));
            };
            line.extend(steps);
            cur = next;
        }
        let set =
            Bounds { budget: (self.set.budget - spent).max(1), end_triggers: false, finish_only: true, ..self.set };
        let finish = GoldfishSearch::new(self.target, self.kit, set).search(&cur);
        let moves = spent + finish.moves;
        if finish.end != HandEnd::Reached {
            return Ok(Found::new(finish.end, line, moves));
        }
        line.extend(finish.line);
        Ok(Found { line, moves, ..finish })
    }

    /// `expected(t, text)`: the table the step leaves, as the command line makes it.
    fn expected(&self, t: &FxTable, text: &str) -> Result<Option<Rc<DuelState>>, Thrown> {
        let catalog = &self.kit.catalog;
        match command::parse(text, &t.state, 0, catalog, t.seed, true)? {
            Parsed::Actions(m) => Ok(rules::apply_all(&t.state, &m.actions, Some(0))?.ok()),
            Parsed::Many { parts, .. } => {
                let mut s = t.state.clone();
                for part in parts {
                    let Ok(next) = rules::apply_all(&s, &part.actions, Some(0))? else { return Ok(None) };
                    s = next;
                }
                Ok(Some(s))
            }
            Parsed::Shortcut { ask, .. } => {
                let mut sc = Shortcuts::new(self.kit.book.clone(), self.kit.facts.clone());
                sc.fx = Some(t.fx.clone());
                sc.resolve_at_once = Some(true);
                let mut first = First;
                let r = shortcut_line::answered(&ask, &sc, &t.state, 0, catalog, t.seed, Some(&mut first))?;
                Ok(if r.ok() { r.state } else { None })
            }
            _ => Ok(None),
        }
    }

    /// `match(t, expected)`: the engine's moves from `cur` to a table that reads as `want`, at most [`MATCH_DEPTH`].
    fn made(
        &self,
        cur: &FxTable,
        d: usize,
        acc: &[LineStep],
        want: &str,
        options: &mut Options,
        spent: &mut i32,
    ) -> Option<Made> {
        if d > 0 && self.signature(&cur.state) == want {
            return Some((acc.to_vec(), cur.clone()));
        }
        if d >= MATCH_DEPTH {
            return None;
        }
        let seat = fx_engine::next(cur);
        for m in fx_engine::moves(cur, seat) {
            if matches!(m, FxMove::Phase(_)) {
                continue;
            }
            let mut stack: Vec<Vec<Vec<i32>>> = vec![Vec::new()];
            while let Some(prefix) = stack.pop() {
                if *spent >= self.set.budget || (self.set.cancelled)() {
                    return None;
                }
                let mut tape = Tape::new(cur, self.kit, self.set.ordered, options, &prefix);
                let p = fx_engine::play(cur, seat, &m, &mut tape);
                let Tape { taken, alts, violated, cut, .. } = tape;
                *spent += 1;
                push_alternatives(&mut stack, &taken, &alts, cut, prefix.len());
                let FxPlay::Done(done) = p else { continue };
                if violated {
                    continue;
                }
                let next = FxTable { state: done.state.clone(), fx: Rc::new(done.fx.clone()), ..cur.clone() };
                let mut line = acc.to_vec();
                line.push(LineStep {
                    seat,
                    mv: m.clone(),
                    answers: taken,
                    card: card_of(cur, &m),
                    touched: touched(&done, cur, self.kit),
                    effects: used_by(&done, cur, &next, self.kit),
                });
                if let Some(found) = self.made(&next, d + 1, &line, want, options, spent) {
                    return Some(found);
                }
            }
        }
        None
    }

    /// `signature(s)`: what a table holds, place by place, whatever zone or copy.
    fn signature(&self, s: &DuelState) -> String {
        let side = s.seat(0).expect("a seat of the table");
        let codes = |uids: &[i32]| {
            let mut all: Vec<String> = uids
                .iter()
                .filter_map(|u| s.card(*u))
                .map(|c| format!("{}{}", self.kit.canonical(c.code), if c.face_up() { "+" } else { "-" }))
                .collect();
            all.sort_by(|a, b| kotlin::compare(a, b));
            format!("[{}]", all.join(", "))
        };
        let mut monsters: Vec<i32> = side.monsters.iter().flatten().copied().collect();
        monsters.extend(s.emz.iter().flatten().copied().filter(|u| s.card(*u).is_some_and(|c| c.controller == 0)));
        let spells: Vec<i32> = side.spells.iter().flatten().copied().collect();
        let field: Vec<i32> = side.field.into_iter().collect();
        let under: Vec<i32> =
            monsters.iter().filter_map(|u| s.card(*u)).flat_map(|c| c.under.iter().copied()).collect();
        [
            codes(&side.hand),
            codes(&side.gy),
            codes(&side.banished),
            codes(&side.extra),
            codes(&side.deck),
            codes(&monsters),
            codes(&spells),
            codes(&field),
            codes(&under),
        ]
        .join("|")
    }
}

/// `GoldfishPlan.needsInert(combo, t, kit)`: the cards the combo activates, summons or spends that are played as inert.
///
/// # Errors
///
/// Where Kotlin throws reading a step.
pub fn needs_inert(combo: &Combo, t: &FxTable, kit: &GoldfishKit) -> Result<Vec<i32>, Thrown> {
    let with = Playing { catalog: &kit.catalog, secret: t.seed, shortcuts: None, guess: None, over: false };
    let run = combos::plan(&t.state, 0, &combo.steps, with)?;
    let mut s = t.state.clone();
    let mut out: Vec<i32> = Vec::new();
    for a in run.steps.iter().flat_map(|(_, actions)| actions) {
        let uid = match a {
            DuelAction::Move(m) => {
                let spent = m.how.as_ref().is_some_and(|h| h == "material" || h == "tribute");
                (matches!(m.to, Place::Zone(_) | Place::Under(_)) || spent).then_some(m.uid)
            }
            DuelAction::ChainAdd(c) => c.uid,
            _ => None,
        };
        if let Some(c) = uid.and_then(|u| s.card(u))
            && !c.token
            && kit.inert(c.code)
        {
            let c = kit.canonical(c.code);
            if !out.contains(&c) {
                out.push(c);
            }
        }
        if let Ok(next) = rules::apply_all(&s, std::slice::from_ref(a), Some(0))? {
            s = next;
        }
    }
    Ok(out)
}
