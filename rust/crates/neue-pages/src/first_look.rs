//! What a page is opened on, read for its first look away from the window (LATER 45): the page stands, and says so for as long as a slow disk
//! takes. Whoever asks for the page's own before that (a tool of Ai's) reads it where it stands, as ever.

use std::cell::RefCell;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::shell::{App, Held};
use crate::work::{Came, Work};

/// How long the window is held before a page says that it waits: no longer than a hand notices, so that on an ordinary disk all of it is
/// there at once.
const AT_ONCE: Duration = Duration::from_millis(100);

/// Reads it, on a thread of its own.
pub(crate) type Reads<T> = Box<dyn FnOnce() -> T + Send>;

/// What a page's files held, as its first look reads them.
pub(crate) trait First: Sized + Send + 'static {
    /// The thread's name.
    const NAME: &'static str;

    /// Whether the page has its own already, and nothing is read ahead for it.
    fn there(app: &App) -> bool;

    /// What reads it; none where the app keeps nothing.
    fn reads(app: &App) -> Option<Reads<Self>>;
}

/// How the app waits, for every page alike.
struct Waits {
    at_once: Duration,
    slow: Option<Arc<Mutex<()>>>,
}

impl Held for Waits {
    fn make(_: &App) -> Self {
        Waits { at_once: AT_ONCE, slow: None }
    }
}

struct Look<T> {
    work: Option<Work<T>>,
    came: RefCell<Option<T>>,
}

impl<T: First> Held for Look<T> {
    /// Nothing read, nor being read.
    fn make(_: &App) -> Self {
        Look { work: None, came: RefCell::new(None) }
    }
}

/// Holds the window for up to `at_once`, instead of what a hand does not notice: a test's, which looks at the page as it opens.
pub fn held_for(app: &mut App, at_once: Duration) {
    app.with(|waits: &mut Waits, _| waits.at_once = at_once);
}

/// A disk that reads nothing while `slow` is held, and a window that is not held for it: a test's.
pub fn slow(app: &mut App, slow: &Arc<Mutex<()>>) {
    app.with(|waits: &mut Waits, _| {
        (waits.at_once, waits.slow) = (Duration::ZERO, Some(slow.clone()));
    });
}

/// Whether it is there to be shown: read by now, or begun to be, and waited for a moment.
pub(crate) fn ready<T: First>(app: &mut App) -> bool {
    let reads = if T::there(app) { None } else { T::reads(app) };
    let (at_once, slow) = app.with(|waits: &mut Waits, _| (waits.at_once, waits.slow.clone()));
    app.with(|look: &mut Look<T>, app| {
        let Some(reads) = reads else {
            *look = Look::make(app);
            return true;
        };
        if look.came.get_mut().is_some() {
            return true;
        }
        let came = if let Some(work) = &look.work {
            work.next()
        } else {
            let begun = Work::begin(T::NAME, app.waker.clone(), move |_, tell| {
                let _held = slow.as_ref().map(|slow| slow.lock().unwrap_or_else(PoisonError::into_inner));
                tell.say(reads());
            });
            // With no thread to be had it is read where it is asked for.
            let Ok(work) = begun else { return true };
            let came = work.within(at_once);
            look.work = Some(work);
            came
        };
        match came {
            None => false,
            Some(came) => {
                look.work = None;
                // One that broke down is tried again where it is asked for, and what is wrong is said there.
                *look.came.get_mut() = if let Came::Found(read) = came { Some(read) } else { None };
                true
            }
        }
    })
}

/// What was read, once.
pub(crate) fn taken<T: First>(app: &App) -> Option<T> {
    app.held::<Look<T>>()?.came.take()
}

/// Other files were put in their place: what was read of those before is nothing now.
pub(crate) fn again<T: First>(app: &mut App) {
    if app.held::<Look<T>>().is_some() {
        app.with(|look: &mut Look<T>, app| *look = Look::make(app));
    }
}
