//! What Ai wrote into its memory by itself after a chat, found again later (LATER 40): the file beside each memory file ([`remembered`]),
//! and each change of it taken back.

use neue_core::ai::memory::ai_memory;
use neue_core::ai::memory::memory_review::MemoryChange;
use neue_core::ai::memory::remembered::{self, Mark};

use super::memory::on_disk;
use super::review;
use crate::shell::App;
use crate::tools::files;

/// A change that still stands: its mark, and what of it is there.
pub(super) type Standing = (Mark, MemoryChange);

fn entries(app: &App, path: &str) -> Result<Vec<String>, String> {
    let root = app.folder.as_ref().ok_or("there is no folder")?;
    Ok(on_disk(root, path)?.map(|text| ai_memory::parse(&text).entries).unwrap_or_default())
}

/// `changes`, written after the chat called `chat` at `at`, marked beside their files.
pub(super) fn keep(app: &App, changes: &[MemoryChange], chat: &str, at: i64) -> Result<(), String> {
    for change in changes {
        let held = remembered::path(&change.path);
        let marks = files::known_as(app, &held, remembered::read)?;
        let marks = marks.with(remembered::of(change, chat, at), &entries(app, &change.path)?);
        files::write(app, &held, &remembered::write(&marks).map_err(|why| why.what)?)?;
    }
    Ok(())
}

/// What still stands of what Ai wrote by itself in the memory file at `path`, oldest first. What does not read marks nothing.
pub(super) fn standing(app: &App, path: &str) -> Vec<Standing> {
    let marks = files::known_as(app, &remembered::path(path), remembered::read).unwrap_or_default();
    let there = entries(app, path).unwrap_or_default();
    marks.marks.into_iter().filter_map(|mark| Some((mark.clone(), mark.stands(path, &there)?))).collect()
}

/// `change` taken back, whatever stands of it now. Its mark goes with what it wrote.
pub(super) fn undo(app: &mut App, mark: &Mark, path: &str) -> Result<(), String> {
    let Some(change) = mark.stands(path, &entries(app, path)?) else { return Ok(()) };
    review::take_back(app, &change)
}
