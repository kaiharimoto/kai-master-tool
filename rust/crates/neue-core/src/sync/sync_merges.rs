//! `core/sync/SyncMerges.kt`: two devices' files merged. Only a guide's Editor Suggestions stand here yet
//! (`ConflictRule.SUGGESTIONS`); the rest come with sync.
//!
//! Parity lane: `guide-suggestions`.

use crate::ai::report::book::book_suggestions;
use crate::kotlinx::Failure;

/// `SyncMerges.suggestions(base, mine, theirs)`: three ways, by suggestion; none when a side will not read.
///
/// # Errors
///
/// A number kept as it was that kotlinx cannot write.
pub fn suggestions(base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Result<Option<Vec<u8>>, Failure> {
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let merged = book_suggestions::merge(base.map(text).as_deref(), &text(mine), &text(theirs))?;
    Ok(merged.map(String::into_bytes))
}
