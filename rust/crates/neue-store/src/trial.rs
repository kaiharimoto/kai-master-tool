//! The move and the way back, tried on a copy of a data folder (`docs/rust/R8.md`, "The first start on somebody's data"): the
//! folder is read and not a byte of it written. What would be kept is copied into a scratch folder, and there everything
//! happens as it will at the switch: the data is kept ([`adopt::keep`]), an app uses it, and it is put back
//! ([`adopt::put_back`]). Then every file is held against the one it came from.
//!
//! What it says holds counts only: never a file's name, a deck's or a value.

use std::fs;
use std::path::Path;
use std::time::Duration;

use neue_core::ai::swarm::{campaign_log, swarm_paths};
use neue_profile::DataRoot;
use rusqlite::Connection;

use crate::adopt;
use crate::check::DATABASE;
use crate::watch::Watch;

/// What the trial calls the version that wrote the data.
const FROM: &str = "trial";

/// The move and the way back tried on `folder`, said a line at a time.
///
/// # Errors
///
/// The lines, where the move would stop or something did not come back as it was.
pub fn verdict(folder: &Path) -> Result<Vec<String>, Vec<String>> {
    tried(folder).map_err(|why| vec![format!("move-check: {why}")])
}

fn tried(folder: &Path) -> Result<Vec<String>, String> {
    if neue_profile::is_kotlins_folder(folder).map_err(|why| why.to_string())? {
        return Err(format!(
            "{} is the Kotlin app's own data folder, or inside or round it: copy it somewhere else and check the copy",
            folder.display()
        ));
    }
    if !folder.join(DATABASE).is_file() {
        return Err(adopt::Stops::Nothing.to_string());
    }
    let said = |error: std::io::Error| error.to_string();
    let scratch = DataRoot::scratch().map_err(|why| why.to_string())?;
    let home = scratch.root().file_path("home").map_err(|why| why.to_string())?;
    let (files, _) = adopt::make(adopt::Home { folder, library: &folder.join(DATABASE) }, &home, &Watch::default())
        .map_err(|why| why.to_string())?;
    // As it was, laid out as a data folder is.
    let kept_beside = home.join("files");
    for file in adopt::files_in(folder).map_err(|why| why.to_string())? {
        let to = home.join(&file);
        fs::create_dir_all(to.parent().unwrap_or(&home)).map_err(said)?;
        fs::rename(kept_beside.join(&file), to).map_err(said)?;
    }
    if kept_beside.exists() {
        fs::remove_dir_all(&kept_beside).map_err(said)?;
    }
    let first = fs::read(home.join(DATABASE)).map_err(said)?;

    let kept = adopt::keep(&home, FROM, Duration::ZERO).map_err(|why| why.to_string())?;
    let (place, decks) = (kept.copy.place.clone(), kept.copy.held.decks.len());
    if kept.copy.files != files {
        return Err(format!("{files} files to keep, {} kept", kept.copy.files));
    }
    drop(kept);
    let settled = fs::read(home.join(&place).join(DATABASE)).map_err(said)?;

    // An app that used it since, as hard on it as one could be: every deck gone, and every file written over or removed.
    let used = Connection::open(home.join(DATABASE)).map_err(|why| why.to_string())?;
    used.execute("DELETE FROM deckEntity", []).map_err(|why| why.to_string())?;
    drop(used);
    for (at, file) in adopt::files_in(folder).map_err(|why| why.to_string())?.iter().enumerate() {
        let there = home.join(file);
        if at % 2 == 0 { fs::remove_file(there) } else { fs::write(there, b"written since") }.map_err(said)?;
    }

    let back = adopt::put_back(&home, &place, Duration::ZERO).map_err(|why| why.to_string())?;
    if fs::read(home.join(DATABASE)).map_err(said)? != settled {
        return Err("the database did not come back as it was kept".to_string());
    }
    let mut wrong = 0usize;
    for file in adopt::files_in(folder).map_err(|why| why.to_string())? {
        let (was, now) = (fs::read(folder.join(&file)), fs::read(home.join(&file)));
        let same = was.is_ok_and(|was| now.is_ok_and(|now| came_back(&file.to_string_lossy(), &was, &now)));
        wrong += usize::from(!same);
    }
    if wrong > 0 {
        return Err(format!("{wrong} of {files} files did not come back as they were"));
    }
    let mut lines = vec![
        format!("move-check: kept: the database with {decks} decks, and {files} files"),
        format!("move-check: after every deck was deleted and every file spoilt, {} files were put back", back.put),
        "move-check: each of them is as it was; the folder you gave was only read".to_string(),
    ];
    if settled != first {
        lines.insert(1, "move-check: a write the app had not finished was settled on the copy".to_string());
    }
    Ok(lines)
}

/// Whether `now` is `was`, the file at `name`, as it is put back: byte for byte, but for a Heavy Swarm campaign's log, which has a
/// line more, the one that pauses it.
fn came_back(name: &str, was: &[u8], now: &[u8]) -> bool {
    let name = name.replace('\\', "/");
    if name.strip_prefix("ai/").and_then(swarm_paths::campaign_of_log).is_none() {
        return was == now;
    }
    let (was, now) = (String::from_utf8_lossy(was), String::from_utf8_lossy(now));
    let last = campaign_log::read(Some(&now)).pop();
    last.is_some_and(|e| campaign_log::paused(&was, e.at, &e.why).is_ok_and(|text| text == now))
}
