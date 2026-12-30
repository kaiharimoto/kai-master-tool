//! A list kept in a file, read so that it can be written back: one that is not there is empty, and one that is there and does not
//! read is neither, or writing it would empty it (`readToChange`).

use neue_core::kotlin;
use neue_profile::DataRoot;

/// The list in the file at `path`, whole; none where the file is there and does not read, which is then never written over.
/// `read` says what its text holds, an empty list for one that does not read either.
pub(crate) fn to_change<T>(root: &DataRoot, path: &str, read: impl FnOnce(&str) -> Vec<T>) -> Option<Vec<T>> {
    if !there(root, path) {
        return Some(Vec::new());
    }
    let text = String::from_utf8(root.read(path).ok()?).ok()?;
    let kept = read(&text);
    let said = kotlin::trim(&text);
    let nothing = said.strip_prefix('[').and_then(|said| said.strip_suffix(']')).is_some_and(kotlin::is_blank);
    (!kept.is_empty() || said.is_empty() || nothing).then_some(kept)
}

/// Whether there is a file at `path`, one nothing can be said of included.
pub(crate) fn there(root: &DataRoot, path: &str) -> bool {
    !root.is_none(path)
}
