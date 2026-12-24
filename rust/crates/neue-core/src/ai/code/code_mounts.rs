//! Which of a deck's packages stand in use on this device, and what that makes of the numbers they proved (`:neue`'s
//! `CodeLibrary.mounted` and `AiCodeTools.restale`), over whatever reads Ai's files.
//!
//! No Kotlin of `:core`'s beside it: `tests/code_mounts.rs`.

use crate::ai::evidence::{evidence, ledger};
use crate::kotlin;

use super::code_package;
use super::code_tools::{admitted_path, hash, read_admitted, vouches_here};

/// One of Ai's files, none where it is not there; why, where it is there and could not be read.
pub type Read<'r> = &'r dyn Fn(&str) -> Result<Option<String>, String>;

/// `CodeLibrary.mounted(deck)`: the packages in use, admitted here and with their number checked, as proofs name them.
///
/// # Errors
///
/// Where a file is there and does not read just now, which says nothing of what is in use.
pub fn mounted(deck: &str, read: Read<'_>) -> Result<Vec<String>, String> {
    // With no manifest nothing is in use: the first package taken back leaves none.
    let kept = read(&code_package::manifest(deck))?;
    let manifest = code_package::read_manifest(kept.as_deref());
    if kept.is_some() && manifest.is_none() {
        return Err("the list of the deck's packages does not read".into());
    }
    let kept = read(&admitted_path(deck))?;
    let here = read_admitted(kept.as_deref());
    if here.0.is_empty() && kept.is_some_and(|text| kotlin::trim(&text) != "{}") {
        return Err("the list of what this device admitted does not read".into());
    }
    let mut all = Vec::new();
    for (name, version) in manifest.iter().flat_map(|m| &m.in_use.0) {
        let Some(text) = read(&code_package::version(deck, name, *version))? else { continue };
        if vouches_here(&here, &text) {
            all.push(format!("{name}@{version}#{}", short(&text)));
        }
    }
    Ok(all)
}

/// A package file's hash as its proofs carry it.
#[must_use]
pub fn short(package_file: &str) -> String {
    hash(package_file).chars().take(12).collect()
}

/// `AiCodeTools.restale(deck)`: the deck's ledger with the numbers of packages no longer in use made stale; none where it
/// stands as it was.
///
/// # Errors
///
/// As [`mounted`]: the ledger is left as it is then, for nothing makes a number checked again.
pub fn restaled(deck: &str, read: Read<'_>) -> Result<Option<String>, String> {
    let mounted = mounted(deck, read)?;
    let was = ledger::read(read(&ledger::path(deck))?.as_deref());
    let next = evidence::unmounted(&was, &mounted);
    if next == was { Ok(None) } else { ledger::write(&next).map(Some).map_err(|why| format!("{why:?}")) }
}
