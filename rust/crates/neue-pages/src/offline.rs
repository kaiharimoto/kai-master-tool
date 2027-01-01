//! The card pool, asked after and brought up to date by hand (`DeckBuilderState.checkCardPool`, `refreshCardPool`), as
//! Settings shows it and the palette asks for it.
//!
//! Reading YGOPRODeck and writing the pool are the window's, which hands over a way to ask for either ([`worked_by`]) and
//! says what came of them: [`App::syncing`], how far it is and the last answer, all in [`Pool`]. A scene and a test have
//! none.

use std::sync::Arc;

use neue_core::data::pool_again::PoolAgain;
use neue_core::data::pool_sync::{PoolCheck, PoolProgress};
use neue_core::kotlin;

use crate::shell::App;

/// What is asked of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// Whether the pool is current, without fetching it.
    Check,
    /// The pool fetched again, however young it is.
    Update,
}

/// How a job is begun: it comes back at once, and what it ends with is told to the window.
pub type Begin = Arc<dyn Fn(Job) + Send + Sync>;

/// What is known of the pool.
#[derive(Default)]
pub struct Pool {
    /// The last answer (`poolCheck`).
    pub check: Option<PoolCheck>,
    /// Whether one is being asked for (`checkingPool`).
    pub checking: bool,
    /// How far a fetch is, once it says so (`poolProgress`).
    pub progress: Option<PoolProgress>,
    begin: Option<Begin>,
    /// Whether the one under way was asked for by hand.
    by_hand: bool,
    /// When it is asked for again while there are no cards at all.
    again: PoolAgain,
    /// Why there are none, since the last try.
    pub why: Option<String>,
    /// A list of cards pasted before there were any to read it by. Kept until the app is closed.
    list: Option<String>,
}

/// Nobody answered, and there are no cards.
pub const NOBODY: &str = "Neue has no cards yet. It fetches them from the internet the first time, and could not reach it. It tries \
                          again by itself.";
/// Somebody did, and no cards came of it.
const NOT_WHOLE: &str =
    "Neue has no cards yet. The internet is there, but the cards did not come whole. It tries again by itself.";
/// Why no cards came of a try.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Missed {
    /// Nobody answered: nothing was asked of the server.
    Nobody,
    /// The server answered, and the cards did not come whole.
    NotWhole,
    /// They cannot be kept on this device, and why not.
    Unkept(String),
}

/// What the page says of `missed`, where there are no cards.
fn words_for(missed: &Missed) -> String {
    match missed {
        Missed::Nobody => NOBODY.into(),
        Missed::NotWhole => NOT_WHOLE.into(),
        // SQLite's words, and the systems'.
        Missed::Unkept(why)
            if ["disk is full", "No space left", "not enough space"].iter().any(|full| why.contains(full)) =>
        {
            UNKEPT_FULL.into()
        }
        Missed::Unkept(why) => {
            let why = kotlin::trim(why).trim_end_matches('.');
            format!("Neue has no cards yet. They could not be kept on this device: {why}. It tries again by itself.")
        }
    }
}

const UNKEPT_FULL: &str = "Neue has no cards yet. They could not be kept on this device: there is no room left on it. Make some room. It \
                           tries again by itself.";

/// Said as a list that waited is read.
pub const READ: &str = "The cards are here, and what you pasted is in the builder now.";

/// A list that waits for the cards.
pub const KEPT: &str = "Neue has no cards yet to read this by. What you pasted is kept while Neue is open, and read as soon as they are \
                        here.";

/// Jobs are begun by `begin` from now on.
pub fn worked_by(app: &mut App, begin: Begin) {
    app.pool.begin = Some(begin);
}

/// What a fetch under way is doing (`Offline`'s row reads it): asking, until it says more.
pub fn updating(app: &App) -> Option<PoolProgress> {
    app.syncing.then(|| app.pool.progress.unwrap_or(PoolProgress::Asking))
}

fn begin(app: &mut App, job: Job) -> bool {
    if let Some(begin) = app.pool.begin.clone() {
        begin(job);
        true
    } else {
        app.note("This window keeps nothing, so it has no card pool to update");
        false
    }
}

/// `checkCardPool()`: ignored while one is asked for, and while the pool is being fetched.
pub fn check(app: &mut App) {
    if !app.pool.checking && !app.syncing {
        app.pool.checking = begin(app, Job::Check);
    }
}

/// `refreshCardPool(force = true)`: ignored while one is under way.
pub fn update(app: &mut App) {
    if !app.syncing {
        app.syncing = begin(app, Job::Update);
        app.pool.by_hand = app.syncing;
    }
}

/// The window opens, and the pool is brought up to date behind it: where there are no cards it says so from the first.
pub fn opens(app: &mut App) {
    app.syncing |= none_here(app);
}

fn none_here(app: &App) -> bool {
    app.builder.cards.size() == 0
}

/// An update is over at `now`, on the window's clock: `missed` says why, where it failed. Whether the page
/// says it itself, so that no note has to.
pub fn ended(app: &mut App, now: i64, missed: Option<&Missed>) -> bool {
    let by_hand = std::mem::take(&mut app.pool.by_hand);
    let Some(missed) = missed.filter(|_| none_here(app)) else {
        (app.pool.again, app.pool.why) = (PoolAgain::default(), None);
        return false;
    };
    app.pool.again.missed(now, *missed != Missed::Nobody);
    let words = words_for(missed);
    // Said aloud once, and again where it is for another reason.
    if app.pool.why.as_ref() != Some(&words) {
        app.says(&words);
        app.pool.why = Some(words);
    }
    !by_hand
}

/// Somebody looks at the window again, at `now`.
pub fn looked_at(app: &mut App, now: i64) {
    app.pool.again.looked_at(now);
}

/// When a pool with no cards is next asked for by itself: never while one is under way, nor while nobody can see the app on a phone.
pub(crate) fn wakes(app: &App) -> Option<i64> {
    let may = !app.syncing && app.notes.is_seen() && app.pool.begin.is_some() && none_here(app);
    app.pool.again.due().filter(|_| may)
}

/// It is asked for again when its time has come. Whether it was.
pub(crate) fn follow(app: &mut App) -> bool {
    let due = wakes(app).is_some_and(|at| app.time >= at);
    if due {
        app.syncing = begin(app, Job::Update);
    }
    due
}

/// `words` kept until the cards are here, where there are none to read a list by. Whether they were: one word meant for the search is not.
pub fn keeps(app: &mut App, words: &str) -> bool {
    let words = kotlin::trim(words);
    let list = words.contains('\n') || !app.builder.search_focused || app.covered();
    let kept = none_here(app) && list && !words.is_empty();
    if kept {
        app.pool.list = Some(words.to_string());
    }
    kept
}

/// The list that waited, once there are cards to read it by.
pub fn read_now(app: &mut App) -> Option<String> {
    if none_here(app) { None } else { app.pool.list.take() }
}

/// What the check ended with.
pub fn checked(app: &mut App, check: PoolCheck) {
    app.pool.checking = false;
    app.pool.check = Some(check);
}
