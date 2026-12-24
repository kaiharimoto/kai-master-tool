//! Which of a deck's packages stand in use on this device, and what that makes of the numbers they proved (`:neue`'s
//! `CodeLibrary.mounted` and `AiCodeTools.restale`), over whatever reads Ai's files.
//!
//! No Kotlin of `:core`'s beside it: `tests/code_mounts.rs`.

use crate::ai::evidence::{evidence, ledger};

use super::code_package;
use super::code_tools::{admitted_path, hash, read_admitted, vouches_here};

/// `CodeLibrary.mounted(deck)`: the packages in use, admitted here and with their number checked, as proofs name them; `read` is one of Ai's files.
#[must_use]
pub fn mounted(deck: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let Some(manifest) = code_package::read_manifest(read(&code_package::manifest(deck)).as_deref()) else {
        return Vec::new();
    };
    let here = read_admitted(read(&admitted_path(deck)).as_deref());
    let named = |(name, version): &(String, i32)| {
        let text = read(&code_package::version(deck, name, *version))?;
        vouches_here(&here, &text).then(|| format!("{name}@{version}#{}", short(&text)))
    };
    manifest.in_use.0.iter().filter_map(named).collect()
}

/// A package file's hash as its proofs carry it.
#[must_use]
pub fn short(package_file: &str) -> String {
    hash(package_file).chars().take(12).collect()
}

/// `AiCodeTools.restale(deck)`: the deck's ledger with the numbers of packages no longer in use made stale; none where it
/// stands as it was.
#[must_use]
pub fn restaled(deck: &str, read: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let was = ledger::read(read(&ledger::path(deck)).as_deref());
    let next = evidence::unmounted(&was, &mounted(deck, read));
    if next == was { None } else { ledger::write(&next).ok() }
}
