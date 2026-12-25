//! `neue/platform/Mic.kt`: the one microphone. Whoever listens holds a [`Turn`], and there is one turn at a time: whoever listens
//! next stops the one listening, who is told so ([`Hold::taken_by`]) and hears nothing more. A seminar being recorded keeps the
//! microphone from everyone else, and who asks meanwhile is told who has it.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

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
    /// Whoever had not shut the microphone as it was taken: the one before, and any that one was waiting for.
    before: Vec<Asked>,
}

impl Turn {
    /// What it is asked.
    pub fn asked(&self) -> &Asked {
        &self.asked
    }

    /// Waits for whoever listened before, one or more, to shut the microphone, for a moment and no longer: a driver that hangs is not waited
    /// for. Let go of meanwhile, it waits no more.
    pub fn wait(&mut self) {
        let before = std::mem::take(&mut self.before);
        // By the clock and not by its looks: on a busy computer each takes longer than it was asked to.
        let begun = Instant::now();
        let mut left = before.iter().peekable();
        while begun.elapsed() < WAIT {
            while left.next_if(|one| one.shut.is_done()).is_some() {}
            let Some(one) = left.peek().filter(|_| !self.asked.gone()) else { return };
            one.shut.wait(crate::waits::LOOK_UP);
        }
        // Given up on: nobody after this one waits for it again.
        left.for_each(|one| one.shut.done());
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
pub struct Mic(Arc<Mutex<Held>>);

#[derive(Debug, Default)]
struct Held {
    /// Who has it.
    by: Option<(Owner, Asked)>,
    /// Every turn given that has not said the microphone is shut.
    open: Vec<Asked>,
}

impl Mic {
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if held.by.as_ref().is_some_and(|(_, asked)| asked.over.is_done()) {
            held.by = None;
        }
        held.open.retain(|asked| !asked.shut.is_done());
        held
    }

    /// Who is listening now, or writing out what they heard; none when nobody is.
    pub fn owner(&self) -> Option<Owner> {
        self.held().by.as_ref().filter(|(_, asked)| !asked.gone()).map(|(owner, _)| *owner)
    }

    /// `owner`'s turn at the microphone. Whoever had it stops, and is told when it is someone else's now.
    ///
    /// # Errors
    ///
    /// Who has it, when they keep it: a seminar being recorded.
    pub fn take(&self, owner: Owner) -> Result<(Hold, Turn), Owner> {
        let mut held = self.held();
        let before = held.by.take();
        if let Some((has, asked)) = &before {
            if *has == Owner::Seminar && owner != Owner::Seminar && !asked.gone() {
                let has = *has;
                held.by = before;
                return Err(has);
            }
            if *has != owner {
                *asked.taken.lock().unwrap_or_else(PoisonError::into_inner) = Some(owner);
            }
            asked.ask(GONE);
        }
        let asked = Asked::default();
        held.by = Some((owner, asked.clone()));
        let before = held.open.clone();
        held.open.push(asked.clone());
        Ok((Hold(asked.clone()), Turn { asked, before }))
    }

    /// Whoever was let go of and has not shut the microphone yet, to be waited for as the next to listen waits: what is read aloud
    /// after that is not heard by them.
    pub fn leaving(&self) -> Turn {
        let before = self.held().open.iter().filter(|asked| asked.gone()).cloned().collect();
        Turn { asked: Asked::default(), before }
    }

    /// Whoever listens stops, and what they heard is written out (`Voice.stopListening`). Never a seminar, which stops by its own
    /// [`Hold`] alone: talk mode's end and a take's beginning ask this of whatever may be listening.
    pub fn stop(&self) {
        if let Some((Owner::Ai | Owner::Duel, asked)) = self.held().by.as_ref() {
            asked.ask(STOPPED);
        }
    }

    /// Whoever listens is let go of, a seminar too: the app ends.
    pub fn shut(&self) {
        if let Some((_, asked)) = self.held().by.as_ref() {
            asked.ask(GONE);
        }
    }
}
