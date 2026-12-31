//! §3's first and third conditions on a copy of kai's data folder (`docs/perf/RUST-PLAN.md`, `docs/rust/R2.md`).
//!
//! The copy's database is read without a byte of it written ([`crate::read_copy`]), written whole into a scratch store
//! of the preview's own and read back, and the two compared as data; and every backup in the copy's `backups/` is
//! restored into a scratch store of its own. Every other file whose format the core has is read by it and written again,
//! and what came back held against what was there ([`files`]). The report holds counts, kinds of file and the names of keys
//! and fields, never a value or a file's own name: a deck's name, a card, a setting's value or a file's words never appear in
//! it. A key (`secrets/`, Ai's `credentials.*`, the course browser's profile) is never opened. What the check does not read
//! as data is counted by folder ([`Report::unread`]), so a run is never taken to cover what it did not read.

use std::path::Path;

use neue_core::json::{self, Element};
use neue_core::model::card::Card;
use neue_core::stored::documents;
use neue_profile::{DataRoot, Refusal};
use rusqlite::Connection;

use crate::decks::StoredDeck;
use crate::{OpenError, backup, cards, decks, files, prefs};

/// The Kotlin app's database inside its data folder (`DatabaseFactory.DATABASE_NAME`).
pub const DATABASE: &str = "kai_master_tool.db";

/// What the check found: what it read and did, a line each, and what was lost, a line each.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    /// What was read and done, as counts and names.
    pub lines: Vec<String>,
    /// What did not come back as it was. The check passes when this is empty.
    pub lost: Vec<String>,
    /// The copy's files the check did not read as data, a line for each top folder with how many files it holds: what
    /// a pass says nothing about.
    pub unread: Vec<String>,
    /// The places of a settings row whose stored value the app's own reading changes, as `<row>: <place>`. Not a
    /// loss when a `sanitised()` or a coercion the `stored-docs` lane holds explains it, but the check cannot tell
    /// that from a reader that drops or misreads a value, so a person traces each before a run counts as passing.
    pub moved: Vec<String>,
}

impl Report {
    /// Whether nothing was lost and reading moved nothing; a run with moved places passes only once they are traced.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.lost.is_empty() && self.moved.is_empty()
    }
}

/// Why the check did not run.
#[derive(Debug)]
pub enum CheckError {
    /// The folder is the Kotlin app's own, or inside or round it: the check reads a copy, never the folder the app
    /// writes.
    KotlinsOwn,
    /// The wall refused a scratch folder, or could not judge the folder.
    Wall(Refusal),
    /// The copy's database, or a scratch store, did not open.
    Open(OpenError),
    /// SQLite failed.
    Sqlite(rusqlite::Error),
    /// A backup's folder could not be listed or a backup read from the disk.
    Io(String),
}

impl From<rusqlite::Error> for CheckError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<OpenError> for CheckError {
    fn from(error: OpenError) -> Self {
        Self::Open(error)
    }
}

/// Everything a database holds, as the preview reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Every deck, by id.
    pub decks: Vec<StoredDeck>,
    /// The pool.
    pub cards: Vec<Card>,
    /// When the pool was saved.
    pub saved: Option<i64>,
    /// Every settings row, by key.
    pub prefs: Vec<(String, String)>,
}

impl Snapshot {
    /// What `connection` holds.
    ///
    /// # Errors
    ///
    /// SQLite fails.
    pub fn of(connection: &Connection) -> rusqlite::Result<Self> {
        let mut decks = decks::all(connection)?;
        decks.sort_by(|a, b| a.entry.id.cmp(&b.entry.id));
        let mut rows = Vec::new();
        for key in prefs::keys(connection)? {
            let text = prefs::get(connection, &key)?.unwrap_or_default();
            rows.push((key, text));
        }
        Ok(Self { decks, cards: cards::all(connection)?, saved: cards::status(connection)?.1, prefs: rows })
    }
}

/// Every leaf of a document by its dotted place, an array whole, as JSON text; none for text that is not JSON.
fn leaves(text: &str) -> Option<Vec<(String, String)>> {
    fn walk(element: &Element, prefix: &str, out: &mut Vec<(String, String)>) {
        match element {
            Element::Object(object) => {
                for (key, value) in object.entries() {
                    walk(value, &if prefix.is_empty() { key.to_string() } else { format!("{prefix}.{key}") }, out);
                }
            }
            other => out.push((prefix.to_string(), json::to_text(other))),
        }
    }
    let mut out = Vec::new();
    walk(&json::parse_strict(text).ok()?, "", &mut out);
    out.sort();
    Some(out)
}

/// A settings row as the app reads it, written as the app would write it back: none for a row the preview does not
/// type, which it keeps as it is.
fn as_read(key: &str, text: &str) -> Option<String> {
    match key {
        documents::NEUE_UI => documents::neue_ui_text(&documents::neue_ui(Some(text)).value).ok(),
        documents::WEBS => documents::webs_text(&documents::webs(Some(text)).value).ok(),
        documents::PREP => documents::prep_text(&documents::prep(Some(text)).value).ok(),
        documents::POOL => documents::pool_record(Some(text)).and_then(|r| documents::pool_record_text(&r).ok()),
        _ => None,
    }
}

/// The places where `a` and `b` differ, by name: a leaf only in one, or with another value.
fn places(a: &[(String, String)], b: &[(String, String)]) -> Vec<String> {
    let mut changed: Vec<String> = a
        .iter()
        .filter(|leaf| !b.contains(leaf))
        .chain(b.iter().filter(|leaf| !a.contains(leaf)))
        .map(|(place, _)| place.clone())
        .collect();
    changed.sort_unstable();
    changed.dedup();
    changed
}

/// What reading a settings row as the app does changes of its stored text: a line for each row, and the places whose
/// value moved. Defaults a newer build writes that an older one did not are only counted. A moved value is what
/// `sanitised()` or a coercion does, which the Kotlin app does to the row on its own next save, or a reader that drops
/// or misreads it; only a person can tell which, so each is named.
fn read_moves(before: &Snapshot) -> (Vec<String>, Vec<String>) {
    let mut lines = Vec::new();
    let mut places = Vec::new();
    for (key, text) in &before.prefs {
        if prefs::kept_as_it_is(key, text).is_some() {
            continue;
        }
        let Some(read) = as_read(key, text) else { continue };
        let (Some(stored), Some(read)) = (leaves(text), leaves(&read)) else { continue };
        let added = read.iter().filter(|(place, _)| !stored.iter().any(|(p, _)| p == place)).count();
        let moved: Vec<&str> =
            stored.iter().filter(|leaf| !read.contains(leaf)).map(|(place, _)| place.as_str()).collect();
        if added > 0 || !moved.is_empty() {
            lines.push(format!(
                "settings {key}: as the app reads it, {added} defaults added{}",
                if moved.is_empty() { String::new() } else { format!(", {} moved: {}", moved.len(), moved.join(", ")) }
            ));
        }
        places.extend(moved.iter().map(|place| format!("{key}: {place}")));
    }
    (lines, places)
}

/// What of `before` is not in `after` as it was, a line each, by count and name: what the check calls lost. A
/// settings row the preview types is compared as the app reads it, so a default an older build never wrote is not a
/// loss ([`read_moves`] says it); any other row is compared leaf by leaf.
#[must_use]
pub fn compare(before: &Snapshot, after: &Snapshot) -> Vec<String> {
    let mut lost = Vec::new();
    if before.decks.len() != after.decks.len() {
        lost.push(format!("decks: {} read, {} back", before.decks.len(), after.decks.len()));
    }
    for (i, deck) in before.decks.iter().enumerate() {
        match after.decks.iter().find(|d| d.entry.id == deck.entry.id) {
            None => lost.push(format!("deck {} of {}: not back", i + 1, before.decks.len())),
            Some(back) => {
                let (a, b) = (&deck.entry, &back.entry);
                let fields = [
                    ("name", a.name == b.name),
                    ("cards", a.deck == b.deck),
                    ("notes", a.notes == b.notes),
                    ("payload", deck.extended == back.extended),
                    ("created", a.created_at == b.created_at),
                    ("updated", a.updated_at == b.updated_at),
                ];
                for (field, same) in fields {
                    if !same {
                        lost.push(format!("deck {} of {}: its {field} differs", i + 1, before.decks.len()));
                    }
                }
            }
        }
    }
    if before.cards != after.cards {
        let differing = before.cards.iter().filter(|c| !after.cards.contains(c)).count();
        lost.push(format!(
            "cards: {} read, {} back, {differing} not as they were",
            before.cards.len(),
            after.cards.len()
        ));
    }
    if before.saved != after.saved {
        lost.push("cards: the time the pool was saved differs".to_string());
    }
    for (key, text) in &before.prefs {
        match after.prefs.iter().find(|(k, _)| k == key) {
            None => lost.push(format!("settings {key}: not back")),
            Some((_, back)) if back == text => {}
            Some((_, back)) => match (as_read(key, text), as_read(key, back)) {
                (Some(read), Some(read_back)) if read == read_back => {}
                (Some(read), Some(read_back)) => {
                    let changed = match (leaves(&read), leaves(&read_back)) {
                        (Some(a), Some(b)) => places(&a, &b),
                        _ => vec![String::from("its text")],
                    };
                    lost.push(format!(
                        "settings {key}: as the app reads it, {} not as they were: {}",
                        changed.len(),
                        changed.join(", ")
                    ));
                }
                _ => match (leaves(text), leaves(back)) {
                    (Some(a), Some(b)) => {
                        let changed = places(&a, &b);
                        if !changed.is_empty() {
                            lost.push(format!(
                                "settings {key}: {} not as they were: {}",
                                changed.len(),
                                changed.join(", ")
                            ));
                        }
                    }
                    _ => lost.push(format!("settings {key}: its text differs")),
                },
            },
        }
    }
    lost
}

/// `before` written into `connection`, a fresh store, as the preview would keep it: every deck's row as it stands, the
/// pool, each settings document read and saved as the preview saves it, and a row it never writes over
/// ([`prefs::kept_as_it_is`]) kept as it is.
fn write_back(connection: &mut Connection, before: &Snapshot) -> Result<Vec<String>, CheckError> {
    let mut lines = Vec::new();
    for deck in &before.decks {
        if decks::put(connection, deck).is_err() {
            lines.push("a deck's payload holds a number that is not finite".to_string());
        }
    }
    // A pool never saved stays unsaved: an empty one with a time would read as a pool saved empty.
    if before.saved.is_some() || !before.cards.is_empty() {
        cards::replace_all(connection, &before.cards, before.saved.unwrap_or(0))?;
        if before.saved.is_none() {
            // Cards with no word of when they were saved: the copy says none either.
            connection.execute("DELETE FROM cardSyncState", [])?;
        }
    }
    for (key, text) in &before.prefs {
        if let Some(why) = prefs::kept_as_it_is(key, text) {
            // What the preview never writes over, the copy holds as it was.
            prefs::upsert(connection, key, text)?;
            lines.push(format!("settings {key}: kept as it is: {why}"));
            continue;
        }
        let saved = match key.as_str() {
            documents::NEUE_UI => prefs::save_neue_ui(connection, &documents::neue_ui(Some(text)).value),
            documents::WEBS => prefs::save_webs(connection, &documents::webs(Some(text)).value),
            documents::PREP => prefs::save_prep(connection, &documents::prep(Some(text)).value),
            _ => match documents::pool_record(Some(text)) {
                Some(record) => prefs::save_pool_record(connection, &record),
                None => Err(prefs::SaveError::Unreadable),
            },
        };
        match saved {
            Ok(()) => {}
            Err(prefs::SaveError::Sqlite(e)) => return Err(CheckError::Sqlite(e)),
            Err(why) => lines.push(format!("settings {key}: not saved ({why:?})")),
        }
    }
    Ok(lines)
}

/// Folders the check does not even list: the keys, the command-line apps' own folder, the course browser's profile.
const NOT_LISTED: &[&str] = &["secrets", "cli-run", "browser"];

/// What of the copy the check does not read as data: every top folder but the backups, with its count of files of no kind
/// the core reads, and the loose files beside the database. Names of folders and counts only.
fn unread(folder: &Path, read: &files::Tallies) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut folders: Vec<String> = read.unknown.iter().map(|(name, files)| format!("{name}: {files} files")).collect();
    let mut loose = 0usize;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else { continue };
        if meta.is_dir() && NOT_LISTED.contains(&name.as_str()) {
            folders.push(format!("{name}: not listed"));
        } else if meta.is_file() && !name.starts_with(DATABASE) {
            loose += 1;
        }
    }
    folders.sort();
    if loose > 0 {
        folders.push(format!("beside the database: {loose} files"));
    }
    folders
}

/// Every backup in the copy's `backups/`, by file name, in order.
fn backups_in(folder: &Path) -> Result<Vec<std::path::PathBuf>, CheckError> {
    let dir = folder.join("backups");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| CheckError::Io(e.to_string()))?.path();
        if path.extension().is_some_and(|e| e == neue_core::backup::EXTENSION) && path.is_file() {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

/// What a run of the check on `folder` says, a line at a time: `Ok` when it passed, `Err` when it did not run or did not
/// pass. `cargo xtask copy-check` and the preview's own `--copy-check` both print these lines, so the two never say
/// different things.
///
/// # Errors
///
/// The check did not run, something was lost, or reading moved a stored value no one has traced yet.
pub fn verdict(folder: &Path) -> Result<Vec<String>, Vec<String>> {
    let report = check_copy(folder).map_err(|e| {
        vec![match e {
            CheckError::KotlinsOwn => format!(
                "copy-check: {} is the Kotlin app's own data folder, or inside or round it: copy it somewhere else and \
                 check the copy",
                folder.display()
            ),
            CheckError::Open(why) => format!("copy-check: the check did not run: {why}"),
            other => format!("copy-check: the check did not run: {other:?}"),
        }]
    })?;
    let mut said: Vec<String> = report.lines.iter().map(|line| format!("copy-check: {line}")).collect();
    said.extend(report.unread.iter().map(|line| format!("copy-check: not read as data yet: {line}")));
    if !report.passed() {
        if !report.lost.is_empty() {
            said.push(format!("copy-check: lost\n  {}", report.lost.join("\n  ")));
            return Err(said);
        }
        said.push(format!(
            "copy-check: nothing lost, but reading moved {} stored values; the run passes only once each is traced to a \
             sanitised() or coercion the stored-docs lane holds (docs/rust/R2.md):\n  {}",
            report.moved.len(),
            report.moved.join("\n  ")
        ));
        return Err(said);
    }
    said.push("copy-check: nothing lost of the database, the backups and the files read as data".to_string());
    if !report.unread.is_empty() {
        said.push(
            "copy-check: the files counted above are carried as they are and not read as data, so this run says nothing of them"
                .to_string(),
        );
    }
    Ok(said)
}

/// The check, on the copy of a data folder at `folder`.
///
/// # Errors
///
/// The folder is the Kotlin app's own, its database does not open, or a scratch folder cannot be made.
pub fn check_copy(folder: &Path) -> Result<Report, CheckError> {
    if neue_profile::is_kotlins_folder(folder).map_err(CheckError::Wall)? {
        return Err(CheckError::KotlinsOwn);
    }
    let mut report = Report::default();
    let original = crate::read_copy(&folder.join(DATABASE))?;
    let before = Snapshot::of(&original)?;
    let keys: Vec<&str> = before.prefs.iter().map(|(k, _)| k.as_str()).collect();
    report.lines.push(format!(
        "database: version {}, {} decks, {} cards, settings rows {}",
        crate::schema::version(&original)?,
        before.decks.len(),
        before.cards.len(),
        keys.join(", ")
    ));
    let scratch = DataRoot::scratch().map_err(CheckError::Wall)?;
    let mut copy = crate::open(scratch.root())?;
    report.lines.extend(write_back(&mut copy, &before)?);
    let after = Snapshot::of(&copy)?;
    let (said, moved) = read_moves(&before);
    report.lines.extend(said);
    report.moved = moved;
    report.lost.extend(compare(&before, &after));
    report.lines.push(format!("written into a store of the preview's own and read back: {} lost", report.lost.len()));

    for file in backups_in(folder)? {
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = std::fs::read(&file).map_err(|e| CheckError::Io(e.to_string()))?;
        let read = match backup::read(&bytes) {
            Ok(read) => read,
            Err(why) => {
                report.lost.push(format!("backup {name}: does not read ({why:?})"));
                continue;
            }
        };
        let room = DataRoot::scratch().map_err(CheckError::Wall)?;
        let store = crate::open(room.root())?;
        match backup::restore(&store, room.root(), &read, 0) {
            Ok(done) => {
                report.lines.push(format!(
                    "backup {name}: by {} ({}), {} decks and {} files back, settings {}",
                    read.manifest.version,
                    read.manifest.reason,
                    done.decks,
                    done.files,
                    done.settings.join(", ")
                ));
                if i64::try_from(done.decks).ok() != Some(i64::from(read.manifest.decks)) {
                    report.lost.push(format!("backup {name}: {} decks said, {} back", read.manifest.decks, done.decks));
                }
                for (entry, why) in done.left {
                    report.lost.push(format!("backup {name}: {entry} left: {why}"));
                }
            }
            Err(why) => report.lost.push(format!("backup {name}: did not restore ({why:?})")),
        }
    }
    let read = files::read_all(folder, &[NOT_LISTED, &["backups"]].concat());
    said_of_files(&read, &mut report);
    report.unread = unread(folder, &read);
    Ok(report)
}

/// What reading the folder's files as data came to, by kind: how many, what does not read, and which keys moved.
fn said_of_files(read: &files::Tallies, report: &mut Report) {
    for (kind, tally) in &read.kinds {
        report.lines.push(format!("{kind}: {} read as data", tally.files - tally.unread));
        if tally.unread > 0 {
            report.lost.push(format!("{kind}: {} of {} do not read", tally.unread, tally.files));
        }
        report.moved.extend(tally.moved.iter().map(|(key, files)| format!("{kind}: {key} (in {files})")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::model::card::CardId;
    use neue_core::model::deck::Deck;

    fn snapshot_with_two_decks() -> (tempfile::TempDir, Snapshot) {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let connection = crate::open(&root).expect("a store");
        let deck = Deck { main: vec![CardId(1)], extra: vec![], side: vec![] };
        decks::save(&connection, "d1", "One", &deck, None, "", 5).expect("a deck");
        decks::save(&connection, "d2", "Two", &deck, None, "n", 6).expect("a deck");
        prefs::upsert(&connection, "neue.ui", r#"{"scale":1.25}"#).expect("a row");
        let snapshot = Snapshot::of(&connection).expect("read");
        (dir, snapshot)
    }

    #[test]
    fn a_snapshot_is_its_own_equal() {
        let (_dir, before) = snapshot_with_two_decks();
        assert!(compare(&before, &before.clone()).is_empty());
    }

    #[test]
    fn a_row_dropped_is_lost_and_said_without_its_values() {
        let (_dir, before) = snapshot_with_two_decks();
        let mut after = before.clone();
        after.decks.pop();
        let lost = compare(&before, &after);
        assert_eq!(lost, ["decks: 2 read, 1 back", "deck 2 of 2: not back"]);
        let mut renamed = before.clone();
        renamed.decks[0].entry.name = String::from("Changed");
        assert_eq!(compare(&before, &renamed), ["deck 1 of 2: its name differs"]);
        let mut moved = before.clone();
        moved.prefs[0].1 = String::from(r#"{"scale":1.5}"#);
        assert_eq!(compare(&before, &moved), ["settings neue.ui: as the app reads it, 1 not as they were: scale"]);
        assert!(!lost.iter().chain(compare(&before, &renamed).iter()).any(|l| l.contains("One") || l.contains("Two")));
    }

    /// A pool that did not come back whole is a loss, and so is a row the app does not read as its own; neither by its words.
    #[test]
    fn a_pool_or_a_row_that_differs_is_a_loss() {
        let (_dir, mut before) = snapshot_with_two_decks();
        let card = |id: i32, name: &str| Card { id: CardId(id), name: format!("Made-up {name}"), ..Card::default() };
        before.cards = vec![card(1, "A"), card(2, "B")];
        before.saved = Some(9);
        before.prefs.push(("made.up".to_string(), r#"{"a":1,"b":2}"#.to_string()));
        let mut after = before.clone();
        after.cards[1] = card(2, "C");
        assert_eq!(compare(&before, &after), ["cards: 2 read, 2 back, 1 not as they were"]);
        let mut after = before.clone();
        after.saved = None;
        assert_eq!(compare(&before, &after), ["cards: the time the pool was saved differs"]);
        let mut after = before.clone();
        after.prefs.last_mut().expect("the row").1 = r#"{"a":1,"b":3}"#.to_string();
        assert_eq!(compare(&before, &after), ["settings made.up: 1 not as they were: b"]);
        after.prefs.last_mut().expect("the row").1 = r#"{"b":2, "a":1}"#.to_string();
        assert!(compare(&before, &after).is_empty(), "the same said in another order");
        after.prefs.pop();
        assert_eq!(compare(&before, &after), ["settings made.up: not back"]);
        // And the pool written into a store is read back as it was, with its time or without.
        for saved in [Some(9), None] {
            before.saved = saved;
            let scratch = DataRoot::scratch().expect("a folder");
            let mut store = crate::open(scratch.root()).expect("a store");
            write_back(&mut store, &before).expect("written");
            let back = Snapshot::of(&store).expect("read");
            assert_eq!((back.cards.len(), back.saved), (2, saved));
            assert_eq!(back.cards, before.cards);
        }
    }

    /// The whole check on a made-up copy: well, it says nothing was lost; and what is wrong with a backup or a file in it is said.
    #[test]
    fn a_whole_copy_is_well_or_what_it_lost_is_said() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let copy = dir.path().join("copy");
        let root = DataRoot::open_at(&copy).expect("a data folder");
        let store = crate::open(&root).expect("a store");
        let deck = Deck { main: vec![CardId(1)], extra: vec![], side: vec![CardId(2)] };
        decks::save(&store, "d1", "One", &deck, None, "", 5).expect("a deck");
        let rows = [
            ("neue.webs", r#"{"webs":[{"id":"w1","name":"Lake","entries":[{"deckId":"d1"}]}]}"#),
            ("neue.prep", r#"{"active":"e1"}"#),
        ];
        for (key, text) in rows {
            // As the app itself writes it: a list is held against another whole, with the defaults of what is in it.
            prefs::upsert(&store, key, &as_read(key, text).expect("read")).expect("a row");
        }
        let made = backup::Made { version: "1.0.0", reason: "By hand", device: "made-up", at: 5 };
        let good = backup::write(&store, &root, &made).expect("a backup");
        drop(store);
        std::fs::rename(root.file_path(crate::file(&root)).expect("inside"), copy.join(DATABASE))
            .expect("Kotlin's name");
        std::fs::create_dir_all(copy.join("backups")).expect("made");
        std::fs::write(copy.join("backups/a.nmtbackup"), &good).expect("written");
        std::fs::write(copy.join("backups/notes.txt"), b"no backup").expect("written");
        let whole = check_copy(&copy).expect("it ran");
        assert_eq!(whole.lost, Vec::<String>::new());
        let said = verdict(&copy);
        let words = said.clone().unwrap_or_else(|said| said).join("\n");
        assert_eq!(said.is_ok(), whole.passed(), "{words}");
        assert!(words.contains("backup a.nmtbackup: by 1.0.0 (By hand), 1 decks and 0 files back"), "{words}");
        assert!(words.contains("1 decks, 0 cards, settings rows neue.prep, neue.webs"), "{words}");
        assert!(said.is_ok(), "{words}");

        // A backup cut off, one short of a deck it says it has, and one with a deck that does not read.
        let short = backup::read(&good).expect("read");
        let again = |entries: &[(&str, &[u8])]| {
            use std::io::Write as _;
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (name, data) in entries {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).expect("an entry");
                zip.write_all(data).expect("its bytes");
            }
            zip.finish().expect("a zip").into_inner()
        };
        let without: Vec<(&str, &[u8])> = short.entries().filter(|(name, _)| !name.starts_with("decks/")).collect();
        std::fs::write(copy.join("backups/b.nmtbackup"), again(&without)).expect("written");
        let mut bad = without.clone();
        bad.push(("decks/d1.json", b"not a deck"));
        std::fs::write(copy.join("backups/c.nmtbackup"), again(&bad)).expect("written");
        std::fs::write(copy.join("backups/d.nmtbackup"), &good[..40]).expect("written");
        let words = verdict(&copy).expect_err("it is said").join("\n");
        for lost in [
            "backup b.nmtbackup: 1 decks said, 0 back",
            "backup c.nmtbackup: 1 decks said, 0 back",
            "backup c.nmtbackup: decks/d1.json left: not a deck",
            "backup d.nmtbackup: does not read",
        ] {
            assert!(words.contains(lost), "{lost}\n{words}");
        }
        assert!(words.contains("copy-check: lost"), "{words}");
    }

    /// A row an older release wrote holds fewer fields than this build writes back: the defaults it adds are said, and
    /// nothing is lost; a value the app reads differently is. A pool never saved stays unsaved.
    #[test]
    fn a_row_an_older_build_wrote_comes_back_with_its_defaults_and_nothing_lost() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let connection = crate::open(&root).expect("a store");
        let old = r#"{"present":{"style":"SPOTLIGHT","creator":"made-up","open":"p1"}}"#;
        prefs::upsert(&connection, "neue.ui", old).expect("a row");
        prefs::upsert(&connection, "neue.prep", "{}").expect("a row");
        let before = Snapshot::of(&connection).expect("read");
        let back_dir = tempfile::tempdir().expect("a temporary folder");
        let back_root = DataRoot::open_at(&back_dir.path().join("data")).expect("a data folder");
        let mut back = crate::open(&back_root).expect("a store");
        let said = write_back(&mut back, &before).expect("written");
        let after = Snapshot::of(&back).expect("read");
        assert!(compare(&before, &after).is_empty(), "{:?} {said:?}", compare(&before, &after));
        let (said, moved) = read_moves(&before);
        assert!(
            said.iter()
                .any(|l| l.starts_with("settings neue.ui: as the app reads it,") && l.contains("defaults added")),
            "{said:?}"
        );
        assert!(moved.is_empty(), "only defaults were added: {moved:?}");
        assert!(!said.iter().any(|l| l.contains("made-up")), "names only, never a value");

        let mut changed = after.clone();
        let row = changed.prefs.iter_mut().find(|(k, _)| k == "neue.ui").expect("the row");
        row.1 = row.1.replace("\"made-up\"", "\"another\"");
        assert_eq!(
            compare(&before, &changed),
            ["settings neue.ui: as the app reads it, 1 not as they were: present.creator"]
        );
    }

    /// A value the app's reading changes is named apart from what was added, and the run does not pass until a person
    /// has traced it: the check cannot tell `sanitised()` from a reader that loses the value.
    #[test]
    fn a_value_reading_moves_is_named_and_holds_the_run_back() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let connection = crate::open(&root).expect("a store");
        prefs::upsert(&connection, "neue.ui", r#"{"poolWidth":5000.0,"foil":"made-up"}"#).expect("a row");
        let before = Snapshot::of(&connection).expect("read");
        let (lines, moved) = read_moves(&before);
        assert_eq!(moved, ["neue.ui: poolWidth"], "{lines:?}");
        assert!(lines.iter().any(|l| l.contains("1 moved: poolWidth")), "{lines:?}");
        assert!(!lines.iter().any(|l| l.contains("5000") || l.contains("made-up")), "names only, never a value");
        let report = Report { moved, ..Report::default() };
        assert!(!report.passed(), "a moved value holds the run back until it is traced");
    }

    #[test]
    fn what_is_not_read_is_counted_by_folder_and_the_keys_are_not_listed() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let copy = dir.path();
        for (place, words) in [
            ("ai/decks/d1.md", "a guide"),
            ("ai/playbooks/d1.json", "{}"),
            ("duel/replays/r1.json", "{}"),
            ("secrets/neue.keys", "a key"),
            ("backups/a.nmtbackup", "a backup"),
            ("loose.txt", "beside"),
            (DATABASE, "the database"),
        ] {
            let path = copy.join(place);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
            std::fs::write(path, words).expect("written");
        }
        assert_eq!(
            unread(copy, &files::read_all(copy, NOT_LISTED)),
            ["ai: 1 files", "backups: 1 files", "secrets: not listed", "beside the database: 1 files"],
            "a guide in words is not read as data; the playbook and the replay are, and do not read"
        );
    }

    #[test]
    fn the_kotlin_apps_own_folder_is_refused() {
        let env = neue_profile::Env::of_process().expect("this process");
        let root = neue_profile::production_roots(&env).expect("its folders").into_iter().next().expect("one");
        assert!(matches!(check_copy(Path::new(&root.text())), Err(CheckError::KotlinsOwn)));
    }
}
