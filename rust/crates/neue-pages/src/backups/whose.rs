//! Whose a backup is, and which of its conversations come from another device by it: what was read in those is not known here, and
//! is noted before any of them is in its place, as of those a sync brings ([`Engine::arrived`]).
//!
//! A backup says whose it is by the name of the device alone. One of this device's own marks nothing. One of another's, and one that
//! does not say, is judged by each conversation: one that says nothing the one here does not say already is an older copy of it, and
//! this device knows all of that.
//!
//! [`Engine::arrived`]: crate::ai::crews::Engine::arrived

use neue_core::backup::{BackupManifest, paths};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_profile::DataRoot;
use neue_store::backup::Backup;

use crate::ai::crews::talk_of;

/// What a device is called that has no name: it says nothing of which it is.
const UNNAMED: &str = "This computer";

/// Whether the backup `made` was made by the device called `here`.
fn is_own(made: &BackupManifest, here: &str) -> bool {
    !kotlin::is_blank(here) && here != UNNAMED && made.device == here
}

/// The conversations of `backup` that come from another device than `here`, whose folder is `root`: each by its id, with its
/// entry's name.
pub(super) fn arriving(backup: &Backup, root: &DataRoot, here: &str) -> Vec<(String, String)> {
    if is_own(&backup.manifest, here) {
        return Vec::new();
    }
    let talks = backup.entries().filter(|(name, _)| paths::route(name) == paths::Route::Ai);
    let talks = talks.filter_map(|(name, data)| Some((talk_of(name)?, name, data)));
    let new = talks.filter(|(_, name, data)| !root.read(name).is_ok_and(|kept| says_no_more(data, &kept)));
    new.map(|(talk, name, _)| (talk.to_string(), name.to_string())).collect()
}

/// Whether the conversation `came` says nothing to a model that `kept` does not: it began with the same instructions, its messages
/// are the first of those here, and it has no summary, nor another it carries on from, but the same. One that does not read says
/// nobody knows what.
fn says_no_more(came: &[u8], kept: &[u8]) -> bool {
    let read = |bytes: &[u8]| match json::parse(std::str::from_utf8(bytes).ok()?) {
        Ok(Element::Object(talk)) => Some(talk),
        _ => None,
    };
    let (Some(came), Some(kept)) = (read(came), read(kept)) else { return false };
    let of = |talk: &Object, key: &str| match talk.get(key) {
        None | Some(Element::Null) => Element::string(""),
        Some(said) => said.clone(),
    };
    let same = |key: &str| of(&came, key) == of(&kept, key);
    let adds_none = |key: &str| of(&came, key).content() == Some("") || same(key);
    let turns = |talk: &Object| match talk.get("turns") {
        None => Some(Vec::new()),
        Some(Element::Array(turns)) => Some(turns.clone()),
        Some(_) => None,
    };
    let (Some(ours), Some(theirs)) = (turns(&kept), turns(&came)) else { return false };
    same("system") && adds_none("summary") && adds_none("carriedFrom") && ours.starts_with(&theirs)
}
