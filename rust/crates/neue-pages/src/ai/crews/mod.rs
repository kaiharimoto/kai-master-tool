//! Ai's crews, Sleep and schedules as the window has them (`ai/crew/*.kt`): what is shown of whoever runs them ([`Engine`]), and
//! what they ask of the window in turn ([`Wishes`]). The page knows no engine and the engine no page: either is tested against
//! a made-up other.
//!
//! - **Nothing here reads a file on the window's thread.** What an engine keeps in memory is asked as it is drawn; the rest is
//!   read by work of its own ([`crate::work`]) and drawn once it has come.
//! - **What decides is the person's own press** (Start, Keep, Undo, a question's Yes, a schedule's Pause): it calls the engine
//!   here, and nothing else may (`tests/crews_law.rs`).

pub mod block;
mod hears;
mod wishes;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use neue_core::ai::crew::crew_fold::CrewSnapshot;
use neue_core::ai::crew::crew_form::Fields;
use neue_core::ai::crew::crew_history::CrewHistory;
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::routes::Resolved;
use neue_core::ai::crew::schedules::Schedule;

use crate::shell::{App, Held, Waker};
use crate::work::Work;

pub use hears::{hear, runs};
pub use wishes::{Panel, Seen, Wish, Wishes};

/// A question that waits for the person's yes, its own row (`Crews.TrayRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Which.
    pub id: String,
    /// The conversation whose crew asks.
    pub conversation: String,
    /// Who asks.
    pub who: String,
    /// What.
    pub title: String,
    /// What it would do.
    pub detail: String,
}

/// What each kind of agent runs on as its route resolves now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Routed {
    /// Each role, and what its route comes to or why it comes to nothing.
    pub roles: Vec<(&'static str, Resolved)>,
    /// Every model has a price the app knows.
    pub priced: bool,
    /// One of them is a plan's command-line app.
    pub plan: bool,
}

/// Whoever runs the crews. What is said "at once" is answered from memory, on the window's thread; the rest reads or writes
/// files, or waits, and is asked from a thread of its own.
pub trait Engine: Send + Sync {
    /// At once: `shown[conversation]`: its crew, as the panel shows it.
    fn shown(&self, conversation: &str) -> Option<CrewSnapshot>;
    /// At once: `budgeted(conversation)?.shownUsed()`: how much of its budget is used; none where that cannot be measured.
    fn used(&self, conversation: &str) -> Option<f64>;
    /// At once: `profileOf(conversation) != null`: the person started it, and it works on when the panel turns elsewhere.
    fn profiled(&self, conversation: &str) -> bool;
    /// At once: the conversations whose crews have a task at work now.
    fn working(&self) -> Vec<String>;
    /// At once: the questions that wait.
    fn tray(&self) -> Vec<Row>;
    /// At once: the person's answer to one.
    fn reply(&self, question: &str, yes: bool);
    /// At once: every agent of its crew stopped.
    fn stop(&self, conversation: &str);
    /// At once: one agent, and those it started.
    fn cancel(&self, conversation: &str, task: &str);
    /// At once: a number that is another whenever the reviews are (`reviews.revision`).
    fn reviewed(&self) -> u64;
    /// Its crew as the app left it, read again.
    fn restore(&self, conversation: &str);
    /// A task taken up again; why not, when it is not.
    fn resume(&self, conversation: &str, task: &str) -> Option<String>;
    /// `reviews.of(conversation)`: what its agents wrote.
    fn writes(&self, conversation: &str) -> Vec<CrewWrite>;
    /// The person keeps the write `n`.
    ///
    /// # Errors
    ///
    /// Why it still waits, in words.
    fn keep(&self, conversation: &str, n: i32) -> Result<(), String>;
    /// The person takes the write `n` back.
    ///
    /// # Errors
    ///
    /// Why it stands, in words.
    fn undo(&self, conversation: &str, n: i32) -> Result<(), String>;
    /// Its finished crews from the person's other devices.
    fn elsewhere(&self, conversation: &str) -> Vec<CrewHistory>;
    /// What each kind of agent runs on now; none with no connection set up. A provider's list of models may be asked for.
    fn routed(&self) -> Option<Routed>;
    /// Start, as the person pressed it.
    ///
    /// # Errors
    ///
    /// Why nothing began, in words: the dialog stays, with its brief.
    fn start(&self, form: &Fields) -> Result<(), String>;
    /// The schedules, each with whether it runs on this desk.
    fn schedules(&self) -> Vec<(Schedule, bool)>;
    /// One paused, or on again.
    ///
    /// # Errors
    ///
    /// It could not be written down.
    fn pause(&self, schedule: &str, paused: bool) -> Result<(), String>;
    /// One deleted.
    ///
    /// # Errors
    ///
    /// It could not be written down.
    fn delete(&self, schedule: &str) -> Result<(), String>;
    /// One that arrived from another device shown to the person whole, and run here once they say yes: whether they did.
    ///
    /// # Errors
    ///
    /// It could not be written down.
    fn confirm(&self, schedule: &str) -> Result<bool, String>;
    /// Every crew stopped and let go of, and what they wrote of themselves gone (`forget()`).
    fn forget(&self);
}

/// Told by an engine that something it shows is another, from any thread.
#[derive(Debug, Clone, Default)]
pub struct Beat(Arc<AtomicU64>, Waker);

impl Beat {
    /// It is another now.
    pub fn changed(&self) {
        self.0.fetch_add(1, Ordering::AcqRel);
        self.1.wake();
    }

    fn now(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }
}

/// What was read of a conversation's crews: the review, and those of other devices.
#[derive(Default)]
pub(super) struct Read {
    /// Whose, and as of which of the reviews.
    of: Option<(String, u64)>,
    pub writes: Vec<CrewWrite>,
    pub elsewhere: Vec<CrewHistory>,
}

/// What came of something the person pressed: what is said of it, when anything is.
type Said = Option<String>;

/// The crews, held by the window.
pub struct Crews {
    /// None where nothing runs them: a phone, a tablet, a window with no folder.
    pub(super) engine: Option<Arc<dyn Engine>>,
    /// What an engine asks of the window with.
    pub wishes: Wishes,
    /// What an engine says that it changed with.
    pub beat: Beat,
    told: u64,
    /// The panel's conversation's crew, as it last was.
    pub(super) shown: Option<CrewSnapshot>,
    pub(super) used: Option<f64>,
    pub(super) tray: Vec<Row>,
    /// The conversation that was in the panel when it was last looked at.
    was: Option<String>,
    pub(super) read: Read,
    reading: Option<(String, u64, Work<Read>)>,
    doing: Vec<Work<Said>>,
}

impl Held for Crews {
    fn make(app: &App) -> Self {
        Crews {
            engine: None,
            wishes: Wishes::new(app.waker.clone()),
            beat: Beat(Arc::default(), app.waker.clone()),
            told: 0,
            shown: None,
            used: None,
            tray: Vec::new(),
            was: None,
            read: Read::default(),
            reading: None,
            doing: Vec::new(),
        }
    }
}

/// Whether crews run here (`crews.here`).
pub fn here(app: &App) -> bool {
    app.held::<Crews>().is_some_and(|crews| crews.engine.is_some())
}

/// Whoever runs them, for a screen that asks it something away from the window.
pub(crate) fn engine(app: &App) -> Option<Arc<dyn Engine>> {
    app.held::<Crews>()?.engine.clone()
}

/// Something the person pressed done by the engine away from the window; what it says of it is noted when it is done.
pub(crate) fn does(app: &mut App, name: &str, what: impl FnOnce(&dyn Engine) -> Said + Send + 'static) {
    let Some(engine) = engine(app) else { return };
    let begun = Work::begin(name, app.waker.clone(), move |_, tell| tell.say(what(&*engine)));
    match begun {
        Ok(work) => app.with(|crews: &mut Crews, _| crews.doing.push(work)),
        Err(why) => app.note(why),
    }
}
