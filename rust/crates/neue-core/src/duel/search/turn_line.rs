//! `core/duel/search/TurnLine.kt`: a turn's line made on a duel, each step committed as one group, so it opens as a
//! replay and folds back to the table the search ended on. The line in words (`TurnLine.words`) reads the Mapper's
//! words, R4.4, and is not here.
//!
//! Parity lane: `search-turn`.

use std::rc::Rc;

use crate::board::board_card::CardPosition;
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::effects::card_script::FxTag;
use crate::duel::effects::fx_engine::{self, CANCEL, Chooser, Decision, FxMove, FxPlay};
use crate::duel::effects::fx_fold;
use crate::duel::effects::fx_state::FxTable;
use crate::duel::log::DuelGame;
use crate::duel::provenance::Provenance;
use crate::duel::rules::{self, Outcome};
use crate::duel::state::ZoneKind;

use crate::duel::effects::goldfish::goldfish_search::LineStep;
use crate::duel::mapper::map_line::MapStep;
use crate::duel::mapper::mapper_words;
use crate::duel::word::Word;

use super::turn_search::TurnStep;

/// `TurnLine.Played`: the duel as far as the line went, its engine table, and the step that could not be made.
#[derive(Debug, Clone)]
pub struct Played {
    /// `game`.
    pub game: DuelGame,
    /// `table`.
    pub table: FxTable,
    /// `problem`.
    pub problem: Option<String>,
}

/// Kotlin's `toString()` of an `FxMove`, as a data class writes itself.
#[must_use]
pub fn move_text(m: &FxMove) -> String {
    match m {
        FxMove::Activate { uid, effect } => format!("Activate(uid={uid}, effect={effect})"),
        FxMove::NormalSummon { uid, set } => format!("NormalSummon(uid={uid}, set={set})"),
        FxMove::Procedure { uid, proc } => format!("Procedure(uid={uid}, proc={proc})"),
        FxMove::Phase(to) => format!("Phase(to={})", to.serial_name()),
        FxMove::Pass => "Pass".to_string(),
        FxMove::Resolve => "Resolve".to_string(),
    }
}

struct Queue<'a> {
    answers: &'a [Vec<i32>],
    k: usize,
}

impl Chooser for Queue<'_> {
    fn choose(&mut self, _: &Decision) -> Vec<i32> {
        let a = self.answers.get(self.k).cloned().unwrap_or_else(|| CANCEL.to_vec());
        self.k += 1;
        a
    }
}

/// `TurnLine.words(steps, seat, name, uidName, theirs)`: the line in words, the other seat's moves said only when
/// `theirs`.
#[must_use]
pub fn words(
    steps: &[TurnStep],
    seat: i32,
    name: &dyn Fn(i32) -> String,
    uid_name: &dyn Fn(i32) -> String,
    theirs: bool,
) -> Vec<String> {
    steps
        .iter()
        .filter_map(|s| match s {
            TurnStep::Move { seat: by, mv, answers, card } => {
                if *mv == FxMove::Pass || *mv == FxMove::Resolve {
                    return None;
                }
                let step = LineStep {
                    seat: *by,
                    mv: mv.clone(),
                    answers: answers.clone(),
                    card: *card,
                    touched: Vec::new(),
                    effects: Vec::new(),
                };
                let said = mapper_words::step(&MapStep::of(&step), name);
                if *by == seat { Some(said) } else { theirs.then(|| format!("They: {said}")) }
            }
            TurnStep::Sets(uids) => {
                Some(format!("Set {}", uids.iter().map(|u| uid_name(*u)).collect::<Vec<_>>().join(" and ")))
            }
            TurnStep::Attack(step) => {
                let a = &step.attack;
                Some(format!(
                    "{} attacks {}",
                    uid_name(a.attacker),
                    a.target.map_or_else(|| "directly".to_string(), uid_name)
                ))
            }
        })
        .collect()
}

/// `TurnLine.play(game, t, seat, steps, by)`: `steps` made on `game` from `t` (its engine table) by `seat`, each
/// stamped `by`.
///
/// # Panics
///
/// A log the physics throws on, where Kotlin throws.
#[must_use]
pub fn play(game: &DuelGame, t: &FxTable, seat: i32, steps: &[TurnStep], by: Option<&Provenance>) -> Played {
    let mut g = game.clone();
    let mut at = t.clone();
    let stop = |g: &DuelGame, at: &FxTable, problem: String| Played {
        game: g.clone(),
        table: at.clone(),
        problem: Some(problem),
    };
    for (i, step) in steps.iter().enumerate() {
        match step {
            TurnStep::Move { seat: mover, mv, answers, .. } => {
                let p = fx_engine::play(&at, *mover, mv, &mut Queue { answers, k: 0 });
                let done = match p {
                    FxPlay::Done(done) => done,
                    FxPlay::Refused(why) => {
                        return stop(&g, &at, format!("Step {} ({}) was not made again: {why}", i + 1, move_text(mv)));
                    }
                    FxPlay::Cancelled => {
                        return stop(
                            &g,
                            &at,
                            format!("Step {} ({}) was not made again: cancelled", i + 1, move_text(mv)),
                        );
                    }
                };
                let tags: Vec<Option<FxTag>> = done.tags.iter().cloned().map(Some).collect();
                let stamp = if *mover == seat { by } else { None };
                let r = g.act(&done.actions, Some(*mover), 0, false, stamp, &tags).expect("a log the physics reads");
                if let Some(problem) = r.problem {
                    return stop(&g, &at, problem);
                }
                g = r.game;
                at = FxTable { state: done.state, fx: Rc::new(done.fx), ..at };
            }
            TurnStep::Sets(uids) => {
                let zones = g.state.free_zones(seat, ZoneKind::Spell).expect("a seat of the table");
                if zones.len() < uids.len() {
                    return stop(&g, &at, "No Spell & Trap Zone was free to Set a card in.".to_string());
                }
                let actions: Vec<DuelAction> = uids
                    .iter()
                    .enumerate()
                    .map(|(n, u)| {
                        DuelAction::Move(action::Move {
                            uid: *u,
                            to: Place::Zone(zones[n]),
                            pos: Some(CardPosition::FaceDownDef),
                            how: Some(Word::Known("set")),
                            over: false,
                        })
                    })
                    .collect();
                let r = g.act(&actions, Some(seat), 0, false, by, &[]).expect("a log the physics reads");
                if let Some(problem) = r.problem {
                    return stop(&g, &at, problem);
                }
                g = r.game;
                let mut fx = (*at.fx).clone();
                fx.set_cards.extend(uids.iter().copied());
                at = FxTable { state: g.state.clone(), fx: Rc::new(fx), ..at };
            }
            TurnStep::Attack(st) => {
                let before = at.clone();
                let r = g.act(&st.actions, Some(seat), 0, false, by, &[]).expect("a log the physics reads");
                if let Some(problem) = r.problem {
                    return stop(&g, &at, problem);
                }
                let mut fx = (*before.fx).clone();
                let mut s = before.state.clone();
                // The engine's state folded over the attack's actions as the log holds them.
                let played = r.game.played();
                for e in &played[played.len() - st.actions.len()..] {
                    let Ok(Outcome::Ok(next)) = rules::apply(&s, &e.action, e.seat) else { continue };
                    fx = fx_fold::step(&fx, &s, e, &next, &before.book, &before.facts);
                    s = next;
                }
                g = r.game;
                at = FxTable { state: g.state.clone(), fx: Rc::new(fx), ..before };
            }
        }
    }
    Played { game: g, table: at, problem: None }
}
