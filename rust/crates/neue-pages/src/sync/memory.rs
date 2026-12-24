//! What this device last agreed with the place it syncs to (`SyncCenter.kt`'s `readState`): `sync/state.json`, and the place
//! it was, `sync/place.txt`. A device moved to another place has agreed nothing with it yet, and keeps its name.
//!
//! **What was agreed holds only for the library it was agreed with** (`docs/rust/BUGS.md`, B183 and B522). A library that is
//! gone, set aside as damaged or put back from an older copy lacks decks the agreement names, and each would be taken for
//! deleted here and deleted on every other device. So one [`Mark`] is kept in the library and beside the state, a new one each
//! time the state is written; where the two are not one, the place is met afresh: this device takes what is there and deletes
//! nothing.

use neue_core::kotlin;
use neue_core::kotlinx::Map;
use neue_core::sync::own_place;
use neue_core::sync::sync::{self, SyncState, Version};
use neue_profile::DataRoot;
use neue_store::{Database, prefs};

const STATE: &str = "sync/state.json";
const PLACE: &str = "sync/place.txt";
const MARKED: &str = "sync/library.txt";
/// The libraries set aside that Kotlin's agreement knows of.
const ASIDE: &str = "sync/aside.txt";
/// Where documents that did not read are kept.
const UNREAD: &str = "backups/unread";
/// What came in a sync that has not ended, a line each: what [`write`] has not written yet.
const TAKEN: &str = "sync/taken.jsonl";
/// The mark's row in the library, which the Kotlin app has no name for and passes over.
pub(crate) const ROW: &str = "neue.sync.library";

/// A library's mark: random, and never one there was before.
pub(crate) type Mark = String;

/// The library's mark, a new one put in a library that has none.
pub(crate) fn mark(library: &Database) -> Result<Mark, String> {
    let fault = |why| format!("the library cannot be read: {why}");
    if let Some(mark) = prefs::get(library, ROW).map_err(fault)?.filter(|mark| !mark.is_empty()) {
        return Ok(mark);
    }
    let mark = crate::library::new_id();
    prefs::upsert(library, ROW, &mark).map_err(fault)?;
    Ok(mark)
}

/// The library marked anew, if it is still the one that had the mark `was`: whether it was.
pub(crate) fn mark_again(library: &Database, was: &str, next: &str) -> Result<bool, String> {
    let fault = |why| format!("the library cannot be written: {why}");
    if prefs::get(library, ROW).map_err(fault)?.as_deref() != Some(was) {
        return Ok(false);
    }
    prefs::upsert(library, ROW, next).map_err(fault)?;
    Ok(true)
}

fn text(root: &DataRoot, at: &str) -> Option<String> {
    root.read(at).ok().and_then(|bytes| String::from_utf8(bytes).ok())
}

/// The state as it is kept, whatever it was agreed with.
pub(crate) fn on_disk(root: &DataRoot) -> Option<SyncState> {
    text(root, STATE).and_then(|text| sync::decode::<SyncState>(&text).ok())
}

/// Whether what is kept was agreed with `place`, by the library marked `mark`.
fn holds(root: &DataRoot, place: &str, mark: &str) -> bool {
    text(root, PLACE).as_deref() == Some(place) && text(root, MARKED).as_deref() == Some(mark)
}

/// The names of the libraries and documents ever set aside here (`DamagedDatabase.names() + UnreadDocuments.names()`).
fn aside(root: &DataRoot) -> Result<Vec<String>, String> {
    let fault = |why| format!("this device's folder cannot be read: {why}");
    let ends = |name: &str, ends: &[&str]| ends.iter().any(|end| name.ends_with(end));
    let mut out = root.top().map_err(fault)?;
    let library = |name: &String| {
        name.starts_with("kai_master_tool.db.damaged-") && !ends(name, &[".told", "-journal", "-wal", "-shm"])
    };
    out.retain(library);
    // None were ever kept where there is no such folder.
    let unread = if root.stamp(UNREAD).is_ok() { root.list(UNREAD).map_err(fault)? } else { Vec::new() };
    out.extend(unread.into_iter().filter(|name| ends(name, &[".json"])));
    Ok(out)
}

/// Kotlin's agreement marked as this library's, where it still holds by Kotlin's own rule (`SyncMemory.holds`): it names the
/// place, and every library set aside since is one it knows of. A library that has a mark, or had it taken off
/// ([`super::meet_afresh`]), is not the first start's.
pub(super) fn take_over(root: &DataRoot, library: &Database) -> Result<bool, String> {
    if prefs::get(library, ROW).map_err(|why| format!("the library cannot be read: {why}"))?.is_some() {
        return Ok(false);
    }
    let agreed =
        on_disk(root).is_some_and(|s| !kotlin::is_blank(&s.device) && !s.device.starts_with(own_place::DEVICE));
    if !agreed || text(root, PLACE).is_none_or(|place| place.is_empty()) {
        return Ok(false);
    }
    let known = text(root, ASIDE).unwrap_or_default();
    let known: Vec<&str> = known.lines().collect();
    if !aside(root)?.iter().all(|name| known.contains(&name.as_str())) {
        return Ok(false);
    }
    // The library last: ended in between, the next start does it again.
    let mark = crate::library::new_id();
    root.write(MARKED, mark.as_bytes()).map_err(|why| format!("this device's folder cannot be written: {why}"))?;
    prefs::upsert(library, ROW, &mark).map_err(|why| format!("the library cannot be written: {why}"))?;
    Ok(true)
}

/// What was agreed with `place` by the library marked `mark`; nothing where it was another place or another library. The
/// preview knows a device by its own name alone; the app itself goes on as the device the Kotlin app was, and a new one is named
/// as Kotlin names it.
pub(crate) fn read(root: &DataRoot, place: &str, mark: &str, switched: bool) -> SyncState {
    let own = |device: &str| if switched { !kotlin::is_blank(device) } else { device.starts_with(own_place::DEVICE) };
    let stored = on_disk(root).filter(|state| own(&state.device));
    match stored {
        Some(state) if holds(root, place, mark) => state,
        Some(state) => SyncState::new(&state.device),
        None => {
            let before = if switched { "d" } else { own_place::DEVICE };
            SyncState::new(&format!("{before}{}", &crate::library::new_id().replace('-', "")[..12]))
        }
    }
}

/// What came whole in syncs that ended early, laid over `state`: agreed all the same (`docs/rust/BUGS.md`, B551). Taken for
/// changes made here, each would be kept beside what the other device made of it since. Whether more of it may be written down:
/// not before something was agreed with this place by this library, for until then it is met afresh.
pub(crate) fn resume(root: &DataRoot, state: &mut SyncState, place: &str, mark: &str) -> bool {
    if !holds(root, place, mark) || on_disk(root).is_none_or(|kept| kept.device != state.device) {
        return false;
    }
    let lines = text(root, TAKEN).unwrap_or_default();
    // A line cut off in the middle is passed over, and so are those of an agreement since replaced.
    let ours =
        lines.lines().filter_map(|line| sync::decode::<SyncState>(line).ok()).filter(|taken| taken.device == mark);
    for (path, version) in ours.flat_map(|taken| taken.items.0) {
        match state.items.0.iter_mut().find(|(known, _)| *known == path) {
            Some(known) => known.1 = version,
            None => state.items.0.push((path, version)),
        }
    }
    true
}

/// `path` came as `version`, for the library marked `mark`. One that cannot be written down is only as it was before.
pub(crate) fn took(root: &DataRoot, mark: &str, path: &str, version: &Version) {
    let items = Map(vec![(path.to_string(), version.clone())]);
    if let Ok(line) = sync::encode(&SyncState { items, ..SyncState::new(mark) }) {
        let _ = root.append(TAKEN, format!("\n{line}\n").as_bytes());
    }
}

/// The sync ended, and what it agreed is written down whole.
pub(crate) fn settled(root: &DataRoot) {
    if root.size(TAKEN).is_ok() {
        let _ = root.remove_file(TAKEN);
    }
}

/// Keeps what was agreed with `place`, for the library that is to be marked `mark`. The place goes first and comes back last:
/// ended in between, the next sync meets it afresh, and so it does until the library has the mark.
pub(crate) fn write(root: &DataRoot, state: &SyncState, place: &str, mark: &str) -> Result<(), String> {
    let state = sync::encode(state).map_err(|why| why.what)?;
    let kept = root
        .create_dir("sync")
        .and_then(|()| root.write(PLACE, b""))
        .and_then(|()| root.write(STATE, state.as_bytes()))
        .and_then(|()| root.write(MARKED, mark.as_bytes()))
        .and_then(|()| root.write(PLACE, place.as_bytes()));
    kept.map_err(|why| format!("What was synced could not be written down on this device: {why}"))
}
