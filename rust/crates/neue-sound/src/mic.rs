//! `neue/platform/Mic.kt`: the one microphone. Whoever listens holds a [`Turn`], and there is one turn at a time: whoever listens
//! next stops the one listening, who is told so ([`Hold::taken_by`]) and hears nothing more. A seminar being recorded keeps the
//! microphone from everyone else, and who asks meanwhile is told who has it.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::waits::Once;

/// How long one who stops for another is waited for to shut the microphone (`WAIT_MS`).
const WAIT: Duration = Duration::from_millis(400);

/// Who listens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    /// Ai's voice: the message box's microphone and talk mode, which are one owner.
    Ai,
    /// The duel's push-to-talk.
    Duel,
    /// A seminar being recorded (`Mic.SEMINAR`).
    Seminar,
}

const GOING: u8 = 0;
/// Told to stop: what was heard so far is still written out.
const STOPPED: u8 = 1;
/// Let go of: nothing it hears is wanted.
const GONE: u8 = 2;

/// What a turn is asked, and what it has done with the microphone.
#[derive(Debug, Clone, Default)]
pub struct Asked {
    how: Arc<AtomicU8>,
    taken: Arc<Mutex<Option<Owner>>>,
    shut: Once,
    over: Once,
}

impl Asked {
    /// Whether it is to stop listening.
    pub fn stopped(&self) -> bool {
        self.how.load(Ordering::SeqCst) != GOING
    }

    /// Whether nothing it hears is wanted any more.
    pub fn gone(&self) -> bool {
        self.how.load(Ordering::SeqCst) == GONE
    }

    fn ask(&self, how: u8) {
        self.how.fetch_max(how, Ordering::SeqCst);
    }
}

/// One listening, as the listener has it. Dropped, the microphone is free.
#[derive(Debug)]
pub struct Turn {
    asked: Asked,
    before: Option<Asked>,
}

impl Turn {
    /// What it is asked.
    pub fn asked(&self) -> &Asked {
        &self.asked
    }

    /// Waits for whoever listened before to shut the microphone, for a moment and no longer: a driver that hangs is not waited
    /// for. Let go of meanwhile, it waits no more.
    pub fn wait(&mut self) {
        let Some(before) = self.before.take() else { return };
        let steps = WAIT.as_millis() / crate::waits::LOOK_UP.as_millis();
        for _ in 0..steps {
            if self.asked.gone() || before.shut.wait(crate::waits::LOOK_UP) {
                return;
            }
        }
    }

    /// The microphone is shut, though what was heard is still being written out: whoever is next need not wait.
    pub fn shut(&self) {
        self.asked.shut.done();
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.asked.shut.done();
        self.asked.over.done();
    }
}

/// One listening, as whoever asked for it has it. Dropped, it is let go of.
#[derive(Debug)]
pub struct Hold(Asked);

impl Hold {
    /// It stops listening, and what was heard so far is still written out (`stopListening`).
    pub fn stop(&self) {
        self.0.ask(STOPPED);
    }

    /// Whether it still listens, or writes out what it heard.
    pub fn active(&self) -> bool {
        !self.0.gone() && !self.0.over.is_done()
    }

    /// Who took the microphone from it, when someone else did (`onLost`).
    pub fn taken_by(&self) -> Option<Owner> {
        *self.0.taken.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.ask(GONE);
    }
}

/// `Mic`: who holds the microphone.
#[derive(Debug, Clone, Default)]
pub struct Mic(Arc<Mutex<Option<(Owner, Asked)>>>);

impl Mic {
    fn held(&self) -> std::sync::MutexGuard<'_, Option<(Owner, Asked)>> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if held.as_ref().is_some_and(|(_, asked)| asked.over.is_done()) {
            *held = None;
        }
        held
    }

    /// Who is listening now, or writing out what they heard; none when nobody is.
    pub fn owner(&self) -> Option<Owner> {
        self.held().as_ref().filter(|(_, asked)| !asked.gone()).map(|(owner, _)| *owner)
    }

    /// `owner`'s turn at the microphone. Whoever had it stops, and is told when it is someone else's now.
    ///
    /// # Errors
    ///
    /// Who has it, when they keep it: a seminar being recorded.
    pub fn take(&self, owner: Owner) -> Result<(Hold, Turn), Owner> {
        let mut held = self.held();
        let before = held.take();
        if let Some((has, asked)) = &before {
            if *has == Owner::Seminar && owner != Owner::Seminar && !asked.gone() {
                let has = *has;
                *held = before;
                return Err(has);
            }
            if *has != owner {
                *asked.taken.lock().unwrap_or_else(PoisonError::into_inner) = Some(owner);
            }
            asked.ask(GONE);
        }
        let asked = Asked::default();
        *held = Some((owner, asked.clone()));
        Ok((Hold(asked.clone()), Turn { asked, before: before.map(|(_, asked)| asked) }))
    }

    /// Whoever listens stops, and what they heard is written out (`Voice.stopListening`).
    pub fn stop(&self) {
        if let Some((_, asked)) = self.held().as_ref() {
            asked.ask(STOPPED);
        }
    }

    /// Whoever listens is let go of, a seminar too: the app ends.
    pub fn shut(&self) {
        if let Some((_, asked)) = self.held().as_ref() {
            asked.ask(GONE);
        }
    }
}
