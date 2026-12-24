//! `CrewSchedules.kt`'s keeping: the synced list of schedules, this desk's own id, and what this desk said yes to, which is
//! kept here and never synced. Its clock and its runs come with the crews (R6.7d).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::crew::schedules::{self as core, CONFIRMED_PATH, Confirmed, PATH, Schedule};
use neue_core::kotlin;

use super::uuid;
use crate::remote::{Files, kept};

/// `DESK_FILE`: under Ai's folder, this device's alone.
pub const DESK_FILE: &str = "run/desk-id";

/// The schedules, for every thread that asks.
pub struct Schedules {
    files: Arc<dyn Files>,
    turn: Mutex<()>,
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
        Self { files, turn: Mutex::new(()) }
    }

    fn turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `desk`: this desk's own id, when it has one.
    fn id(&self) -> Option<String> {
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

    fn write(&self, next: &[Schedule]) -> Result<(), String> {
        self.files.write(PATH, Some(&core::write(next).map_err(|why| why.what)?))
    }

    fn confirmed(&self) -> Confirmed {
        core::read_confirmed(self.files.read(CONFIRMED_PATH).as_deref())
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
        kept(&*self.files, CONFIRMED_PATH)?;
        let mut next = self.confirmed();
        match next.0.iter_mut().find(|(of, _)| *of == s.id) {
            Some((_, kept)) => *kept = print.to_string(),
            None => next.0.push((s.id, print.to_string())),
        }
        self.files.write(CONFIRMED_PATH, Some(&core::write_confirmed(&next).map_err(|why| why.what)?))
    }

    /// `pause(id, paused)`.
    ///
    /// # Errors
    ///
    /// It was not kept.
    pub fn pause(&self, id: &str, paused: bool) -> Result<(), String> {
        let _turn = self.turn();
        let mut all = self.read();
        // Nothing of that name leaves the file as it is: one that did not read is never written over with nothing.
        let Some(s) = all.iter_mut().find(|s| s.id == id) else { return Ok(()) };
        s.paused = paused;
        self.write(&all)
    }
}
