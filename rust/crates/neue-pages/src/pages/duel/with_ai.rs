//! What Ai has at the table: the watches it left (`DuelAiWatch`), the deck it named as the other seat's (`SearchSeat.opponent`),
//! a deck's combos, and its lines played out a step at a time (`DuelCombos.playOut`). Waking it for what a watch saw, and the
//! person's moves waiting on its answer, come with Ai at the table (R7.8).

use std::rc::{Rc, Weak};

use neue_core::duel::Thrown;
use neue_core::duel::action::{DuelAction, Note};
use neue_core::duel::ai::combos::{self, ComboBook, ComboRun, Playing};
use neue_core::duel::ai::duel_triggers::{self, Watch};
use neue_core::duel::net::duel_host;
use neue_core::duel::search::search_version::SearchVersion;
use neue_core::duel::search::worlds::Prior;
use neue_core::duel::state::DuelState;
use neue_core::duel::text::hand_words;

use super::answering::Answering;
use super::at_table::{Cue, Keys, Want};
use super::duels::{Acting, Duels};
use super::matches::ON_THE_TABLE;
use super::net::Role;
use super::reviews::{field_of, prior_of, version_in_use};
use super::store::Kept;
use crate::shell::App;

/// `SearchSeat.Opponent`: the deck Ai named as the other seat's, for the duel it was named in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Opponent {
    pub duel: String,
    pub name: String,
    /// The deck's id, by which the playbook's notes on it are found.
    pub deck_id: Option<String>,
    pub main: Vec<i32>,
}

/// What Ai has at the table.
#[derive(Default)]
pub struct WithAi {
    /// Its private plan for what it would answer: never in the log, the record or the network.
    pub(super) watches: Vec<Watch>,
    /// The last watch's id.
    left: i32,
    pub(crate) opponent: Option<Opponent>,
    /// What waits on its answer.
    pub answer: Answering,
    /// The duel's own conversation with it, by its id: the log always talks into it.
    pub(super) session: Option<String>,
    /// Its next cue begins a new one.
    pub(super) fresh: bool,
    /// The person responds on the table, and Ai waits until they say they are done.
    pub(super) responding: bool,
    /// The turn it was last asked to play.
    pub(super) asked_turn: Option<i32>,
    /// A cue given while it answered.
    pub(super) queued: Option<(Cue, String)>,
    /// What was asked of it with the table in hand.
    pub(super) wants: Vec<Want>,
    /// Its conversation about a duel that is no longer on the table: an answer of it under way is to end.
    pub(super) ends: Option<String>,
    /// What the page's effect last went by.
    pub(super) looked: Option<Keys>,
    /// A line is being played out, a step at a time.
    playing: Weak<()>,
    /// The person asked that to stop.
    pub stop: bool,
}

impl WithAi {
    /// A line begun: it is being played for as long as what this gives is kept, however the line ends or is let go of.
    pub(crate) fn plays(&mut self) -> Rc<()> {
        let held = Rc::new(());
        (self.playing, self.stop) = (Rc::downgrade(&held), false);
        held
    }

    /// Whether a line is being played out.
    pub fn playing(&self) -> bool {
        self.playing.strong_count() > 0
    }
}

/// A line on its way: checked whole, then played a step at a time.
pub(crate) struct Line {
    /// Its steps, and the tags of the effects a Shortcut among them uses.
    run: ComboRun,
    seat: i32,
    /// Whose eyes read back what each step did.
    viewer: Option<i32>,
    /// The duel it was checked on, and who holds its table: it is played there alone (B434).
    on: (String, Option<Role>),
    /// How many are played, and what each did.
    pub done: usize,
    said: Vec<String>,
}

/// `PlayReport`: what came of a line.
pub(crate) struct Played {
    pub text: String,
    pub done: usize,
}

impl Line {
    fn report(&self, head: String) -> Played {
        let lines: Vec<String> = std::iter::once(head).chain(self.said.iter().cloned()).collect();
        Played { text: lines.join("\n"), done: self.done }
    }
}

impl Duels {
    // ---- its watches -------------------------------------------------------------------------------------------------

    /// `watch(w)`: kept under the next id.
    pub(crate) fn leave_watch(&mut self, w: Watch) -> Watch {
        self.ai.left += 1;
        let kept = Watch { id: self.ai.left, ..w };
        self.ai.watches.push(kept.clone());
        kept
    }

    /// `unwatch(id)`: that one, or all; how many went.
    pub(crate) fn unwatch(&mut self, id: Option<i32>) -> usize {
        let before = self.ai.watches.len();
        self.ai.watches.retain(|w| id.is_some_and(|id| w.id != id));
        before - self.ai.watches.len()
    }

    /// `liveWatches()`: a turn's watch is gone with its turn.
    pub(crate) fn live_watches(&mut self) -> Vec<Watch> {
        let Some(turn) = self.game.as_ref().map(|g| g.state.turn) else { return Vec::new() };
        self.ai.watches = duel_triggers::alive(&self.ai.watches, turn);
        self.ai.watches.clone()
    }

    /// Every watch, those of a turn gone by among them.
    pub(crate) fn watches(&self) -> usize {
        self.ai.watches.len()
    }

    // ---- what it guesses from -----------------------------------------------------------------------------------------

    /// `SearchSeat.opponent`, while it is this duel's and has a list that `seat` may guess from. The very list dealt to the other
    /// seat is a secret kept from this one, whoever named it: its name brings the matchup's notes, never its cards. A copy of it
    /// under another id is the same list, and so is the deck dealt, edited since.
    pub(super) fn named(&self, seat: i32) -> Option<&Opponent> {
        let header = &self.game.as_ref()?.header;
        let other = usize::try_from(1 - seat).ok().and_then(|i| header.seats.get(i));
        let sorted = |main: &[i32]| {
            let mut main = main.to_vec();
            main.sort_unstable();
            main
        };
        let dealt = |o: &Opponent| other.is_some_and(|s| s.deck_id == o.deck_id || sorted(&s.main) == sorted(&o.main));
        self.ai.opponent.as_ref().filter(|o| o.duel == header.id && !o.main.is_empty() && !dealt(o))
    }

    /// `SearchSeat.prior(g, seat, knows)`: the other seat's list where the seat may see everything, else the deck Ai named for
    /// this duel, else the field's hand traps as last read; and the name of the deck it named, when that is what it is.
    pub(crate) fn guess(&self, app: &App, seat: i32, full: bool) -> (Prior, Option<String>) {
        let decklist = |main: Vec<i32>| Prior::Decklist { main, extra: Vec::new() };
        let Some(g) = &self.game else { return (Prior::Blank, None) };
        let other = usize::try_from(1 - seat).ok().and_then(|i| g.header.seats.get(i));
        if let Some(other) = other.filter(|s| full && !s.main.is_empty()) {
            return (decklist(other.main.clone()), None);
        }
        if let Some(named) = self.named(seat) {
            return (decklist(named.main.clone()), Some(named.name.clone()));
        }
        (prior_of(field_of(app).map(|(cards, _)| cards).unwrap_or_default()), None)
    }

    // ---- combos ------------------------------------------------------------------------------------------------------

    /// `combos(deckId)`: a deck's; none for a file that does not read, which is never written over.
    pub(crate) fn combos(&self, deck: &str) -> Result<ComboBook, String> {
        match self.store.read(&combos::path(deck), |text| Some(ComboBook::decode(text))) {
            Kept::Read(book) => Ok(book),
            Kept::None => Ok(ComboBook::default()),
            Kept::Unread => Err("This deck's combos could not be read from the disk just now. Try again.".into()),
        }
    }

    /// `saveCombos(deckId, book)`.
    pub(crate) fn save_combos(&self, deck: &str, book: &ComboBook) -> Result<(), String> {
        self.store.write(&combos::path(deck), &book.encode())
    }

    // ---- its moves ---------------------------------------------------------------------------------------------------

    /// `does` with every move in it Ai's own (`aiActing`): never the person's next one put where they chose to insert it.
    pub(crate) fn as_ai<R>(&mut self, peek: bool, does: impl FnOnce(&mut Self) -> R) -> R {
        let past = self.insert_after.take();
        let was = self.acting.replace(if peek { Acting::Peek } else { Acting::Hand });
        let done = does(self);
        self.acting = was;
        self.insert_after = past;
        done
    }

    /// The one way what Ai's seat cannot see is told to it: `sees` is read off the table and handed back only once the `line`
    /// that says it looked is in this duel's log and in its file. Why it is told nothing, otherwise.
    pub(crate) fn looks<T>(
        &mut self,
        app: &App,
        line: &str,
        seat: i32,
        sees: impl FnOnce(&DuelState) -> T,
    ) -> Result<T, String> {
        // The line would be the replay's, and a match of Ai's takes none.
        if self.replay.is_some() {
            return Err("A replay is open on the table; the person must close it first.".into());
        }
        if self.spectating() {
            return Err(ON_THE_TABLE.into());
        }
        if self.networked() {
            return Err("This table is two people's: you look at nobody's cards there.".into());
        }
        let Some(was) = self.game.clone() else { return Err("There is no duel on the table.".into()) };
        let made = self.as_ai(true, |d| {
            d.act(app, &[DuelAction::Note(Note { text: line.to_string(), seat: Some(seat) })], Some(seat))
        });
        let stands = self.game.as_ref().is_some_and(|g| g.header.id == was.header.id && g.cursor > was.cursor);
        if !made || !stands {
            let why = self.problem.clone().unwrap_or_else(|| "the table refused it".into());
            return Err(format!("That you looked could not be written in the log, so you are told nothing: {why}"));
        }
        if !self.is_kept() {
            return Err("That you looked could not be kept in the duel's file, so you are told nothing.".into());
        }
        Ok(sees(&was.state))
    }

    /// `playOut(steps, seat, …, guard = true)` up to its first step: the line checked whole, or why nothing is played.
    pub(crate) fn line(
        &self,
        app: &App,
        steps: &[String],
        seat: i32,
        viewer: Option<i32>,
    ) -> Result<Result<Line, String>, Thrown> {
        let Some(g) = &self.game else { return Ok(Err("There is no duel on the table.".into())) };
        if self.replay.is_some() {
            return Ok(Err("A replay is open on the table; close it first.".into()));
        }
        let (pool, written) = (self.pool(app), self.shortcuts().as_deref().cloned());
        let with = Playing { catalog: &pool, secret: g.header.seed, shortcuts: written, guess: None, over: true };
        let plan = combos::plan(&g.state, seat, steps, with)?;
        if let Some(why) = plan.problem {
            return Ok(Err(format!("Nothing was played. {why}")));
        }
        let plan = combos::redacted(&g.state, seat, &plan, &pool)?;
        if let Some(why) = combos::reach(&g.state, seat, &plan)? {
            let words = "a player does not do that to a card they cannot see.";
            return Ok(Err(format!("Nothing was played. {why}: {words}")));
        }
        let on = (g.header.id.clone(), self.net.role);
        Ok(Ok(Line { run: plan, seat, viewer, on, done: 0, said: Vec::new() }))
    }

    /// The next step of a line, each its own step of undo; what came of the line when that was its last, or it stopped.
    pub(crate) fn line_on(&mut self, app: &App, line: &mut Line) -> Result<Option<Played>, Thrown> {
        let (of, done) = (line.run.steps.len(), line.done);
        let Some((text, actions)) = line.run.steps.get(done).cloned() else {
            return Ok(Some(line.report(format!("Played all {}:", hand_words::steps(of)))));
        };
        if self.ai.stop {
            return Ok(Some(line.report(format!("Stopped by the person after {done} of {}:", hand_words::steps(of)))));
        }
        let same = self.game.as_ref().is_some_and(|g| g.header.id == line.on.0);
        if !same || self.replay.is_some() || self.net.role != line.on.1 {
            return Ok(Some(line.report(format!(
                "Stopped after {done} of {}: another table was opened meanwhile, and the rest was not played there. What was played:",
                hand_words::steps(of)
            ))));
        }
        let before = self.game.as_ref().map_or(0, |g| g.cursor);
        if !self.as_ai(false, |d| d.act_tagged(app, &actions, Some(line.seat), line.run.tags(done))) {
            let why = self.problem.clone().unwrap_or_else(|| "refused".into());
            return Ok(Some(line.report(format!(
                "Played {done} of {of}; \u{201c}{text}\u{201d} no longer fits the table: {why}. What was played:"
            ))));
        }
        line.done += 1;
        let did: Vec<String> = match &self.game {
            Some(g) => duel_host::lines(g, before, line.viewer, &self.pool(app))?.into_iter().map(|l| l.text).collect(),
            None => vec!["sent to the host".into()],
        };
        let did = Some(did.join("; ")).filter(|d| !neue_core::kotlin::is_blank(d));
        let did = did.unwrap_or_else(|| "no change on the table".into());
        line.said.push(format!("{}. {text} \u{2192} {did}", line.done));
        Ok((line.done == of).then(|| line.report(format!("Played all {}:", hand_words::steps(of)))))
    }

    /// The search in use (`Ladders.inUse`).
    pub(crate) fn version(&self) -> SearchVersion {
        version_in_use(&self.store)
    }
}

#[cfg(test)]
mod tests {
    use neue_core::duel::log::{DuelHeader, SeatSetup};

    use super::{App, Duels, Opponent};
    use crate::builder::BuilderState;
    use crate::faces::Faces;
    use crate::shell::Held;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;

    /// `AiAcrossTheTableTest.theirVeryListIsNeverRead`: named by its id, by a copy of it in another order or edited since, the
    /// list dealt to them is never what is guessed from; any other deck is, and only for the duel it was named in.
    #[test]
    fn their_very_list_is_never_read() {
        let seat = |id: &str, main: &[i32]| SeatSetup {
            deck_id: Some(id.into()),
            main: main.to_vec(),
            ..SeatSetup::default()
        };
        let builder = BuilderState::new(Vec::new(), Deck::default(), "abc", StoredGroups::default(), "2026-12-15");
        let mut duels = Duels::make(&App::new(builder, Faces::new()));
        let theirs: Vec<i32> = (900_000_001..900_000_009).collect();
        let seats = vec![seat("lanterns", &theirs), seat("own", &[900_000_020; 8])];
        let header = DuelHeader { id: "one".into(), seats, ..DuelHeader::default() };
        duels.game = Some(neue_core::duel::log::DuelGame::start(&header, 0).expect("a duel"));
        let mut read = |duel: &str, id: &str, main: Vec<i32>| {
            let named = Opponent { duel: duel.into(), name: "Named".into(), deck_id: Some(id.into()), main };
            duels.ai.opponent = Some(named);
            duels.named(1).is_some()
        };
        assert!(!read("one", "lanterns", theirs.clone()));
        assert!(!read("one", "lanterns", vec![900_000_030; 8]), "edited since");
        assert!(!read("one", "copy", theirs.iter().rev().copied().collect()), "a copy of it");
        assert!(read("one", "other", vec![900_000_030; 8]));
        assert!(!read("two", "other", vec![900_000_030; 8]), "another duel's");
    }
}
