//! Sync between a person's devices, running (`:neue`'s `sync/`, `docs/SYNC.md`): this device's side of it (`items.rs`), what it
//! remembers of the last (`memory.rs`, `seen.rs`, `shelf.rs`), what of it is the window's (`window.rs`), and when it runs (`centre.rs`). What is decided about
//! each item is `neue-core`'s (`sync/sync_engine.rs`), and the places are `neue-store`'s and `neue-net`'s.

mod art;
mod centre;
mod items;
mod memory;
mod queue;
mod seen;
mod shelf;
#[cfg(test)]
mod tests;
mod window;

pub use centre::*;

use neue_core::sync::own_place::OwnPlace;
use neue_core::sync::sync::{SyncError, SyncReport, SyncState, SyncStore};
use neue_core::sync::sync_engine::{ManifestCache, SyncEngine};
use neue_profile::DataRoot;

use art::Art;
use items::{Changed, Items, Window};

/// The library's mark taken off: what was agreed is no longer of it, and every place is met afresh, where nothing is deleted.
///
/// # Errors
///
/// SQLite fails.
pub(crate) fn meet_afresh(library: &neue_store::Database) -> Result<(), String> {
    neue_store::prefs::upsert(library, memory::ROW, "").map_err(|why| why.to_string())
}

/// Whose sync it is.
struct Who<'a> {
    /// What the other devices call this one.
    name: &'a str,
    root: &'a DataRoot,
    /// The app's version.
    version: &'a str,
    clock: seen::Clock,
}

/// One sync with `place`, which is known here as `at`: what `SyncCenter.run` does on its own thread. What it agreed is kept
/// only once all of it is done. What came is told beside it, whether it ended early or not: files put in place before another
/// could not be fetched are there to be read. And how many edits here wait for an app that reads what came for them, and what
/// went and came of the guides' artwork.
fn run_once(
    place: &dyn SyncStore,
    at: &str,
    who: &Who<'_>,
    window: &dyn Window,
    known: Option<&mut ManifestCache>,
) -> (Result<SyncReport, SyncError>, Changed, usize, Art) {
    let items = match Items::new(window, who.root, who.version, std::rc::Rc::clone(&who.clock)) {
        Ok(items) => items,
        Err(why) => return (Err(why), Changed::new(), 0, Art::default()),
    };
    let done = run(place, at, who, window, known, &items);
    (done, items.changed.take(), items.waiting.get(), items.art.get())
}

fn run(
    place: &dyn SyncStore,
    at: &str,
    who: &Who<'_>,
    window: &dyn Window,
    known: Option<&mut ManifestCache>,
    items: &Items<'_>,
) -> Result<SyncReport, SyncError> {
    let place = OwnPlace::met(place)?;
    let mark = window.mark()?;
    let state = memory::read(who.root, at, &mark);
    agreed(&place, (at, &mark, &state), who, window, known, items)
}

/// The sync itself, with a place that may be met: from `state`, agreed there by the library marked `mark`.
fn agreed(
    place: &dyn SyncStore,
    (at, mark, state): (&str, &str, &SyncState),
    who: &Who<'_>,
    window: &dyn Window,
    known: Option<&mut ManifestCache>,
    items: &Items<'_>,
) -> Result<SyncReport, SyncError> {
    let clock = || (who.clock)();
    let engine = SyncEngine { store: place, local: items, device: &state.device, device_name: who.name, clock: &clock };
    let (next, report) = engine.run(state, known)?;
    items.shelf.borrow_mut().save()?;
    items.seen.borrow_mut().save();
    // The time alone is no reason to write it all again.
    if next.items != state.items || state.last_sync == 0 {
        let again = crate::library::new_id();
        memory::write(who.root, &next, at, &again).map_err(SyncError::Said)?;
        window.mark_again(mark, &again)?;
    }
    Ok(report)
}
