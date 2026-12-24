//! What this device last agreed with the place it syncs to (`SyncCenter.kt`'s `readState`): `sync/state.json`, and the place
//! it was, `sync/place.txt`. A device moved to another place has agreed nothing with it yet, and keeps its name.
//!
//! **What was agreed holds only for the library it was agreed with** (`docs/rust/BUGS.md`, B183 and B522). A library that is
//! gone, set aside as damaged or put back from an older copy lacks decks the agreement names, and each would be taken for
//! deleted here and deleted on every other device. So one [`Mark`] is kept in the library and beside the state, a new one each
//! time the state is written; where the two are not one, the place is met afresh: this device takes what is there and deletes
//! nothing.

use neue_core::sync::own_place;
use neue_core::sync::sync::{self, SyncState};
use neue_profile::DataRoot;
use neue_store::{Database, prefs};

const STATE: &str = "sync/state.json";
const PLACE: &str = "sync/place.txt";
const MARKED: &str = "sync/library.txt";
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

/// What was agreed with `place` by the library marked `mark`; nothing where it was another place or another library.
pub(crate) fn read(root: &DataRoot, place: &str, mark: &str) -> SyncState {
    let stored = on_disk(root).filter(|state| state.device.starts_with(own_place::DEVICE));
    match stored {
        Some(state) if holds(root, place, mark) => state,
        Some(state) => SyncState::new(&state.device),
        None => SyncState::new(&format!("{}{}", own_place::DEVICE, &crate::library::new_id()[..12])),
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
