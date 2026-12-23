//! `core/duel/effects/goldfish/GoldfishReplay.kt`: a run's hand played again on a duel of its own, move by move, for the
//! Duel page to open.
//!
//! Parity lane: `goldfish-run`.

use std::rc::Rc;

use crate::board::board_card::DuelPhase;
use crate::duel::action::DuelAction;
use crate::duel::effects::fx_engine::{self, CANCEL, Chooser, Decision, FxMove, FxPlay};
use crate::duel::effects::fx_state::FxTable;
use crate::duel::log::DuelGame;
use crate::duel::search::turn_line::move_text;
use crate::duel::state::ZoneKind;

use super::goldfish::{self, GoldfishSetup};
use super::goldfish_result::HandEnd;
use super::goldfish_search::{Found, set_move};
use super::kit::GoldfishKit;
use super::{hands, words};

/// `GoldfishReplay.Replay`: the duel, what the search found, its line in words, and where playing it again stopped.
#[derive(Debug, Clone)]
pub struct Replay {
    /// `game`.
    pub game: DuelGame,
    /// `found`.
    pub found: Found,
    /// `skeleton`.
    pub skeleton: String,
    /// `problem`.
    pub problem: Option<String>,
}

/// `GoldfishReplay.of(setup, kit, k)`.
///
/// # Errors
///
/// A hand the table refuses.
pub fn of(setup: &GoldfishSetup, kit: &GoldfishKit, k: i32) -> Result<Replay, String> {
    let main: Vec<i32> = setup.deck.main.iter().map(|c| kit.canonical(*c)).collect();
    let extra: Vec<i32> = setup.deck.extra.iter().map(|c| kit.canonical(*c)).collect();
    let found = goldfish::hand(setup, kit, k)?;
    let game = hands::game(&main, &extra, setup.seed, k, setup.first, &setup.deck.name, setup.deal, None)?;
    let skeleton = words::skeleton(&found, kit);
    let mut at = Playing { t: hands::table(&game, kit), game };
    let problem = if found.end == HandEnd::Reached { at.play(&found).err() } else { None };
    Ok(Replay { game: at.game, found, skeleton, problem })
}

struct Playing {
    game: DuelGame,
    t: FxTable,
}

impl Playing {
    /// The line made again, its Sets before the End Phase; where it stopped, in words.
    fn play(&mut self, found: &Found) -> Result<(), String> {
        let mut set_done = found.sets.is_empty();
        for step in &found.line {
            if !set_done && step.mv == FxMove::Phase(DuelPhase::End) {
                set_done = true;
                self.sets(&found.sets)?;
            }
            let mut answers = Answers { answers: &step.answers, i: 0 };
            let done = match fx_engine::play(&self.t, step.seat, &step.mv, &mut answers) {
                FxPlay::Done(done) => done,
                FxPlay::Refused(why) => return Err(not_again(&step.mv, &why)),
                FxPlay::Cancelled => return Err(not_again(&step.mv, "cancelled")),
            };
            self.act(&done.actions, step.seat, &done.tags.iter().cloned().map(Some).collect::<Vec<_>>())?;
            self.t = FxTable { state: done.state.clone(), fx: Rc::new(done.fx.clone()), ..self.t.clone() };
        }
        if set_done { Ok(()) } else { self.sets(&found.sets) }
    }

    fn sets(&mut self, uids: &[i32]) -> Result<(), String> {
        for uid in uids {
            let free = self.game.state.free_zones(0, ZoneKind::Spell).map_err(|e| e.to_string())?;
            let zone = free.first().ok_or("No Spell & Trap Zone was free to Set a card in.")?;
            self.act(&[set_move(*uid, *zone)], 0, &[])?;
        }
        let mut fx = (*self.t.fx).clone();
        fx.set_cards.extend(uids.iter().copied());
        self.t = FxTable { state: self.game.state.clone(), fx: Rc::new(fx), ..self.t.clone() };
        Ok(())
    }

    fn act(
        &mut self,
        actions: &[DuelAction],
        seat: i32,
        tags: &[Option<crate::duel::effects::card_script::FxTag>],
    ) -> Result<(), String> {
        let done = self.game.act(actions, Some(seat), 0, false, None, tags).map_err(|e| e.to_string())?;
        if let Some(why) = done.problem {
            return Err(why);
        }
        self.game = done.game;
        Ok(())
    }
}

fn not_again(m: &FxMove, why: &str) -> String {
    format!("The line's move {} was not made again: {why}", move_text(m))
}

/// The line's own answers in order, a choice past them cancelled.
struct Answers<'a> {
    answers: &'a [Vec<i32>],
    i: usize,
}

impl Chooser for Answers<'_> {
    fn choose(&mut self, _: &Decision) -> Vec<i32> {
        let a = self.answers.get(self.i).cloned().unwrap_or_else(|| CANCEL.to_vec());
        self.i += 1;
        a
    }
}
