//! What had been read outside the app before Ai wrote an entry ([`neue_core::ai::memory::read_from`]): set as a tool has written, whoever called
//! it, and said before whatever gives the entry. Nothing waits for it.

use neue_core::ai::crew::crew_review::MEMORY;
use neue_core::ai::crew::knowledge_reach::KnowledgeReach;
use neue_core::ai::memory::read_from::{self, Given, Marks};

use super::files;
use crate::shell::App;

/// The notes on the person.
pub(crate) const PERSON: &str = "USER.md";

/// A place as it stood before it was written.
pub(super) struct Stood {
    place: (String, &'static str),
    was: Option<String>,
    /// What whoever writes had read.
    from: Vec<String>,
}

/// The places of `resources` as they stand, about to be written by somebody who read `from` outside the app.
pub(super) fn stood(app: &App, resources: &[String], from: &[String]) -> Vec<Stood> {
    let places = resources.iter().flat_map(|r| read_from::places(r));
    places.map(|place| Stood { was: files::read(app, &place.0), from: from.to_vec(), place }).collect()
}

/// What was written there since, marked with it.
///
/// # Errors
///
/// Marks are there and do not read, which stay as they are, or they could not be written.
pub(super) fn marks(app: &App, stood: &[Stood]) -> Result<(), String> {
    stood.iter().try_for_each(|of| {
        let is = files::read(app, &of.place.0);
        put(app, (&of.place.0, of.place.1), (of.was.as_deref(), is.as_deref()), &of.from)
    })
}

fn put(app: &App, place: (&str, &str), (was, is): (Option<&str>, Option<&str>), from: &[String]) -> Result<(), String> {
    if was == is {
        return Ok(());
    }
    let held = read_from::path(place.0);
    let marks: Option<Marks> = match files::known(app, &held)? {
        Some(text) => Some(read_from::read(Some(&text)).ok_or_else(|| files::unknown(&held))?),
        None => None,
    };
    let Some(next) = read_from::wrote(marks.as_ref(), place, (was, is), from, crate::library::now()) else {
        return Ok(());
    };
    files::write(app, &held, &read_from::write(&next).map_err(|why| why.what)?)
}

/// The person wrote their own notes on themselves, which read `was` before: what is there from now on is theirs, or known.
pub(crate) fn by_hand(root: &neue_profile::DataRoot, was: Option<&str>) -> Result<(), String> {
    let held = format!("{}/{}", files::FOLDER, read_from::path(PERSON));
    if !root.is_none(&held) {
        return Ok(());
    }
    let text = read_from::write(&read_from::begun((PERSON, MEMORY), was)).map_err(|why| why.what)?;
    root.create_dir(&format!("{}/{}", files::FOLDER, read_from::FOLDER)).map_err(|why| why.to_string())?;
    root.write(&held, text.as_bytes()).map_err(|why| why.to_string())
}

/// What a reader of `text`, which was given what is in `reach`, is told of the entries in it, put before it, or nothing. With no `text` it was
/// given all of it.
pub(crate) fn words(app: &App, reach: &KnowledgeReach, text: Option<&str>) -> String {
    let mut all: Vec<String> =
        files::names(app, read_from::FOLDER).iter().map(|of| format!("{}/{of}", read_from::FOLDER)).collect();
    // The notes on the person say that nobody knows also where they have no marks yet.
    let person = read_from::path(PERSON);
    if !all.contains(&person) {
        all.push(person);
    }
    let given: Vec<Given> = read_from::in_reach(reach, &all)
        .into_iter()
        .map(|place| {
            let kept = files::read(app, &read_from::path(&place.0));
            let marks = kept.map(|kept| read_from::read(Some(&kept)).unwrap_or_default());
            Given { text: files::read(app, &place.0), marks, place }
        })
        .collect();
    let whole = || given.iter().filter_map(|of| of.text.as_deref()).collect::<Vec<_>>().join("\n");
    text.map_or_else(|| read_from::words(&whole(), &given), |text| read_from::words(text, &given))
}
