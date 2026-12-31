//! What an engine asks of the window, from any thread: the conversation begun for a crew, a turn said in it, the person asked,
//! a note. Each is a wish the window grants on its next tick; whoever wishes waits on a thread of its own and never on the
//! window's. And what the window lets an engine see of it ([`Seen`]), told anew whenever it changes.

use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::remote::remote_feed::Ask;
use neue_core::stored::generated::{AiConnection, AiPrefs};

use crate::ai::crew::start::Proposal;
use crate::shell::{App, Waker};

/// The conversation on the panel, as an engine may know it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Panel {
    /// Which.
    pub conversation: String,
    /// Its mode.
    pub mode: String,
    /// Whether Ai answers in it now.
    pub working: bool,
}

/// What an engine may know of the window.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Seen {
    /// Ai's settings.
    pub prefs: Option<Arc<AiPrefs>>,
    /// What Ai is called now.
    pub name: String,
    /// The conversation in the panel.
    pub panel: Option<Panel>,
    /// The connection its answer began on, while one is under way.
    pub run_connection: Option<AiConnection>,
    /// The plan it keeps, each item with its mark.
    pub plan: Vec<String>,
    /// The conversations that go on outside the panel, each with its plan.
    pub aside: Vec<(Panel, Vec<String>)>,
    /// The saved deck open in the builder, by its id and its name.
    pub deck: Option<(String, String)>,
    /// The web that deck belongs to.
    pub web: Option<String>,
    /// The tray's questions, as a phone is shown them.
    pub asks: Arc<Vec<Ask>>,
}

/// One wish.
pub enum Wish {
    /// A new conversation in the panel, for a crew: its id, or why there is none (Ai answers now).
    Fresh(Sender<Result<String, String>>),
    /// `words` said in `conversation` and answered, where it is the panel's and nothing answers. `by` is who says them when it
    /// is not the person; `plan` is what it keeps from the start. Whether it was.
    Say {
        /// Where.
        conversation: String,
        /// What.
        words: String,
        /// Who says it; empty for the person's own.
        by: String,
        /// The connection its swarm began on, by its id: answered on another it is not said. Empty where none is known.
        on: String,
        /// The plan its root begins with.
        plan: Option<Vec<String>>,
        /// Told whether it was said.
        to: Sender<bool>,
    },
    /// The person asked, on the panel's own card.
    Confirm {
        /// What.
        title: String,
        /// What it would do.
        detail: String,
        /// The word for doing it.
        action: String,
        /// Told what they say.
        to: Sender<bool>,
        /// Set once nobody waits for it any more: the card goes.
        gone: Arc<AtomicBool>,
    },
    /// Said in a passing note.
    Note(String),
    /// Something done on the window's thread, with the app as it stands.
    Does(Box<dyn FnOnce(&mut App) + Send>),
    /// The start dialog, filled in (`profile_propose`).
    Propose(Proposal),
}

/// What waits for the window's next tick, and whether there is to be none.
#[derive(Default)]
struct Asked {
    wishes: VecDeque<Wish>,
    closed: bool,
}

/// The way from an engine to the window: cloned into it.
#[derive(Clone, Default)]
pub struct Wishes {
    asked: Arc<Mutex<Asked>>,
    seen: Arc<Mutex<Seen>>,
    waker: Waker,
}

impl std::fmt::Debug for Wishes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Wishes")
    }
}

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Wishes {
    pub(super) fn new(waker: Waker) -> Self {
        Wishes { waker, ..Wishes::default() }
    }

    /// Made, for the window's next tick; let go of where the window has closed, which whoever waits for it hears at once.
    pub fn make(&self, wish: Wish) {
        let mut asked = held(&self.asked);
        if asked.closed {
            return;
        }
        asked.wishes.push_back(wish);
        drop(asked);
        self.waker.wake();
    }

    /// The window has closed: what waits for it is let go of, and nothing more is taken. The queue is as much the waiting
    /// thread's as the window's, so without this it would wait for itself.
    pub(super) fn close(&self) {
        let mut asked = held(&self.asked);
        asked.closed = true;
        let left = std::mem::take(&mut asked.wishes);
        drop(asked);
        drop(left);
    }

    /// The window woken: something it was asked has gone.
    pub fn wake(&self) {
        self.waker.wake();
    }

    /// What the window is woken with.
    #[must_use]
    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// Made, and what the window will say to it.
    pub fn ask<T>(&self, of: impl FnOnce(Sender<T>) -> Wish) -> Receiver<T> {
        let (to, from) = channel();
        self.make(of(to));
        from
    }

    /// `what` done on the window's thread, and what it comes to; none once the window has closed. Whoever asked sees the window as that
    /// left it ([`Self::seen`]). Never asked on the window's own thread, which would wait for itself.
    pub fn does<T: Send + 'static>(&self, what: impl FnOnce(&mut App) -> T + Send + 'static) -> Option<T> {
        let from = self.ask(|to| {
            Wish::Does(Box::new(move |app| {
                let came = what(app);
                super::hears::tells(app);
                let _ = to.send(came);
            }))
        });
        from.recv().ok()
    }

    /// The window as it last was.
    #[must_use]
    pub fn seen(&self) -> Seen {
        held(&self.seen).clone()
    }

    /// The window is `now`. Whether that is another than it was.
    pub(super) fn sees(&self, now: Seen) {
        let mut seen = held(&self.seen);
        if *seen != now {
            *seen = now;
        }
    }

    pub(super) fn next(&self) -> Option<Wish> {
        held(&self.asked).wishes.pop_front()
    }
}
