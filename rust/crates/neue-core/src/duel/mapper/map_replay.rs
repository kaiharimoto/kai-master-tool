//! `core/duel/mapper/MapLine.kt`, `MapReplay`: a kept line made again: the deal, then each move played by the engine
//! and committed to a duel the page opens.
//!
//! Parity lane: `mapper-replay`.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::effects::card_script::FxTag;
use crate::duel::effects::fx_engine::{self, CANCEL, Chooser, Decision, FxMove, FxPlay};
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::log::DuelGame;
use crate::duel::search::turn_line::move_text;
use crate::duel::state::ZoneKind;
use crate::duel::word::Word;

use super::board_read::{self, BoardCards};
use super::map_deal::table_of;
use super::map_line::MapLine;

/// `MapReplay.Replay`: the duel as far as the line went, the engine's view of it, and why it stopped when it did.
/// Neither is there when the deal itself could not be made.
#[derive(Debug, Clone, Default)]
pub struct Replay {
    /// `game`.
    pub game: Option<DuelGame>,
    /// `table`.
    pub table: Option<FxTable>,
    /// `problem`.
    pub problem: Option<String>,
    fodder: Vec<i32>,
}

impl Replay {
    /// `key`: the board the line ended on, keyed as the search keyed it, or none when it did not play to the end.
    #[must_use]
    pub fn key(&self) -> Option<String> {
        if self.problem.is_some() {
            return None;
        }
        let t = self.table.as_ref()?;
        Some(board_read::key(&BoardCards::of(t, 0, &self.fodder), &board_read::of(t, 0, &self.fodder)))
    }
}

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

/// What a panic said, as an exception's message.
fn said(why: &(dyn Any + Send)) -> String {
    why.downcast_ref::<String>()
        .cloned()
        .or_else(|| why.downcast_ref::<&str>().map(ToString::to_string))
        .unwrap_or_else(|| "null".to_string())
}

struct Made {
    game: DuelGame,
    t: FxTable,
}

impl Made {
    /// The line's Sets, each in the first zone free.
    fn sets(&mut self, uids: &[i32]) -> Result<(), String> {
        for uid in uids {
            let zones = self.game.state.free_zones(0, ZoneKind::Spell).map_err(|e| format!("{e:?}"))?;
            let Some(zone) = zones.first() else {
                return Err("No Spell & Trap Zone was free to Set a card in.".to_string());
            };
            let set = DuelAction::Move(action::Move {
                uid: *uid,
                to: Place::Zone(*zone),
                pos: Some(CardPosition::FaceDownDef),
                how: Some(Word::Known("set")),
                over: false,
            });
            self.act(&[set], 0, &[])?;
        }
        let mut fx = (*self.t.fx).clone();
        fx.set_cards.extend(uids.iter().copied());
        self.t.state = self.game.state.clone();
        self.t.fx = Rc::new(fx);
        Ok(())
    }

    fn act(&mut self, actions: &[DuelAction], seat: i32, tags: &[Option<FxTag>]) -> Result<(), String> {
        let r = self.game.act(actions, Some(seat), 0, false, None, tags).map_err(|e| format!("{e:?}"))?;
        if let Some(problem) = r.problem {
            return Err(problem);
        }
        self.game = r.game;
        Ok(())
    }

    fn play(&mut self, seat: i32, mv: &FxMove, answers: &[Vec<i32>]) -> Result<(), String> {
        let played =
            catch_unwind(AssertUnwindSafe(|| fx_engine::play(&self.t, seat, mv, &mut Answers { answers, i: 0 })))
                .map_err(|e| format!("The move {} failed: {}", move_text(mv), said(&*e)))?;
        let done = match played {
            FxPlay::Done(done) => done,
            FxPlay::Refused(why) => return Err(format!("The move {} was not made again: {why}", move_text(mv))),
            FxPlay::Cancelled => return Err(format!("The move {} was not made again: cancelled", move_text(mv))),
        };
        let tags: Vec<Option<FxTag>> = done.tags.iter().cloned().map(Some).collect();
        self.act(&done.actions, seat, &tags)?;
        self.t.state = done.state;
        self.t.fx = Rc::new(done.fx);
        Ok(())
    }

    fn line(&mut self, line: &MapLine) -> Result<(), String> {
        let mut set = line.sets.is_empty();
        for step in &line.steps {
            let Some(mv) = step.mv() else {
                return Err(format!(
                    "A move of the line ({} {}) is not one this version can read.",
                    step.kind, step.what
                ));
            };
            if !set && mv == FxMove::Phase(DuelPhase::End) {
                set = true;
                self.sets(&line.sets)?;
            }
            self.play(step.seat, &mv, &step.answers)?;
        }
        if set { Ok(()) } else { self.sets(&line.sets) }
    }
}

/// `MapReplay.of(line, main, extra, kit)`: the line played again on the deck. What could not be made again is the
/// replay's `problem`, never a throw.
#[must_use]
pub fn of(line: &MapLine, main: &[i32], extra: &[i32], kit: &GoldfishKit) -> Replay {
    let game = match line.deal.game(main, extra, "") {
        Ok(game) => game,
        Err(why) => {
            return Replay { problem: Some(format!("The hand could not be dealt again: {why}")), ..Replay::default() };
        }
    };
    let t = table_of(&game, kit);
    let fodder = line.deal.fodder_uids(&t);
    let mut made = Made { game, t };
    let problem = made.line(line).err();
    Replay { game: Some(made.game), table: Some(made.t), problem, fodder }
}
