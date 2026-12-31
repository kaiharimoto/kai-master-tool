//! Work in the background that broke down (`Background.failure`, `DiagnosticLog.watchBackground`): written in the log and said in
//! a quiet note, while the app carries on. It is no crash: nothing of it is kept for the next start to show.

use std::panic::PanicHookInfo;
use std::sync::{Mutex, PoisonError};

use neue_core::files::key_scrub;
use neue_pages::shell::{App, Note, Waker};

use crate::panics;

/// How long the note stands, in milliseconds.
const LASTS_MS: i64 = 9_000;

/// The newest failure, or word of another thread, not said yet, and what wakes the window to say it.
pub struct Background {
    words: Mutex<Option<String>>,
    waker: Mutex<Option<Waker>>,
}

/// This process's own: its panic hook tells it, and its window asks it.
pub static HERE: Background = Background::new();

impl Background {
    /// With nothing to say, and no window to wake.
    #[must_use]
    pub const fn new() -> Self {
        Background { words: Mutex::new(None), waker: Mutex::new(None) }
    }

    /// `words` said in a note, from whichever thread: at the window's next turn, or its first where there is none yet.
    pub fn says(&self, words: String) {
        *self.words.lock().unwrap_or_else(PoisonError::into_inner) = Some(words);
        if let Some(waker) = self.waker.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            waker.wake();
        }
    }

    /// The window to wake from now on: Android makes another in the same process.
    pub fn wakes(&self, waker: Waker) {
        if self.words.lock().unwrap_or_else(PoisonError::into_inner).is_some() {
            waker.wake();
        }
        *self.waker.lock().unwrap_or_else(PoisonError::into_inner) = Some(waker);
    }

    /// The panic hook's part, for a thread that is not the app's own: the log's line of it, and a note asked for. None is asked
    /// for where the work's own page says it ([`neue_pages::says_itself`]), nor for a thread with no name, which somebody waits
    /// for. Nothing here waits: a note that cannot be left is in the log all the same.
    pub fn failed(&self, info: &PanicHookInfo<'_>) -> String {
        let current = std::thread::current();
        if let Some(thread) = current.name().filter(|_| !neue_pages::says_itself()) {
            // The person's own screen says it whole; the log, which is sent, only what quotes nothing (B626).
            let what = key_scrub::line(info.payload_as_str().unwrap_or("it ended without a word"), 300);
            if let Ok(mut words) = self.words.try_lock() {
                *words = Some(format!(
                    "Something in {thread} failed: {what}. The app carries on, and it is written in the log."
                ));
            }
            if let Ok(waker) = self.waker.try_lock()
                && let Some(waker) = waker.as_ref()
            {
                waker.wake();
            }
        }
        let place = info.location().map(|l| format!(" \u{b7} at {}", panics::frame(l.file(), l.line())));
        let thread = current.name().unwrap_or("a thread with no name");
        format!("failed in the background \u{b7} {thread} \u{b7} {}{}", panics::said(info), place.unwrap_or_default())
    }

    /// The newest failure said in a note of `app`'s, once. Whether there was one.
    pub fn follow(&self, app: &mut App) -> bool {
        let Some(words) = self.words.lock().unwrap_or_else(PoisonError::into_inner).take() else { return false };
        app.notes.beside(Note::new(words).lasting(LASTS_MS));
        true
    }
}

impl Default for Background {
    fn default() -> Self {
        Self::new()
    }
}
