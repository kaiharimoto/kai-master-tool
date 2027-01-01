//! The card pool, asked after and brought up to date by hand (`DeckBuilderState.checkCardPool`, `refreshCardPool`), as
//! Settings shows it and the palette asks for it.
//!
//! Reading YGOPRODeck and writing the pool are the window's, which hands over a way to ask for either ([`worked_by`]) and
//! says what came of them: [`App::syncing`], how far it is and the last answer, all in [`Pool`]. A scene and a test have
//! none.

use std::sync::Arc;

use neue_core::data::pool_sync::{PoolCheck, PoolProgress};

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
    /// When the pool was last seen to be the newest there is, and its lists with it, in epoch milliseconds: fetched, or asked after and found to be.
    pub looked: Option<i64>,
    begin: Option<Begin>,
}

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
    }
}

/// What the pool is, as it was found just now.
pub fn knows(app: &mut App, check: PoolCheck) {
    if let PoolCheck::Current { checked_at, .. } = check {
        app.pool.looked = Some(checked_at);
    }
    app.pool.check = Some(check);
}

/// What the check ended with.
pub fn checked(app: &mut App, check: PoolCheck) {
    app.pool.checking = false;
    knows(app, check);
}
