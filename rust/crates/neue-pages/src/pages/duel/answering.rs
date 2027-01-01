//! The person's moves held to the watches Ai left (`DuelAiWatch.kt`): each is read as Ai's seat sees it, one that sets a watch
//! off waits for Ai's answer with whatever comes after it, and a phase that a watch would have Ai answer in is not left until
//! Ai has. The person never has to wait: Don't wait goes on without Ai, whose late answer is then stopped.
//!
//! Who wakes Ai is not here: this says that something waits ([`Answering::fired`]), and is told when Ai is at it and when it is
//! done.

use std::cell::OnceCell;

use neue_core::duel::Thrown;
use neue_core::duel::action::DuelAction;
use neue_core::duel::ai::brief;
use neue_core::duel::ai::cue::AiCue;
use neue_core::duel::ai::duel_triggers::{self, Hit, Trigger, Watch};
use neue_core::duel::log::{DuelEntry, DuelGame};
use neue_core::duel::provenance::Provenance;
use neue_core::kotlin;
use neue_core::layout::duel_layout::LogPlace;

use super::at_table::Cue;
use super::duels::{Acting, Duels};
use super::library::ai_name;
use super::search_seat::SEARCH;
use crate::ai::AiState;
use crate::builder::Form;
use crate::shell::App;

const HELD: &str = "Your phase change waits on Ai's answer.";
const WAITS: &str = "Ai may respond \u{2014} your move waits for it. Don't wait goes on without it.";
const LATE: &str = "Moves were taken back since you were asked, so the table is not the one you read. Move nothing now: say what \
                    you would do, and move when you are next asked to.";
const FIRST: &str = "Ai is answering your move \u{2014} Don't wait first, then undo.";
const RESPONDED: &str = "Ai responded \u{2014} move the phase on again once the chain is done.";

/// `Duels.Held`: a phase change held for Ai, and the table it was made against: made only onto that table, with nothing moved
/// on it since and no chain open.
#[derive(Debug, Clone)]
pub struct Held {
    actions: Vec<DuelAction>,
    seat: Option<i32>,
    cursor: usize,
    /// The watches it spent, which stand again where it is taken back.
    spent: Vec<Watch>,
    /// It is a step of a turn's opening, which goes on once it is made.
    auto: bool,
}

/// What of the person's waits on Ai.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // Each is said of the wait on its own.
pub struct Answering {
    /// The watches that were set off and wait for Ai, who is woken with them as soon as it is free.
    pub fired: Vec<Hit>,
    /// A phase change held while Ai decides whether to respond before it.
    pub held: Option<Held>,
    /// Ai is answering what set a watch off.
    pub going: bool,
    /// Whoever wakes Ai is asked to stop it: its answer would land on a table moved on.
    pub(crate) stops: bool,
    /// Moves were taken back since Ai last read; its next cue says so.
    pub(crate) took_back: bool,
    /// The table was put back by Undo or Redo, and the person has not moved on it since: nobody is cued on it. Cued at once, the
    /// app's turn was played again under the person's hand, and Undo could never go back past it.
    pub(crate) put_back: bool,
    /// The answer that Undo or Redo came under: asked in the person's words, it goes on, and moves nothing.
    late: Option<u64>,
    /// That it waits since then has been said, or stood in the open log to be read.
    told: bool,
    /// How much of the log Ai has read.
    pub(crate) read: Option<usize>,
    /// The held change is being made.
    releasing: bool,
    /// The seat the watches were left for.
    seat: Option<i32>,
}

/// A move of the person's, as Ai's watches are held to it.
#[derive(Clone, Copy)]
pub(super) struct Watched {
    /// The seat Ai watches as.
    watcher: i32,
    person: i32,
}

impl Duels {
    /// `watcher`: the seat Ai watches the person's moves as; none where it does not: turned off, not at this table, one
    /// player's, a replay, or the app's own search in its seat, which plays by the table itself.
    pub(crate) fn watcher(&self, app: &App) -> Option<i32> {
        let (settings, game) = (app.settings(), self.game.as_ref()?);
        let sits = settings.ai.enabled && !self.networked() && !game.state.solo && self.replay.is_none();
        let model = settings.duel.ai_triggers && settings.duel.ai_player != SEARCH;
        (sits && model).then_some(settings.duel.ai_seat)
    }

    /// Whether a change held for Ai is being made now.
    pub(super) fn releases(&self) -> bool {
        self.ai.answer.releasing
    }

    /// `waitingOnAi`: whether the person's moves on the table wait now.
    pub fn waits_on_ai(&self) -> bool {
        let answer = &self.ai.answer;
        answer.going || answer.held.is_some() || !answer.fired.is_empty()
    }

    /// `forgetTriggers(clearWatches)`: everything about Ai's answers let go of.
    pub(super) fn forget_answers(&mut self, watches: bool) {
        if watches {
            self.ai.watches = Vec::new();
        }
        let answer = &mut self.ai.answer;
        (answer.fired, answer.held, answer.going) = (Vec::new(), None, false);
    }

    /// `otherDuel(byAi)`: another duel comes to the table. Ai's answer to the last one ends with it, but for the answer that deals
    /// the new one; a cue kept for it is dropped, and no turn of the new duel has been asked for.
    pub(super) fn other_duel(&mut self, by_ai: bool) {
        if let Some(session) = self.ai.session.clone().filter(|_| !by_ai) {
            self.ai.ends = Some(session);
        }
        self.forget_answers(true);
        self.hands = <(Vec<DuelGame>, Vec<DuelGame>)>::default();
        (self.ai.queued, self.ai.asked_turn, self.ai.answer.put_back) = (None, None, false);
    }

    /// `tablePutBack()`: Undo or Redo put the table back. Whatever Ai's seat was at for the table before it ends, and it waits
    /// for the person.
    pub(super) fn table_put_back(&mut self, app: &App) {
        self.stop_the_search();
        match app.held::<AiState>().and_then(AiState::under_way) {
            // Cut short, the move is still owed: its turn is asked for again once the person has moved.
            Some((_, true)) => (self.ai.ends, self.ai.asked_turn) = (self.ai.session.clone(), None),
            // What the person asked in words is answered, and paid for once; its turn, where it has played it, is not owed.
            under => self.ai.answer.late = under.map(|(run, _)| run),
        }
        // A cue kept for when Ai is free was for that table; words the person typed to it are still theirs to have answered.
        self.ai.queued.take_if(|(_, own)| kotlin::is_blank(own));
        self.ai.answer.put_back = true;
    }

    /// What the log's foot would say on a table put back that waits for the person, said once as it comes to wait, on a phone
    /// whose log is shut: who waits, and the button there that asks for the move.
    pub(super) fn waits_in_the_log(&mut self, app: &App) -> Option<String> {
        let waits = if self.search_waits(app) {
            let (who, _) = self.the_apps_seat(app).unwrap_or_default();
            Some(format!("{who} waits for you: move, or press Go on in the Log."))
        } else if self.ai_waits(app) && self.cue_now(app) == AiCue::YourMove {
            let press = Cue::YourMove.both().0;
            Some(format!("{} waits for you: move, or press {press} in the Log.", ai_name(app)))
        } else {
            None
        };
        let told = std::mem::replace(&mut self.ai.answer.told, waits.is_some());
        let phone = matches!(app.builder.form, Form::Phone { .. });
        let shut = self.log_place() != Some(LogPlace::Rail) && !self.log_open();
        waits.filter(|_| phone && shut && !told)
    }

    /// `lateMove(actions)`: why Ai moves nothing now: it was asked at a table that the person has since put back.
    pub(super) fn late_move(&self, app: &App, actions: &[DuelAction]) -> Option<&'static str> {
        let late = self.ai.answer.late?;
        let its = matches!(self.acting, Some(Acting::Hand | Acting::Peek)) && !self.auto_acting;
        let dice = |a: &DuelAction| matches!(a, DuelAction::OpeningRoll(_) | DuelAction::GoFirst(_));
        let moves = actions.iter().any(|a| !a.social() && !dice(a));
        let run = app.held::<AiState>().and_then(AiState::under_way).map(|(run, _)| run);
        (its && moves && run == Some(late)).then_some(LATE)
    }

    /// `goOn()`: the person asked Ai's seat to go on from the table as it stands, so the turn begun there is asked for.
    pub(super) fn go_on(&mut self) {
        if std::mem::take(&mut self.ai.answer.put_back) {
            self.ai.asked_turn = self.state().map(|s| s.turn);
        }
    }

    /// `personMoved(before)`: the person moved on `before`. A turn of Ai's begun, or moves of its made, in what they took back are
    /// owed again; where all of it was put back by Redo, nothing is.
    pub(super) fn person_moved(&mut self, before: &DuelGame) {
        if !std::mem::take(&mut self.ai.answer.put_back) {
            return;
        }
        let gone = before.entries.get(before.cursor..).unwrap_or_default();
        let its = gone.iter().any(|e| e.by.as_ref().is_some_and(|by| by.by == Provenance::AI));
        if its || self.ai.asked_turn.is_some_and(|asked| asked > before.state.turn) {
            self.ai.asked_turn = None;
        }
    }

    /// `acrossTheTable`: whether Ai sits across a table from the person and is to know its own seat's cards alone.
    pub(crate) fn across(&self, app: &App) -> bool {
        self.game.as_ref().is_some_and(|g| !g.state.solo)
            && self.net.role.is_none()
            && app.settings().duel.ai_knowledge != brief::FULL
    }

    /// Ai's watches were left for a hand: they go when it sits at the other seat, and not because the page was opened again.
    pub(super) fn follow_the_seat(&mut self, app: &App) {
        let seat = app.settings().duel.ai_seat;
        if self.ai.answer.seat.replace(seat).is_some_and(|was| was != seat) {
            self.forget_answers(true);
        }
    }

    /// Whether `actions` are a move of the person's that Ai's watches are held to. Every move on the table that is not Ai's
    /// own is the person's, on Ai's cards too; how a turn of Ai's opens is Ai's.
    pub(super) fn watched(&self, app: &App, actions: &[DuelAction], seat: Option<i32>) -> Option<Watched> {
        let watcher = self.watcher(app)?;
        let ai = self.acting.is_some() && !self.auto_acting;
        let opens = self.auto_acting && seat == Some(watcher);
        let moves = actions.iter().any(|a| !a.social());
        (moves && !ai && !opens).then_some(Watched { watcher, person: 1 - watcher })
    }

    /// What a move of the person's comes to before it is made: none to make it now, else whether it was taken, held for Ai.
    pub(super) fn holds(
        &mut self,
        app: &App,
        actions: &[DuelAction],
        seat: Option<i32>,
        at: Watched,
    ) -> Result<Option<bool>, Thrown> {
        let answer = &self.ai.answer;
        if answer.releasing {
            return Ok(None);
        }
        if answer.held.is_some() || answer.going || !answer.fired.is_empty() {
            self.problem = Some(if answer.held.is_some() { HELD } else { WAITS }.into());
            return Ok(Some(false));
        }
        if !actions.iter().any(|a| matches!(a, DuelAction::Phase(_) | DuelAction::EndTurn)) {
            return Ok(None);
        }
        let live = self.live_watches();
        let leaves = Trigger::PhaseLeave;
        let Some(g) = self.game.as_ref().filter(|_| live.iter().any(|w| w.on.iter().any(|k| k == leaves.key()))) else {
            return Ok(None);
        };
        let entry = |a: &DuelAction| DuelEntry { i: 0, at: 0, seat, group: 0, action: a.clone(), by: None, fx: None };
        let entries: Vec<DuelEntry> = actions.iter().map(entry).collect();
        let seen = duel_triggers::happenings(&g.state, &entries, &self.pool(app), at.watcher, Some(at.person))?;
        let leaving: Vec<_> = seen.into_iter().filter(|h| h.kind == leaves).collect();
        let hits = duel_triggers::hits(&live, &leaving, at.watcher, &|_| 0);
        if hits.is_empty() {
            return Ok(None);
        }
        // Tried whole first, so that a change that is held is one the table will take.
        if let Some(why) = g.act(actions, seat, self.now(), false, None, &[])?.problem {
            self.problem = Some(why);
            return Ok(Some(false));
        }
        let (cursor, auto) = (g.cursor, self.auto_acting);
        self.problem = None;
        let spent = self.fire(hits);
        self.ai.answer.held = Some(Held { actions: actions.to_vec(), seat, cursor, spent, auto });
        Ok(Some(true))
    }

    /// The move was made on the table `before`: the watches it sets off.
    pub(super) fn sets_off(&mut self, app: &App, before: &DuelGame, at: Watched) -> Result<(), Thrown> {
        let live = self.live_watches();
        let Some(g) = self.game.as_ref().filter(|_| !live.is_empty()) else { return Ok(()) };
        let fresh = g.entries.get(before.cursor..g.cursor).unwrap_or_default();
        let pool = self.pool(app);
        let mut seen = duel_triggers::happenings(&before.state, fresh, &pool, at.watcher, Some(at.person))?;
        // What it was held for was asked already.
        seen.retain(|h| !self.ai.answer.releasing || h.kind != Trigger::PhaseLeave);
        let counted = OnceCell::new();
        let summons = |seat: i32| {
            let n = counted.get_or_init(|| duel_triggers::summons_this_turn(g, &pool).unwrap_or_default());
            usize::try_from(seat).ok().and_then(|i| n.get(i)).copied().unwrap_or(0)
        };
        let hits = duel_triggers::hits(&live, &seen, at.watcher, &summons);
        self.fire(hits);
        Ok(())
    }

    /// `fire(hits)`: they wait for Ai, and the watches that were for once are spent.
    fn fire(&mut self, hits: Vec<Hit>) -> Vec<Watch> {
        let gone: Vec<Watch> = hits.iter().map(|h| h.watch.clone()).filter(|w| w.once).collect();
        self.ai.watches.retain(|w| gone.iter().all(|g| g.id != w.id));
        self.ai.answer.fired.extend(hits);
        gone
    }

    /// `releaseHeld()`: the change held for Ai made now, Ai having answered or the person not waiting; where Ai responded, the
    /// person moves the phase on again once the chain is done.
    pub(crate) fn release_held(&mut self, app: &App) {
        let Some(held) = self.ai.answer.held.take() else { return };
        let Some(g) = self.game.as_ref().filter(|_| self.replay.is_none() && !self.networked()) else { return };
        // Ai's words are no response; a move of its is.
        let since = g.played().get(held.cursor..);
        let moved = since.is_none_or(|since| since.iter().any(|e| !e.action.social()));
        if moved || !g.state.chain.is_empty() {
            self.problem = Some(RESPONDED.into());
            // Made again at once, a turn's opening would wake Ai a second time for the same step.
            self.auto_turn = None;
            return;
        }
        let acting = self.acting.take();
        (self.ai.answer.releasing, self.auto_acting) = (true, held.auto);
        self.act(app, &held.actions, held.seat);
        (self.ai.answer.releasing, self.auto_acting) = (false, false);
        self.acting = acting;
        self.resume_turn(app);
    }

    /// `dropHeld()`: the held change taken back, and what it spent put back. Ai is not asked, or asked no more, about a change
    /// nobody makes.
    fn drop_held(&mut self) -> bool {
        let Some(held) = self.ai.answer.held.take() else { return false };
        let answer = &mut self.ai.answer;
        answer.stops |= answer.going;
        (answer.going, answer.fired) = (false, Vec::new());
        for w in held.spent {
            if self.ai.watches.iter().all(|kept| kept.id != w.id) {
                self.ai.watches.push(w);
            }
        }
        true
    }

    /// `dontWait()`: the person goes on without Ai's answer.
    pub(crate) fn dont_wait(&mut self, app: &App) {
        self.ai.answer.stops |= self.ai.answer.going;
        self.answered(app);
    }

    /// Ai has answered, or stopped: the person's moves go on, and a change held for it is made.
    pub(crate) fn answered(&mut self, app: &App) {
        (self.ai.answer.going, self.ai.answer.fired) = (false, Vec::new());
        self.release_held(app);
        self.resume_turn(app);
    }

    /// Whether Undo is spent on what waits: a held change is taken back first, since it is not on the table yet; and a move Ai
    /// is answering is not taken back under its answer.
    pub(super) fn undoes_the_wait(&mut self) -> bool {
        if self.drop_held() {
            self.auto_turn = None;
            return true;
        }
        if self.waits_on_ai() {
            self.problem = Some(FIRST.into());
            return true;
        }
        false
    }

    /// The log goes from `was` to what it is now by a move taken back: Ai's place in it goes back to where the two part.
    pub(super) fn reads_from(&mut self, was: &DuelGame) {
        let Some(g) = &self.game else { return };
        let parts = was.played().iter().zip(g.played()).take_while(|(a, b)| a == b).count();
        let answer = &mut self.ai.answer;
        if answer.read.is_some_and(|read| parts < read) {
            (answer.read, answer.took_back) = (Some(parts), true);
        }
    }
}
