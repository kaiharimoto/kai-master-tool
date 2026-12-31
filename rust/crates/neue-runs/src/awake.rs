//! This computer kept awake while a swarm of the person's works, where they chose so in the start dialog
//! (`neue_core::ai::crew::crew_awake`). One look at a time watches over it, on a thread of its own: Windows may take seconds to agree.
//! It is let go of once nothing works any more, whatever ended that.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use neue_core::ai::crew::crew_awake::{self, KeptAwake};
use neue_host::awake::KeepAwake;
use neue_profile::DataRoot;

use super::crews::away;

/// What it is held for, as the system shows it.
const WHY: &str = "A swarm is working";
/// How often it is looked at whether one still does.
const EVERY: Duration = Duration::from_secs(5);
/// So many looks in a row that find nobody at work let go: between an answer and the next cue there is a moment without.
const STILL: u32 = 3;

/// What holds a computer awake.
pub trait Holds: Send {
    /// Asked to stay awake.
    ///
    /// # Errors
    ///
    /// Why it could not be, in words for the person.
    fn hold(&mut self) -> Result<(), String>;
    /// It may sleep again.
    fn release(&mut self);
}

impl Holds for KeepAwake {
    fn hold(&mut self) -> Result<(), String> {
        Self::hold(self, WHY)
    }

    fn release(&mut self) {
        Self::release(self);
    }
}

/// The switch of this computer, and what is held by it.
pub struct Awake {
    root: DataRoot,
    on: AtomicBool,
    watched: AtomicBool,
    every: Duration,
    holds: Mutex<Box<dyn Holds>>,
}

impl Awake {
    /// As it was chosen on this computer.
    pub fn new(root: DataRoot) -> Self {
        Self::with(root, Box::new(KeepAwake::default()), EVERY)
    }

    pub(crate) fn with(root: DataRoot, holds: Box<dyn Holds>, every: Duration) -> Self {
        let text = root.read(&path()).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let on = AtomicBool::new(crew_awake::read(text.as_deref()).swarms);
        Self { root, on, watched: AtomicBool::new(false), every, holds: Mutex::new(holds) }
    }

    /// Whether the person chose it.
    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }

    /// It is chosen, or no longer: kept on this computer alone.
    ///
    /// # Errors
    ///
    /// It could not be kept. It holds until the app closes all the same.
    pub fn choose(&self, on: bool) -> Result<(), String> {
        if self.on.swap(on, Ordering::AcqRel) == on {
            return Ok(());
        }
        let path = path();
        let folder = path.rsplit_once('/').map_or("ai", |(folder, _)| folder);
        self.root.create_dir(folder).map_err(|why| why.to_string())?;
        let text = crew_awake::write(KeptAwake { swarms: on });
        self.root.write(&path, text.as_bytes()).map_err(|why| why.to_string())
    }

    fn holds(&self) -> MutexGuard<'_, Box<dyn Holds>> {
        self.holds.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Somebody may be at work: where it is chosen and `works` says so, this computer is held awake until nobody is. `says` tells the person
    /// why it could not be. At once: called again while it is watched, it does nothing.
    pub fn watches(
        self: &Arc<Self>,
        works: impl Fn() -> bool + Send + 'static,
        says: impl FnOnce(&str) + Send + 'static,
    ) {
        if !self.is_on() || self.watched.swap(true, Ordering::AcqRel) {
            return;
        }
        let own = self.clone();
        away("ai-crews-awake", move || {
            // Let go of however this ends.
            let _watch = Watch(&own);
            if !works() {
                return;
            }
            if let Err(why) = own.holds().hold() {
                says(&why);
            }
            let mut still = 0;
            while own.is_on() && still < STILL {
                std::thread::sleep(own.every);
                still = if works() { 0 } else { still + 1 };
            }
        });
    }
}

struct Watch<'a>(&'a Awake);

impl Drop for Watch<'_> {
    fn drop(&mut self) {
        self.0.holds().release();
        self.0.watched.store(false, Ordering::Release);
    }
}

fn path() -> String {
    format!("ai/{}", crew_awake::PATH)
}

#[cfg(test)]
#[path = "awake_tests.rs"]
mod tests;
