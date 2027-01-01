//! What a sync puts among Ai's files while a lesson of Ai's is open, told to the lesson: a tool of its waits for a page of the web or a run
//! of the engine, another device's line comes into the same file meanwhile, and that is none of what the lesson wrote (B1719).
//! In memory alone; with no lesson open nothing is kept.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A file that came: where, by its path in the app's folder, and what it said before and after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Arrived {
    pub at: String,
    pub was: Option<String>,
    pub now: Option<String>,
}

/// Whether the file at `at`, in the app's folder, is one that a lesson may write in: Ai's notes, guides, books and skills, and the
/// Shootout's rubric.
fn learned(at: &str) -> bool {
    let book = at.strip_suffix(".book.json").is_some();
    ["ai/", "shootout/"].iter().any(|folder| at.starts_with(folder)) && (book || at.strip_suffix(".md").is_some())
}

/// What came since it was last asked; none where no lesson listens.
#[derive(Debug, Clone, Default)]
pub struct Meanwhile(Arc<Mutex<Option<Vec<Arrived>>>>);

impl Meanwhile {
    /// Held, nothing comes: whoever looks at the files and at what came sees both as of one moment.
    pub(crate) fn hold(&self) -> MutexGuard<'_, Option<Vec<Arrived>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The file at `at`, which said `was`, put there as `now` by `step`, and told of where it was.
    pub(crate) fn comes<E>(
        &self,
        at: &str,
        (was, now): (Option<&[u8]>, Option<&[u8]>),
        step: impl FnOnce() -> Result<(), E>,
    ) -> Result<(), E> {
        // A picture, a conversation or a replay is nothing that a lesson writes in, and is not kept for it.
        if !learned(at) {
            return step();
        }
        let text = |of: Option<&[u8]>| of.map(|bytes| std::str::from_utf8(bytes).map(String::from)).transpose();
        let (Ok(was), Ok(now)) = (text(was), text(now)) else { return step() };
        let mut listens = self.hold();
        let Some(all) = listens.as_mut() else {
            drop(listens);
            return step();
        };
        step()?;
        all.push(Arrived { at: at.to_string(), was, now });
        Ok(())
    }
}
