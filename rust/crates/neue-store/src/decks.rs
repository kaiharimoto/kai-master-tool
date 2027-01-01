//! `core/data/DeckRepository.kt`: saved decks, one row of `deckEntity` each.
//!
//! A deck's sections are kept as comma-separated passcodes, its `.ydkx` payload as compact JSON, and the order the
//! library lists them in is the last saved first. A payload that does not read as a JSON object reads as none: the
//! deck itself is still read whole.

use neue_core::data::card_mapper::{join_ids, split_ids};
use neue_core::json::{self, Element, Object};
use neue_core::model::deck::{Deck, DeckEntry};
use rusqlite::{Connection, OptionalExtension, Row, params};

/// `StoredDeck`: a saved deck and the `.ydkx` payload it was imported with.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredDeck {
    /// The deck.
    pub entry: DeckEntry,
    /// Its payload, when it has one that reads as an object.
    pub extended: Option<Object>,
}

/// The payload's text as the deck's row keeps it, or none; a JSON number written again as kotlinx writes it.
///
/// # Errors
///
/// A number in the payload that is not finite, which kotlinx refuses to write.
fn payload_text(extended: Option<&Object>) -> Result<Option<String>, json::EncodingError> {
    extended.map(|object| json::write(&Element::Object(object.clone()))).transpose()
}

/// The payload a row's text holds: a JSON object read as `Json { ignoreUnknownKeys }` reads it, or none.
fn payload_of(raw: Option<String>) -> Option<Object> {
    match json::parse_strict(&raw?).ok()? {
        Element::Object(object) => Some(object),
        _ => None,
    }
}

fn stored(row: &Row<'_>) -> rusqlite::Result<StoredDeck> {
    let (main, extra, side): (String, String, String) = (row.get("main")?, row.get("extra")?, row.get("side")?);
    Ok(StoredDeck {
        entry: DeckEntry {
            id: row.get("id")?,
            name: row.get("name")?,
            deck: Deck { main: split_ids(&main), extra: split_ids(&extra), side: split_ids(&side) },
            created_at: row.get("createdAtEpochMs")?,
            updated_at: row.get("updatedAtEpochMs")?,
            notes: row.get("notes")?,
        },
        extended: payload_of(row.get("extendedJson")?),
    })
}

/// What a deck's row holds beside its cards, where it is there and does not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    /// The deck's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The text, as it stands.
    pub text: String,
}

/// The decks whose groups, siding and the rest beside their cards do not read: each opens without them, and sent so to another
/// device it would take them from it.
///
/// # Errors
///
/// SQLite fails.
pub fn unread(connection: &Connection) -> rusqlite::Result<Vec<Unread>> {
    let mut statement = connection
        .prepare("SELECT id, name, extendedJson FROM deckEntity WHERE extendedJson IS NOT NULL ORDER BY id")?;
    let rows = statement.query_map([], |row| Ok(Unread { id: row.get(0)?, name: row.get(1)?, text: row.get(2)? }))?;
    rows.filter(|row| row.as_ref().map_or(true, |row| broken(&row.text))).collect()
}

/// `of`'s row without the text that did not read, once that is kept elsewhere; a row that holds another by now is left.
///
/// # Errors
///
/// SQLite fails.
pub fn let_go(connection: &Connection, of: &Unread) -> rusqlite::Result<()> {
    let sql = "UPDATE deckEntity SET extendedJson = NULL WHERE id = ? AND extendedJson = ?";
    connection.execute(sql, params![of.id, of.text]).map(|_| ())
}

/// Whether a payload is there and does not read.
fn broken(text: &str) -> bool {
    !neue_core::kotlin::is_blank(text) && payload_of(Some(text.to_string())).is_none()
}

/// Why a deck was not saved.
#[derive(Debug)]
pub enum SaveError {
    /// SQLite failed.
    Sqlite(rusqlite::Error),
    /// The payload holds a number that is not finite.
    Payload(json::EncodingError),
    /// What the row holds beside the deck's cards does not read, and saving would lose it.
    Unreadable,
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sqlite(why) => write!(f, "{}", crate::said(why)),
            Self::Payload(_) => write!(f, "a number kept with it cannot be written"),
            Self::Unreadable => write!(
                f,
                "its groups and siding on this device cannot be read or set aside, and saving would lose them. Free some space, and open the app again"
            ),
        }
    }
}

impl From<rusqlite::Error> for SaveError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// `all`: every saved deck, the last saved first.
///
/// # Errors
///
/// SQLite fails.
pub fn all(connection: &Connection) -> rusqlite::Result<Vec<StoredDeck>> {
    let mut statement = connection.prepare("SELECT * FROM deckEntity ORDER BY updatedAtEpochMs DESC")?;
    statement.query_map([], stored)?.collect()
}

/// Every saved deck's id, the last saved last: whether the rest of its row reads is not asked.
///
/// # Errors
///
/// SQLite fails.
pub fn ids(connection: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut statement = connection.prepare("SELECT id FROM deckEntity ORDER BY updatedAtEpochMs")?;
    statement.query_map([], |row| row.get(0))?.collect()
}

/// Whether a deck was refused for its own row, which holds what does not read, and not because the library does not answer.
#[must_use]
pub fn is_its_own_fault(why: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::{CannotOpen, DatabaseBusy, DatabaseLocked, SystemIoFailure};
    !matches!(why.sqlite_error_code(), Some(CannotOpen | DatabaseBusy | DatabaseLocked | SystemIoFailure))
}

/// `hasAny`: whether the library holds any deck.
///
/// # Errors
///
/// SQLite fails.
pub fn has_any(connection: &Connection) -> rusqlite::Result<bool> {
    connection.query_row("SELECT COUNT(*) FROM deckEntity", [], |row| row.get::<_, i64>(0)).map(|count| count > 0)
}

/// `byId`.
///
/// # Errors
///
/// SQLite fails.
pub fn by_id(connection: &Connection, id: &str) -> rusqlite::Result<Option<StoredDeck>> {
    connection.query_row("SELECT * FROM deckEntity WHERE id = ?", [id], stored).optional()
}

/// `save`: the deck written whole at `now`, its first save's time kept.
///
/// # Errors
///
/// SQLite fails, the payload holds a number that is not finite, or the row's own payload does not read. That one is kept
/// in a file as the library is opened (`neue_pages::library::set_aside`), so it is still here only where it could not be.
pub fn save(
    connection: &Connection,
    id: &str,
    name: &str,
    deck: &Deck,
    extended: Option<&Object>,
    notes: &str,
    now: i64,
) -> Result<StoredDeck, SaveError> {
    let there = connection
        .query_row("SELECT createdAtEpochMs, extendedJson FROM deckEntity WHERE id = ?", [id], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?))
        })
        .optional()?;
    if there.as_ref().is_some_and(|(_, payload)| payload.as_deref().is_some_and(broken)) {
        return Err(SaveError::Unreadable);
    }
    let created = there.map_or(now, |(created, _)| created);
    let payload = payload_text(extended).map_err(SaveError::Payload)?;
    connection.execute(
        "INSERT OR REPLACE INTO deckEntity(id, name, main, extra, side, notes, extendedJson, createdAtEpochMs, updatedAtEpochMs)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![id, name, join_ids(&deck.main), join_ids(&deck.extra), join_ids(&deck.side), notes, payload, created, now],
    )?;
    Ok(StoredDeck {
        entry: DeckEntry {
            id: id.to_string(),
            name: name.to_string(),
            deck: deck.clone(),
            created_at: created,
            updated_at: now,
            notes: notes.to_string(),
        },
        extended: extended.cloned(),
    })
}

/// A deck's row written as it stands, its times included: what a copy of a library is made with. The app's own
/// saves go through [`save`].
///
/// # Errors
///
/// SQLite fails, or the payload holds a number that is not finite.
pub fn put(connection: &Connection, deck: &StoredDeck) -> Result<(), SaveError> {
    let e = &deck.entry;
    let payload = payload_text(deck.extended.as_ref()).map_err(SaveError::Payload)?;
    connection.execute(
        "INSERT OR REPLACE INTO deckEntity(id, name, main, extra, side, notes, extendedJson, createdAtEpochMs, updatedAtEpochMs)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            e.id,
            e.name,
            join_ids(&e.deck.main),
            join_ids(&e.deck.extra),
            join_ids(&e.deck.side),
            e.notes,
            payload,
            e.created_at,
            e.updated_at
        ],
    )?;
    Ok(())
}

/// `delete`.
///
/// # Errors
///
/// SQLite fails.
pub fn delete(connection: &Connection, id: &str) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM deckEntity WHERE id = ?", [id]).map(|_| ())
}

/// `rename`: a new name, and `now` as its last change.
///
/// # Errors
///
/// SQLite fails.
pub fn rename(connection: &Connection, id: &str, name: &str, now: i64) -> rusqlite::Result<()> {
    connection
        .execute("UPDATE deckEntity SET name = ?, updatedAtEpochMs = ? WHERE id = ?", params![name, now, id])
        .map(|_| ())
}
