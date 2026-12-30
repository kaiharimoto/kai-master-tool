//! What this device last agreed with the place it syncs to (`SyncCenter.kt`'s `readState`): `sync/state.json`, and the place
//! it was, `sync/place.txt`. A device moved to another place has agreed nothing with it yet, and keeps its name.
//!
//! **What was agreed holds only for the library it was agreed with** (`docs/rust/BUGS.md`, B183 and B522). A library that is
//! gone, set aside as damaged or put back from an older copy lacks decks the agreement names, and each would be taken for
//! deleted here and deleted on every other device. So one [`Mark`] is kept in the library and beside the state, a new one each
//! time the state is written; where the two are not one, the place is met afresh: this device takes what is there and deletes
//! nothing. So it is where a library or a document was set aside that the agreement does not know of: the Kotlin app sets one aside
//! and leaves the mark. That app keeps the same files and the same row by the same rule (`SyncMemory.kt`).

use std::collections::HashSet;

use neue_core::kotlin;
use neue_core::kotlinx::Map;
use neue_core::sync::own_place;
use neue_core::sync::sync::{self, SyncError, SyncState, Version};
use neue_core::sync::taken::{self, Taken, Undone, Was};
use neue_profile::DataRoot;
use neue_store::{Database, prefs};

use super::stores::held_text;

const STATE: &str = "sync/state.json";
const PLACE: &str = "sync/place.txt";
const MARKED: &str = "sync/library.txt";
/// The libraries and documents set aside that the agreement knows of.
const ASIDE: &str = "sync/aside.txt";
/// Where documents that did not read are kept.
const UNREAD: &str = "backups/unread";
/// What came in a sync that has not ended, a line each: what [`write`] has not written yet.
const TAKEN: &str = "sync/taken.jsonl";
/// The times of this device's lists put into the store since [`settled`] last was: those of syncs that ended before it, and this one's.
const LISTS: &str = "sync/lists.txt";
/// The mark's row in the library: `PreferencesRepository.SYNC_MARK`, which a Kotlin app before B183's mend passes over.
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

/// The state as it is kept, whatever it was agreed with, to be looked at: none too where it cannot be read. A sync goes by [`stored`].
pub(crate) fn on_disk(root: &DataRoot) -> Option<SyncState> {
    root.read(STATE).ok().and_then(|bytes| sync::decode(&String::from_utf8(bytes).ok()?).ok())
}

/// The same for a sync; none where there is none, or it says nothing that reads.
///
/// # Errors
///
/// As [`held_text`]'s.
fn stored(root: &DataRoot) -> Result<Option<SyncState>, String> {
    Ok(held_text(root, STATE)?.and_then(|text| sync::decode(&text).ok()))
}

/// The lines of what came, each that reads: one cut off in the middle is passed over.
fn lines(root: &DataRoot) -> Result<Vec<Taken>, String> {
    Ok(each(&held_text(root, TAKEN)?.unwrap_or_default()))
}

fn each(text: &str) -> Vec<Taken> {
    text.lines().filter_map(|line| sync::decode(line).ok()).collect()
}

/// `lastSynced(dir)`: the versions this device and its place had last, by its files alone, what came in a sync that has not ended with
/// them; none where it never synced. To be looked at: what a sync goes by is [`read`]'s.
pub(crate) fn last_synced(root: &DataRoot) -> Option<SyncState> {
    let mut state = on_disk(root)?;
    let lines = root.read(TAKEN).ok().and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_default();
    taken::lay_over(&mut state, lines.lines().filter_map(|line| sync::decode(line).ok()));
    Some(state)
}

/// Whether what is kept was agreed with `place`, by the library marked `mark`.
fn holds(root: &DataRoot, place: &str, mark: &str) -> Result<bool, String> {
    Ok(held_text(root, PLACE)?.as_deref() == Some(place)
        && held_text(root, MARKED)?.is_some_and(|marks| marks.lines().any(|known| known == mark))
        && knows(root, &aside(root)?)?)
}

/// Whether what was agreed knows of every one of `names`.
fn knows(root: &DataRoot, names: &[String]) -> Result<bool, String> {
    let known = held_text(root, ASIDE)?.unwrap_or_default();
    let known: Vec<&str> = known.lines().collect();
    Ok(names.iter().all(|name| known.contains(&name.as_str())))
}

/// The names of the libraries and documents ever set aside here (`DamagedDatabase.names() + UnreadDocuments.names()`).
pub(crate) fn aside(root: &DataRoot) -> Result<Vec<String>, String> {
    let fault = |why| format!("this device's folder cannot be read: {why}");
    let ends = |name: &str, ends: &[&str]| ends.iter().any(|end| name.ends_with(end));
    let mut out = root.top().map_err(fault)?;
    let library = |name: &String| {
        name.starts_with("kai_master_tool.db.damaged-") && !ends(name, &[".told", "-journal", "-wal", "-shm"])
    };
    out.retain(library);
    // None were ever kept where there is no such folder.
    let unread = if root.is_none(UNREAD) { Vec::new() } else { root.list(UNREAD).map_err(fault)? };
    out.extend(unread.into_iter().filter(|name| ends(name, &[".json"])));
    Ok(out)
}

/// The agreement of a Kotlin app that has no marks yet, marked as this library's where it still holds by that app's own rule: it names
/// the place, and every library set aside since is one it knows of. One that has a mark goes by it, and this does nothing: the library
/// with the other half goes on, and one without it is another library. One whose mark was taken off ([`super::meet_afresh`]) is met
/// afresh too.
pub(super) fn take_over(root: &DataRoot, library: &Database) -> Result<bool, String> {
    let own = prefs::get(library, ROW).map_err(|why| format!("the library cannot be read: {why}"))?;
    // A file that is there is a mark, whether or not it reads.
    if own.as_deref() == Some("") || !root.is_none(MARKED) {
        return Ok(false);
    }
    let agreed =
        stored(root)?.is_some_and(|s| !kotlin::is_blank(&s.device) && !s.device.starts_with(own_place::DEVICE));
    if !agreed || held_text(root, PLACE)?.is_none_or(|place| place.is_empty()) {
        return Ok(false);
    }
    if !knows(root, &aside(root)?)? {
        return Ok(false);
    }
    // The library first: ended in between, the next start does it again with the mark it has.
    let mark = mark(library)?;
    root.write(MARKED, mark.as_bytes()).map_err(|why| format!("this device's folder cannot be written: {why}"))?;
    Ok(true)
}

/// What was agreed with `place` by the library marked `mark`; nothing where it was another place or another library. The
/// preview knows a device by its own name alone; the app itself goes on as the device the Kotlin app was, and a new one is named
/// as Kotlin names it.
///
/// # Errors
///
/// Something of it is there and cannot be read ([`held_text`]).
pub(crate) fn read(root: &DataRoot, place: &str, mark: &str, switched: bool) -> Result<SyncState, String> {
    let own = |device: &str| if switched { !kotlin::is_blank(device) } else { device.starts_with(own_place::DEVICE) };
    let stored = stored(root)?.filter(|state| own(&state.device));
    let holds = holds(root, place, mark)?;
    Ok(match stored {
        Some(state) if holds => state,
        Some(state) => SyncState::new(&state.device),
        None => {
            let before = if switched { "d" } else { own_place::DEVICE };
            SyncState::new(&format!("{before}{}", &crate::library::new_id().replace('-', "")[..12]))
        }
    })
}

/// What came whole in syncs that ended early, laid over `state`: agreed all the same (`docs/rust/BUGS.md`, B551). Taken for
/// changes made here, each would be kept beside what the other device made of it since. Whether more of it may be written down:
/// not before something was agreed with this place by this library, for until then it is met afresh; then, the deletions of it that may
/// not have been done.
///
/// # Errors
///
/// As [`read`]'s.
pub(crate) fn resume(
    root: &DataRoot,
    state: &mut SyncState,
    place: &str,
    mark: &str,
) -> Result<Option<Vec<Undone>>, String> {
    if !holds(root, place, mark)? || stored(root)?.is_none_or(|kept| kept.device != state.device) {
        return Ok(None);
    }
    // Those of another agreement are passed over.
    Ok(Some(taken::lay_over(state, lines(root)?.into_iter().filter(|taken| taken.device == mark))))
}

/// What a line of what came is laid over: the library by its mark, and when its state was agreed.
pub(crate) type Over = (Mark, i64);

/// Each of `came` came as its version: a line of all of them. What cannot be written down is only as it was before.
pub(crate) fn took(root: &DataRoot, over: &Over, came: Vec<(String, Version)>) {
    if let Ok(line) = line(over, came, None) {
        let _ = root.append(TAKEN, line.as_bytes());
    }
}

/// `path`, which is as `was` says, is about to go, as `version` says: on the disk before it does (B907).
pub(crate) fn deletes(
    root: &DataRoot,
    over: &Over,
    (path, version): (&str, &Version),
    was: Option<Was>,
) -> Result<(), SyncError> {
    let line = line(over, vec![(path.to_string(), version.clone())], was.map(|was| (path.to_string(), was)))?;
    root.append_line(TAKEN, line.as_bytes()).map_err(unwritten)
}

fn line(
    (mark, last_sync): &Over,
    came: Vec<(String, Version)>,
    was: Option<(String, Was)>,
) -> Result<String, SyncError> {
    let was = Map(was.into_iter().collect());
    let line = sync::encode(&Taken { device: mark.clone(), items: Map(came), last_sync: *last_sync, was })?;
    Ok(format!("\n{line}\n"))
}

/// As the app opens, before the person can put anything back: of what was about to go as it ended, all that is not `here` any more did go,
/// and that is written down. What is found there after this was made or put back since, whatever its sum and its time (B1285).
/// Another program may hold the journal: then what is not here as the app opens comes back, to be looked at again ([`Unread::again`]).
pub(super) fn began(root: &DataRoot, library: &Database, here: impl Fn(&str) -> bool) -> Option<Unread> {
    match lines(root) {
        Ok(lines) => looks(root, library, lines, here).and(None),
        Err(_) => {
            let known = on_disk(root)?.items.0.into_iter().map(|(path, _)| path);
            Some(Unread { gone: known.filter(|path| !here(path)).collect() })
        }
    }
}

/// What was not here as the app opened, while the journal could not be read (B1425).
#[derive(Debug)]
pub(super) struct Unread {
    gone: HashSet<String>,
}

impl Unread {
    /// The journal looked at now, by what was here then. Whether it could be read.
    pub fn again(&self, root: &DataRoot, library: &Database) -> bool {
        let text = if root.is_none(TAKEN) { Some(Vec::new()) } else { root.read(TAKEN).ok() };
        let Some(text) = text.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()) else { return false };
        let _ = looks(root, library, each(&text), |path| !self.gone.contains(path));
        true
    }
}

fn looks(root: &DataRoot, library: &Database, lines: Vec<Taken>, here: impl Fn(&str) -> bool) -> Option<()> {
    if lines.is_empty() {
        return None;
    }
    let mark = prefs::get(library, ROW).ok()?.filter(|mark| !mark.is_empty())?;
    let mut state = on_disk(root)?;
    let over = (mark, state.last_sync);
    let ours = lines.into_iter().filter(|taken| taken.device == over.0);
    let undone = taken::lay_over(&mut state, ours);
    let gone: Vec<_> = undone.iter().map(Undone::said).filter(|(path, _)| !here(path)).collect();
    if gone.is_empty() {
        return None;
    }
    // One that cannot be written down is told apart by its sum and its time alone.
    root.append_line(TAKEN, line(&over, gone, None).ok()?.as_bytes()).ok()
}

/// This device's list that says `at` is about to be put into the store. Where that cannot be written down beside the others, it is not
/// put there.
pub(crate) fn publishes(root: &DataRoot, at: i64) -> Result<(), SyncError> {
    let lists = lists(root).map_err(SyncError::Said)?;
    root.create_dir("sync").and_then(|()| root.write(LISTS, format!("{lists}{at}\n").as_bytes())).map_err(unwritten)
}

/// The times of the lists put there since [`settled`] last was, a line each.
///
/// # Errors
///
/// As [`held_text`]'s.
pub(crate) fn lists(root: &DataRoot) -> Result<String, String> {
    Ok(held_text(root, LISTS)?.unwrap_or_default())
}

/// Whether the list that says `at` is one of `lists`: put there by a sync that ended before [`settled`].
pub(crate) fn published(lists: &str, at: i64) -> bool {
    lists.lines().any(|line| line == at.to_string())
}

/// What came for the library, `ours`, written down for the mark it is to have too, before it has it: ended with the one and without the
/// state, it is still known for what came. All of it at once and on the disk: an edit's line there without that of the deletion after it
/// would say that this device deleted it (B907).
fn carry_over(root: &DataRoot, ours: Vec<Taken>, next: &str) -> Result<(), neue_profile::Refusal> {
    let mut again = String::new();
    for taken in ours {
        if let Ok(line) = sync::encode(&Taken { device: next.to_string(), ..taken }) {
            again.push('\n');
            again.push_str(&line);
        }
    }
    if again.is_empty() { Ok(()) } else { root.append_line(TAKEN, format!("{again}\n").as_bytes()) }
}

/// The sync ended, and what it agreed is written down whole.
pub(crate) fn settled(root: &DataRoot) {
    for left in [TAKEN, LISTS] {
        if root.size(left).is_ok() {
            let _ = root.remove_file(left);
        }
    }
}

/// Whether what was agreed is written down to its end ([`finish`]).
///
/// # Errors
///
/// As [`held_text`]'s.
pub(crate) fn finished(root: &DataRoot) -> Result<bool, String> {
    Ok(held_text(root, MARKED)?.is_some_and(|marks| marks.lines().count() == 1))
}

/// The last of it, once the folders are marked too ([`super::stores`]): the library is known by its own mark alone.
pub(crate) fn finish(root: &DataRoot, mark: &str) -> Result<(), SyncError> {
    root.write(MARKED, mark.as_bytes()).map_err(unwritten)
}

fn unwritten(why: impl std::fmt::Display) -> SyncError {
    SyncError::Said(format!("What was synced could not be written down on this device: {why}"))
}

/// Keeps what was agreed with `place`, for the library marked `was` that `again` is to mark `next`. `known` is what was set aside
/// ([`aside`]) as the sync began: what was since is not of the library it was made with.
///
/// The library is written down by both marks until [`finish`]: ended anywhere in between, what was agreed holds still, and the next sync
/// sees that it is to be done again. Met afresh, what was edited here since would give way to what the place has. It is marked before the
/// state is written: one that takes no write has not kept what came either, and goes by what was agreed before. Where nothing held, the
/// place goes first and comes back last, and until then it is met afresh.
pub(crate) fn write(
    root: &DataRoot,
    state: &SyncState,
    place: &str,
    (was, next): (&str, &str),
    known: &[String],
    again: impl FnOnce() -> Result<bool, SyncError>,
) -> Result<(), SyncError> {
    let state = sync::encode(state).map_err(|why| SyncError::Said(why.what))?;
    let both = format!("{was}\n{next}");
    // Read before anything is written: what is held ends it here.
    let held = holds(root, place, was).map_err(SyncError::Said)?;
    let mut ours = if held { lines(root).map_err(SyncError::Said)? } else { Vec::new() };
    ours.retain(|taken| taken.device == was);
    let begun = root.create_dir("sync");
    begun
        .and_then(|()| if held { root.write(MARKED, both.as_bytes()) } else { root.write(PLACE, b"") })
        .map_err(unwritten)?;
    carry_over(root, ours, next).map_err(unwritten)?;
    // Another library than the sync began with is not marked, and what was agreed is not its.
    again()?;
    let kept = root
        .write(STATE, state.as_bytes())
        .and_then(|()| if known.is_empty() { Ok(()) } else { root.write(ASIDE, known.join("\n").as_bytes()) })
        .and_then(|()| {
            if held {
                return Ok(());
            }
            root.write(MARKED, both.as_bytes()).and_then(|()| root.write(PLACE, place.as_bytes()))
        });
    kept.map_err(unwritten)
}
