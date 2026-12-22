//! The card pool, kept up to date as the Kotlin app keeps it (`CardRepository.sync`): at launch, on a thread of its own,
//! fetched again only when it is a week old or was stored without its release data. The preview keeps its own pool in
//! its own folder (`docs/rust/R3.md`, "The card pool"); a failure keeps whatever pool is there.

use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::data::pool_sync::{self, PoolProgress, PoolVersion};
use neue_core::model::card::Card;
use neue_host::pool::{Ended, Steps};
use neue_profile::DataRoot;
use neue_store::pool::PoolSource;

/// What the pool's thread tells the window.
#[derive(Debug, Clone)]
pub enum PoolEvent {
    /// How far an update has got.
    Step(PoolProgress),
    /// How it ended.
    Done(Ended),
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

/// Brings the pool up to date in the preview's folder, telling `tell` each step that moves the bar and how it ended.
fn update(tell: &mut dyn FnMut(PoolEvent)) -> Ended {
    let root = match DataRoot::open() {
        Ok(root) => root,
        Err(why) => return Ended::failed(format!("The preview's folder cannot be used: {why}")),
    };
    let mut connection = match neue_store::open(&root) {
        Ok(connection) => connection,
        Err(why) => return Ended::failed(format!("The preview's database cannot be used: {why}")),
    };
    let mut steps = Steps::default();
    let mut on_progress = |step: PoolProgress| {
        if steps.moves(&step) {
            tell(PoolEvent::Step(step));
        }
    };
    let max_age = pool_sync::DEFAULT_MAX_AGE_MS;
    let result = neue_store::pool::sync(&mut connection, &Ygoprodeck, now(), false, max_age, &mut on_progress);
    Ended::of(result, false)
}

/// Starts the update on a thread of its own; `tell` hears from that thread.
pub fn start(mut tell: impl FnMut(PoolEvent) + Send + 'static) {
    let spawned = thread::Builder::new().name(String::from("pool")).spawn(move || {
        let done = update(&mut tell);
        tell(PoolEvent::Done(done));
    });
    if let Err(why) = spawned {
        eprintln!("the pool's thread did not start: {why}");
    }
}
