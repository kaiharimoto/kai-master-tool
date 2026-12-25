//! The card pool, kept up to date as the Kotlin app keeps it (`CardRepository.sync`): at launch, on a thread of its own,
//! fetched again only when it is a week old or was stored without its release data; and when the person asks, however
//! young it is, or only asked after. The preview keeps its own pool in its own folder (`docs/rust/R3.md`, "The card
//! pool"); a failure keeps whatever pool is there.

use std::sync::Arc;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::data::pool_sync::{self, PoolCheck, PoolProgress, PoolVersion};
use neue_core::edition::NAME;
use neue_core::model::card::Card;
use neue_core::search::card_index::CardIndex;
use neue_host::builder;
use neue_host::pool::{Ended, Steps};
use neue_pages::offline::Job;
use neue_profile::DataRoot;
use neue_store::pool::PoolSource;

/// What the pool's thread tells the window.
#[derive(Debug, Clone)]
pub enum PoolEvent {
    /// How far an update has got.
    Step(PoolProgress),
    /// How it ended, and the pool itself where it is another one now, read and ready.
    Done(Ended, Option<Arc<CardIndex>>),
    /// What asking after it said; none where the pool here could not be read.
    Checked(Option<PoolCheck>),
}

/// What is done for the pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// The app opened: an old pool is fetched again, and one that is not is said nothing of. An empty one is fetched
    /// whatever its record says.
    Launch,
    /// The person asked for it.
    Asked(Job),
}

/// YGOPRODeck, through the preview's one way out.
struct Ygoprodeck;

impl PoolSource for Ygoprodeck {
    fn version(&self) -> Result<PoolVersion, String> {
        neue_net::pool_version().map_err(|why| why.to_string())
    }

    fn cards(&self, on_bytes: &mut dyn FnMut(i64)) -> Result<Vec<Card>, String> {
        neue_net::card_pool(on_bytes).map_err(|why| why.to_string())
    }
}

/// Now, in epoch milliseconds, as Kotlin's clock gives it.
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// Whether the pool in the preview's folder is current.
fn check() -> Option<PoolCheck> {
    let connection = neue_store::open(&DataRoot::open().ok()?).ok()?;
    neue_store::pool::check(&connection, &Ygoprodeck, now()).ok()
}

/// Brings the pool up to date in the preview's folder, telling `tell` each step that moves the bar and how it ended.
/// `asked`: the person did, so it is fetched however young it is.
fn update(asked: bool, tell: &mut dyn FnMut(PoolEvent)) -> (Ended, Option<Arc<CardIndex>>) {
    let root = match DataRoot::open() {
        Ok(root) => root,
        Err(why) => return (Ended::failed(format!("The data folder cannot be used: {why}")), None),
    };
    let mut connection = match neue_store::open(&root) {
        Ok(connection) => connection,
        Err(why) => return (Ended::failed(format!("The database cannot be used: {why}")), None),
    };
    let mut steps = Steps::default();
    let mut on_progress = |step: PoolProgress| {
        if steps.moves(&step) {
            tell(PoolEvent::Step(step));
        }
    };
    let max_age = pool_sync::DEFAULT_MAX_AGE_MS;
    let result = neue_store::pool::sync(&mut connection, &Ygoprodeck, now(), asked, max_age, &mut on_progress);
    let ended = Ended::of(result, asked, now());
    let read = || builder::pool_in(&root).inspect_err(|why| eprintln!("{NAME}: the card pool: {why}")).ok();
    let fresh = ended.changed.then(read).flatten();
    (ended, fresh)
}

/// Starts `work` on a thread of its own; `tell` hears from that thread.
pub fn start(work: Work, mut tell: impl FnMut(PoolEvent) + Clone + Send + 'static) {
    let mut failed = tell.clone();
    let spawned = thread::Builder::new().name(String::from("pool")).spawn(move || {
        let done = match work {
            Work::Asked(Job::Check) => PoolEvent::Checked(check()),
            Work::Launch | Work::Asked(Job::Update) => {
                let (ended, fresh) = update(work == Work::Asked(Job::Update), &mut tell);
                PoolEvent::Done(ended, fresh)
            }
        };
        tell(done);
    });
    if let Err(why) = spawned {
        let why = format!("The pool's thread did not start: {why}");
        failed(if work == Work::Asked(Job::Check) {
            PoolEvent::Checked(None)
        } else {
            PoolEvent::Done(Ended::failed(why), None)
        });
    }
}
