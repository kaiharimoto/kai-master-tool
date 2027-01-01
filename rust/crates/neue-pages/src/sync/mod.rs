//! Sync between a person's devices, running (`:neue`'s `sync/`, `docs/SYNC.md`): this device's side of it (`items.rs`), what it
//! remembers of the last (`memory.rs`, `seen.rs`, `shelf.rs`), what of it is the window's (`window.rs`), and when it runs (`centre.rs`). What is decided about
//! each item is `neue-core`'s (`sync/sync_engine.rs`), and the places are `neue-store`'s and `neue-net`'s.

mod art;
mod centre;
mod copies;
mod items;
mod memory;
mod queue;
mod seen;
mod shelf;
mod stores;
#[cfg(test)]
mod stores_page_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::app as app_in;
mod window;

pub use centre::*;

use crate::shell::App;
use neue_core::ai::unanswered;
use neue_core::sync::own_place::OwnPlace;
use neue_core::sync::sync::{SyncError, SyncReport, SyncStore};
use neue_core::sync::sync_engine::{ManifestCache, SyncEngine};
use neue_profile::DataRoot;

use crate::meanwhile::Meanwhile;
use crate::shell::BookLock;

use art::Art;
use copies::Copies;
pub(crate) use items::ASIDE;
use items::{Changed, Items, Window};
use stores::Stores;

/// The library's mark taken off: what was agreed is no longer of it, and every place is met afresh, where nothing is deleted.
///
/// # Errors
///
/// SQLite fails.
pub(crate) fn meet_afresh(library: &neue_store::Database) -> Result<(), String> {
    neue_store::prefs::upsert(library, memory::ROW, "").map_err(|why| why.to_string())
}

/// A start on the Kotlin app's own data: what that app agreed with the place it synced to is taken over with the library
/// it was made for, so that this device goes on as the one it was, and a deck deleted since its last sync stays deleted.
/// Whether there was anything to take. What the app was about to delete as it ended is looked at too ([`memory::began`]).
///
/// Called once the data is kept and before anything syncs; again, it does nothing. Where the agreement does not hold, or could
/// not be taken, the place is met afresh, as by a new device that deletes nothing; where it cannot be read, no sync begins until it is
/// taken.
///
/// # Errors
///
/// It could not be read or written down.
pub fn take_over(root: &DataRoot, library: &neue_store::Database) -> Result<bool, String> {
    takes_over(root, library).0
}

/// The same, and what is to be looked at again where the journal of a sync that did not end is held just now.
fn takes_over(root: &DataRoot, library: &neue_store::Database) -> (Result<bool, String>, Option<memory::Unread>) {
    let unread = memory::began(root, library, |path| items::is_here(root, library, path));
    (if root.taken() { memory::take_over(root, library) } else { Ok(false) }, unread)
}

/// What a question before a deletion adds while sync is on (`SyncPrefs.deletesToo`): the other devices delete it too at
/// their next sync, which "removed from this computer" alone denies (B1036). Nothing while it is off.
pub(crate) fn deletes_too(app: &App) -> &'static str {
    if on(app) { " Sync is on: it is deleted on your other devices too." } else { "" }
}

/// Whether another device wrote what is kept at `path` last, going by the word it has of when it `changed`; or while a sync is on its
/// way may have, where nothing is known of it yet. It reads the disk.
pub(crate) fn elsewhere(app: &App, path: &str, changed: i64) -> bool {
    let agreed = app.folder.as_ref().and_then(memory::last_synced);
    let known = agreed.filter(|agreed| agreed.items.0.iter().any(|(at, _)| at == path));
    known.map_or_else(|| running(app), |agreed| unanswered::elsewhere(&agreed, path, changed))
}

/// Whose sync it is.
struct Who<'a> {
    /// Whether it is the app itself that syncs, on the person's own data ([`DataRoot::taken`], `docs/rust/R8.md`): it syncs where
    /// the Kotlin app does, as the device that one was ([`take_over`]). The preview refuses such a place (`own_place.rs`).
    switched: bool,
    /// What the other devices call this one.
    name: &'a str,
    root: &'a DataRoot,
    /// The app's version.
    version: &'a str,
    clock: seen::Clock,
    /// The app's one writer of guide books at a time.
    books: &'a BookLock,
    /// Who is told of what comes among Ai's files.
    meanwhile: &'a Meanwhile,
}

/// One sync with `place`, which is known here as `at`: what `SyncCenter.run` does on its own thread. What it agreed is kept
/// only once all of it is done. What came is told beside it, whether it ended early or not: files put in place before another
/// could not be fetched are there to be read. And how many edits here wait for an app that reads what came for them, and what
/// went and came of the guides' artwork. And the broken copies of a device's list it was the first to go on without (`copies.rs`).
fn run_once(
    place: &dyn SyncStore,
    at: &str,
    who: &Who<'_>,
    window: &dyn Window,
    known: Option<&mut ManifestCache>,
) -> (Result<SyncReport, SyncError>, Changed, usize, Art, Vec<String>) {
    let items =
        match Items::new(window, who.root, who.version, std::rc::Rc::clone(&who.clock), (who.books, who.meanwhile)) {
            Ok(items) => items,
            Err(why) => return (Err(why), Changed::new(), 0, Art::default(), Vec::new()),
        };
    let copies = Copies::of(place, who.root, (who.clock)());
    // A skill another device wrote takes the place of this one's whole: what this one said is kept first.
    crate::ai::skill_files::settle(who.root, (who.clock)());
    let done = run(&copies, at, who, window, known, &items);
    let waiting = items.waiting.get() + done.as_ref().map_or(0, |report| report.held.len());
    (done, items.changed.take(), waiting, items.art.get(), copies.first_passed())
}

fn run(
    place: &dyn SyncStore,
    at: &str,
    who: &Who<'_>,
    window: &dyn Window,
    known: Option<&mut ManifestCache>,
    items: &Items<'_>,
) -> Result<SyncReport, SyncError> {
    if who.switched {
        met(place, at, who, window, known, items)
    } else {
        met(&OwnPlace::met(place)?, at, who, window, known, items)
    }
}

/// The sync itself, with a place that may be met.
fn met(
    place: &dyn SyncStore,
    at: &str,
    who: &Who<'_>,
    window: &dyn Window,
    known: Option<&mut ManifestCache>,
    items: &Items<'_>,
) -> Result<SyncReport, SyncError> {
    let mark = window.mark()?;
    let set_aside = memory::aside(who.root).map_err(SyncError::Said)?;
    // What cannot be read ends it here, with nothing of it written: it is not known what was agreed (B1417).
    let mut state = memory::read(who.root, at, &mark, who.switched).map_err(SyncError::Said)?;
    items.lists.replace(memory::lists(who.root).map_err(SyncError::Said)?);
    let agreed = state.items.clone();
    if let Some(undone) = memory::resume(who.root, &mut state, at, &mark).map_err(SyncError::Said)? {
        items.undone.replace(undone);
        items.agrees.replace(Some((mark.clone(), state.last_sync)));
    }
    let stores = Stores::begin(who.root, &state.items).map_err(SyncError::Said)?;
    let afresh = stores.forget_lost(&mut state);
    items.stores.replace(Some(stores));
    let clock = || (who.clock)();
    let engine = SyncEngine { store: place, local: items, device: &state.device, device_name: who.name, clock: &clock };
    let (next, mut report) = engine.run(&state, known)?;
    report.aside.extend(items.aside.take());
    items.shelf.borrow_mut().save()?;
    items.seen.borrow_mut().save();
    // The time alone is no reason to write it all again; one that ended before all of it was written is.
    let finished = memory::finished(who.root).map_err(SyncError::Said)?;
    if next.items != agreed || state.last_sync == 0 || afresh || !Stores::settled(who.root, &agreed) || !finished {
        let again = crate::library::new_id();
        let marks = (mark.as_str(), again.as_str());
        memory::write(who.root, &next, at, marks, &set_aside, || window.mark_again(&mark, &again))?;
        let stores = items.stores.borrow();
        stores
            .as_ref()
            .map_or(Ok(()), |stores| stores.write(who.root, &agreed, &next.items, !finished, stores::put_mark))
            .map_err(SyncError::Said)?;
        memory::finish(who.root, &again)?;
    }
    memory::settled(who.root);
    Ok(report)
}
