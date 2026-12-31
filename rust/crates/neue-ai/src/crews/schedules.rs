//! `CrewSchedules.kt`'s keeping: the synced list of schedules, this desk's own id, and what this desk said yes to, which is
//! kept here and never synced. Its clock and its runs are [`super::schedule_runs`]'s.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::crew::schedules::{self as core, CONFIRMED_PATH, Confirmed, PATH, Schedule};
use neue_core::kotlin;

use super::{take, uuid};
use crate::remote::{Files, kept, unknown};

/// `DESK_FILE`: under Ai's folder, this device's alone.
pub const DESK_FILE: &str = "run/desk-id";

/// The schedules, for every thread that asks.
pub struct Schedules {
    files: Arc<dyn Files>,
    /// Whose turn it is, and the schedules that stand ahead of the clock, by how many ticks in a row (B418): counted here
    /// alone, never by the clock.
    turn: Mutex<Vec<(String, i32)>>,
}

impl std::fmt::Debug for Schedules {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Schedules")
    }
}

impl Schedules {
    /// Those kept in `files`.
    #[must_use]
    pub fn new(files: Arc<dyn Files>) -> Self {
        Self { files, turn: Mutex::default() }
    }

    fn turn(&self) -> MutexGuard<'_, Vec<(String, i32)>> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `desk`: this desk's own id, when it has one.
    #[must_use]
    pub fn id(&self) -> Option<String> {
        self.files.read(DESK_FILE).map(|id| kotlin::trim(&id).to_string()).filter(|id| !id.is_empty())
    }

    /// `desk`: this desk's own id, made once, never synced, and made anew after Forget everything.
    ///
    /// # Errors
    ///
    /// It has none and none could be kept.
    pub fn desk(&self) -> Result<String, String> {
        let _turn = self.turn();
        kept(&*self.files, DESK_FILE)?;
        if let Some(id) = self.id() {
            return Ok(id);
        }
        let id = uuid()?;
        self.files.write(DESK_FILE, Some(&id)).map(|()| id)
    }

    /// `read()`.
    #[must_use]
    pub fn read(&self) -> Vec<Schedule> {
        core::read(self.files.read(PATH).as_deref())
    }

    /// The list, to be written again: one that is there and does not read is never taken for none.
    fn known(&self) -> Result<Vec<Schedule>, String> {
        core::read_or_none(kept(&*self.files, PATH)?.as_deref()).ok_or_else(|| unknown(PATH))
    }

    fn write(&self, next: &[Schedule]) -> Result<(), String> {
        self.files.write(PATH, Some(&core::write(next).map_err(|why| why.what)?))
    }

    fn confirmed(&self) -> Confirmed {
        core::read_confirmed(self.files.read(CONFIRMED_PATH).as_deref())
    }

    /// The yeses, to be written again: what was read, and not what a second look would find (B1423).
    fn yeses(&self) -> Result<Confirmed, String> {
        Ok(core::read_confirmed(kept(&*self.files, CONFIRMED_PATH)?.as_deref()))
    }

    /// This desk's own id, where it has one: looking makes none.
    #[must_use]
    pub fn this_desk(&self) -> Option<String> {
        self.id()
    }

    /// Every schedule, each with whether it runs here as it stands (`runsHere`): made here, and what it is now is what this
    /// desk said yes to.
    #[must_use]
    pub fn standing(&self) -> Vec<(Schedule, bool)> {
        let (desk, confirmed) = (self.id().unwrap_or_default(), self.confirmed());
        self.read()
            .into_iter()
            .map(|s| {
                let here = core::confirmed_here(&s, &desk, &confirmed);
                (s, here)
            })
            .collect()
    }

    /// `confirmFromRemote(id, print, device)`: a yes from a paired phone, already checked as its owner's: to the schedule
    /// it was shown, and to no other.
    ///
    /// # Errors
    ///
    /// It is another desk's, it changed since, or the yes could not be kept.
    pub fn confirm_from_remote(&self, id: &str, print: &str) -> Result<(), String> {
        let _turn = self.turn();
        let desk = self.id();
        let found = self.read().into_iter().find(|s| s.id == id && Some(&s.desk) == desk.as_ref());
        let s = found.ok_or("That schedule is not this desk's.")?;
        if core::print(&s) != print {
            return Err(
                "That schedule is not as your phone showed it: it changed since, or your phone and desk are on \
                        different versions (update both). Look at it again, then confirm."
                    .to_string(),
            );
        }
        self.keep_yes(&s)
    }

    /// `keepYes(s)`: this desk's yes to `s` as it is now.
    fn keep_yes(&self, s: &Schedule) -> Result<(), String> {
        let (mut next, print) = (self.yeses()?, core::print(s));
        match next.0.iter_mut().find(|(of, _)| *of == s.id) {
            Some((_, kept)) => *kept = print,
            None => next.0.push((s.id.clone(), print)),
        }
        self.files.write(CONFIRMED_PATH, Some(&core::write_confirmed(&next).map_err(|why| why.what)?))
    }

    /// `add(s)`: one the person said yes to, on its card: this desk's, and its yes kept here.
    ///
    /// # Errors
    ///
    /// It was not kept.
    pub fn add(&self, s: &Schedule) -> Result<(), String> {
        let _turn = self.turn();
        let mut all = self.known()?;
        all.retain(|other| other.id != s.id);
        all.push(s.clone());
        self.write(&all)?;
        self.keep_yes(s)
    }

    /// `confirmAgain(id)`: one that changed on another device, or was never confirmed here: its whole card shown again by `ask`,
    /// and only on the person's yes does it run here. Whether they said so.
    ///
    /// # Errors
    ///
    /// Their yes was not kept.
    pub fn confirm_again(&self, id: &str, ask: &dyn Fn(&str) -> bool) -> Result<bool, String> {
        let desk = self.desk()?;
        let Some(s) = self.read().into_iter().find(|s| s.id == id && s.desk == desk) else { return Ok(false) };
        if !ask(&core::card(&s)) {
            return Ok(false);
        }
        let _turn = self.turn();
        self.keep_yes(&s).map(|()| true)
    }

    /// *Run it here instead* (improvement 108): the schedule `id` of another computer, which may be gone, shown whole by `ask` as it would run
    /// here, and on the person's yes made anew as this desk's, `name`, begun `now`, with the old one deleted: one desk alone runs it. Its id is a
    /// new one, for a schedule changed in place could be changed back where two devices' lists meet. Whether they said so.
    ///
    /// # Errors
    ///
    /// It is no other computer's, it changed while its card was open, or it was not kept: the old one stands then.
    pub fn take_over(
        &self,
        id: &str,
        (name, now): (&str, i64),
        ask: &dyn Fn(&Schedule, &str) -> bool,
    ) -> Result<bool, String> {
        let desk = self.desk()?;
        let was = self.read().into_iter().find(|s| s.id == id && s.desk != desk);
        let was = was.ok_or("That schedule is not another computer's any more.")?;
        let next = Schedule {
            id: take(&uuid()?, 8),
            desk,
            desk_name: name.to_string(),
            created_at: now,
            last_run: 0,
            last_conversation: String::new(),
            paused: false,
            ..was.clone()
        };
        if !ask(&was, &core::card(&next)) {
            return Ok(false);
        }
        let _turn = self.turn();
        let mut all = self.known()?;
        if !all.iter().any(|s| s.id == was.id && core::print(s) == core::print(&was)) {
            return Err("That schedule was changed or deleted while you looked at it. Look at it again.".to_string());
        }
        all.retain(|s| s.id != was.id);
        all.push(next.clone());
        // Its yes first: a list that could not be written leaves the old one as it was.
        self.keep_yes(&next)?;
        self.write(&all)?;
        Ok(true)
    }

    /// The yes to `id` taken back, where there is one.
    fn drop_yes(&self, id: &str) -> Result<(), String> {
        let mut next = self.yeses()?;
        let had = next.0.len();
        next.0.retain(|(of, _)| of != id);
        if next.0.len() == had {
            return Ok(());
        }
        self.files.write(CONFIRMED_PATH, Some(&core::write_confirmed(&next).map_err(|why| why.what)?))
    }

    /// `delete(id)`: the person's; Settings' Delete is its only caller. Its yes goes first (B753), so that the same schedule
    /// brought back by a sync asks again, and one that could not be deleted runs no more until it is confirmed.
    ///
    /// # Errors
    ///
    /// It is still there.
    pub fn delete(&self, id: &str) -> Result<(), String> {
        let _turn = self.turn();
        let mut all = self.known()?;
        let had = all.len();
        all.retain(|s| s.id != id);
        self.drop_yes(id)?;
        if all.len() == had { Ok(()) } else { self.write(&all) }
    }

    /// `forgetHere()`: this desk's out of the synced list and every other desk's kept, since a list merges a deletion as gone
    /// everywhere; and this desk's id and its yeses with them, so that it is a new desk after.
    ///
    /// # Errors
    ///
    /// One of them is still there.
    pub fn forget_here(&self) -> Result<(), String> {
        let _turn = self.turn();
        let all = self.known()?;
        let kept = core::forget(&all, &self.id().unwrap_or_default());
        if kept != all {
            self.write(&kept)?;
        }
        self.files.write(CONFIRMED_PATH, None)?;
        self.files.write(DESK_FILE, None)
    }

    /// Whether this desk has one that may run by itself: its clock ticks for nothing else.
    #[must_use]
    pub fn any_here(&self) -> bool {
        self.standing().iter().any(|(s, here)| *here && !s.paused)
    }

    /// `tick(now)`: what is due here at `now`, each handed to `run` with the conversation it begins; one whose last crew still
    /// works, as `live` says, is skipped. Kept as run before any of them is handed on: one that cannot be written down would run
    /// again every minute, each a paid crew.
    ///
    /// # Errors
    ///
    /// The list could not be read, or they could not be kept as run: none of them ran.
    pub fn tick(
        &self,
        now: i64,
        live: &dyn Fn(&Schedule) -> bool,
        run: &mut dyn FnMut(&Schedule, &str),
    ) -> Result<Vec<Schedule>, String> {
        let mut ahead = self.turn();
        let was = self.known()?;
        let desk = self.id().unwrap_or_default();
        *ahead = core::ahead(&was, now, &desk, &ahead);
        let long = |s: &Schedule| ahead.iter().any(|(id, ticks)| *id == s.id && *ticks >= core::AHEAD_TICKS);
        let righted = |s: &Schedule| if s.desk == desk && long(s) { core::righted(s, now) } else { s.clone() };
        let mut all: Vec<Schedule> = was.iter().map(righted).collect();
        let due = core::due(&all, now, &desk, &self.confirmed(), live);
        if due.run.is_empty() {
            if all != was {
                self.write(&all)?;
            }
            return Ok(due.skipped);
        }
        let conversation = |s: &Schedule| format!("sched-{}-{now}", s.id);
        for s in &due.run {
            for one in all.iter_mut().filter(|one| one.id == s.id) {
                *one = core::ran(one, now, &conversation(s));
            }
        }
        self.write(&all)?;
        for s in &due.run {
            run(s, &conversation(s));
        }
        Ok(due.skipped)
    }

    /// `losesDeck(deck)`: the deck was deleted (B1304): this desk's schedules on it alone are paused, or each would go on beginning a
    /// paid run on a deck that is not there. Whether any was.
    ///
    /// # Errors
    ///
    /// It was not kept.
    pub fn loses_deck(&self, deck: &str) -> Result<bool, String> {
        let _turn = self.turn();
        let here = self.id().unwrap_or_default();
        let mut all = self.known()?;
        let its = all.iter_mut().filter(|s| !s.paused && s.desk == here && s.profile.studies(deck));
        let paused = its.map(|s| s.paused = true).count() > 0;
        if paused {
            self.write(&all)?;
        }
        Ok(paused)
    }

    /// `pause(id, paused)`.
    ///
    /// # Errors
    ///
    /// It was not kept.
    pub fn pause(&self, id: &str, paused: bool) -> Result<(), String> {
        let _turn = self.turn();
        let mut all = self.known()?;
        // Nothing of that name leaves the file as it is.
        let Some(s) = all.iter_mut().find(|s| s.id == id) else { return Ok(()) };
        s.paused = paused;
        self.write(&all)
    }
}
