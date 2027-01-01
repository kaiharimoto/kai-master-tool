//! Whether a file's content is of the kind its name says. A damaged list may name a deck's file with what is another file's (B1776): it was
//! taken for a deck this app is too old to read, put on the shelf, and said again in this device's own list.
//!
//! What a later version wrote, which this one cannot read, still waits and is never lost. So a thing is refused only where it is surely
//! another: it lacks what every version writes, or it is known as a file of another kind ([`apart`]).

use super::synced_deck;
use super::synced_prefs::{self, FORMAT_PATH, FORMAT_SYNCED, SYNCED};
use crate::json::{self, Element, Object};
use crate::kotlin;

const WEBS: &str = "webs/";
const PREP: &str = "prefs/prep.json";
/// What Prep always writes.
const OF_PREP: [&str; 3] = ["events", "games", "profile"];

/// Whether `bytes` are what `path` names; none where they may be a later version's, or anything. A kind that is not looked into here always is.
#[must_use]
pub fn is(path: &str, bytes: &[u8]) -> Option<bool> {
    let of = || match json::parse_strict(&kotlin::decode_to_string(bytes)) {
        Ok(Element::Object(of)) => Some(of),
        _ => None,
    };
    let any = |of: &Object, fields: &[&str]| of.is_empty() || fields.iter().any(|field| of.get(field).is_some());
    let known = |fields: &[&str]| of().filter(|of| any(of, fields)).map(|_| true);
    if synced_deck::id_of(path).is_some() {
        let of = of()?;
        let whole = of.get("name").is_some() && of.get("main").is_some();
        // A web has a name too, and would be a deck with no cards.
        return if whole { Some(true) } else { synced_deck::read(bytes).map(|_| false) };
    }
    if let Some(id) = path.strip_prefix(WEBS).and_then(|web| web.strip_suffix(".json")) {
        return of()?.get("id").and_then(Element::content).map(|said| said == id);
    }
    match path {
        synced_prefs::PATH => known(SYNCED),
        FORMAT_PATH => known(FORMAT_SYNCED),
        PREP => known(&OF_PREP),
        _ => Some(true),
    }
}

/// Whether `a` and `b` are files of two kinds, where [`is`] looks into `a`'s.
#[must_use]
pub fn apart(a: &str, b: &str) -> bool {
    let folder = |path: &str| path.split_once('/').map(|(folder, _)| folder.to_string());
    folder(a) != folder(b) || (a.starts_with("prefs/") && a != b)
}
