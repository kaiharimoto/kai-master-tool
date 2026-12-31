//! What Ai wrote into its memory by itself after a chat, found again later (LATER 40): the file beside each memory file ([`remembered`]),
//! and each change of it taken back.

use std::time::UNIX_EPOCH;

use neue_core::ai::memory::ai_memory;
use neue_core::ai::memory::memory_review::MemoryChange;
use neue_core::ai::memory::remembered::{self, Mark, Marks};

use super::memory::{self, on_disk};
use super::review;
use crate::shell::App;
use crate::tools::files;

/// A change that still stands: its mark, and what of it is there.
pub(super) type Standing = (Mark, MemoryChange);

fn entries(app: &App, path: &str) -> Result<Vec<String>, String> {
    let root = app.folder.as_ref().ok_or("there is no folder")?;
    Ok(on_disk(root, path)?.map(|text| ai_memory::parse(&text).entries).unwrap_or_default())
}

/// When the memory file at `path` was last written here; nothing settles where that is not known.
fn written(app: &App, path: &str) -> i64 {
    let at = app.folder.as_ref().and_then(|root| root.stamp(&memory::place(path)).ok());
    let since = at.and_then(|(_, at)| at.duration_since(UNIX_EPOCH).ok());
    since.and_then(|since| i64::try_from(since.as_millis()).ok()).unwrap_or(i64::MIN)
}

/// `changes`, written after the chat called `chat` at `at`, marked beside their files.
pub(super) fn keep(app: &App, changes: &[MemoryChange], chat: &str, at: i64) -> Result<(), String> {
    for change in changes {
        let held = remembered::path(&change.path);
        let marks = files::known_as(app, &held, remembered::read)?;
        let mut marks = marks.with(remembered::of(change, chat, at));
        marks.settle(&entries(app, &change.path)?, written(app, &change.path));
        files::write(app, &held, &remembered::write(&marks).map_err(|why| why.what)?)?;
    }
    Ok(())
}

/// What still stands of what Ai wrote by itself in the memory file at `path`, oldest first; the rest is over from now on. What does not
/// read marks nothing.
pub(super) fn standing(app: &App, path: &str) -> Vec<Standing> {
    let there = entries(app, path);
    let marks = changed(app, path, |marks| {
        // A file that cannot be read says nothing of what stands in it.
        if let Ok(there) = &there {
            marks.settle(there, written(app, path));
        }
    });
    let there = there.unwrap_or_default();
    let marks = marks.unwrap_or_default().marks;
    marks.into_iter().filter_map(|mark| Some((mark.clone(), mark.stands(path, &there)?))).collect()
}

/// The marks of the file at `path` read, changed by `does`, and written where that changed them.
fn changed(app: &App, path: &str, does: impl FnOnce(&mut Marks)) -> Result<Marks, String> {
    let held = remembered::path(path);
    let was = files::known_as(app, &held, remembered::read)?;
    let mut marks = was.clone();
    does(&mut marks);
    if marks != was {
        files::write(app, &held, &remembered::write(&marks).map_err(|why| why.what)?)?;
    }
    Ok(marks)
}

/// `mark` is done with: the change stays as it is, and is told of no more.
pub(super) fn ends(app: &App, mark: &Mark, path: &str) -> Result<(), String> {
    changed(app, path, |marks| marks.marks.iter_mut().filter(|m| m.id == mark.id).for_each(Mark::end)).map(|_| ())
}

/// `mark`'s change taken back, whatever stands of it now, and done with.
pub(super) fn undo(app: &mut App, mark: &Mark, path: &str) -> Result<(), String> {
    if let Some(change) = mark.stands(path, &entries(app, path)?) {
        review::take_back(app, &change)?;
    }
    ends(app, mark, path)
}
