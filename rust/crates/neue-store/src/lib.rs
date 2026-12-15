//! The Rust preview's database: the Kotlin app's SQLite schema, version 4, kept behind the data wall.
//!
//! The Kotlin app keeps its cards, decks and settings in one SQLite file whose schema `SQLDelight` derives from
//! `app/core/src/commonMain/sqldelight` (`Card.sq`, `Deck.sq`, `Preference.sq`) and whose version is one more than its
//! migration files (`migrations/1.sqm` to `3.sqm`): 4. A database is opened as `SQLDelight`'s drivers open it: a new
//! one (`user_version` 0) is made whole and stamped 4; an older one is migrated a version at a time; a newer one is
//! refused, never written down to this version.
//!
//! The preview's file is reached only through [`neue_profile::DataRoot`], and is never named as the Kotlin app's
//! (`kai_master_tool.db`), which the wall would take for the Kotlin app's data.

use neue_profile::{DataRoot, Refusal};
use rusqlite::Connection;

pub mod cards;
pub mod decks;
pub mod schema;

/// The database's name inside the preview's data folder.
pub const FILE: &str = "neue-rs-store.db";

/// Why the database did not open.
#[derive(Debug)]
pub enum OpenError {
    /// The wall refused the file.
    Wall(Refusal),
    /// SQLite would not open, read or change it.
    Sqlite(rusqlite::Error),
    /// The database was written by a newer app: a version above [`schema::VERSION`].
    Newer {
        /// Its version.
        version: i64,
    },
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Wall(refusal) => write!(f, "{refusal}"),
            Self::Sqlite(error) => write!(f, "the database cannot be used: {error}"),
            Self::Newer { version } => write!(
                f,
                "the database is version {version}, written by a newer app than this one, which reads up to {}",
                schema::VERSION
            ),
        }
    }
}

impl std::error::Error for OpenError {}

impl From<rusqlite::Error> for OpenError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// Opens the preview's database in `root`, made or brought up to [`schema::VERSION`].
///
/// # Errors
///
/// The wall refuses the file, SQLite fails, or the database is newer than this app.
pub fn open(root: &DataRoot) -> Result<Connection, OpenError> {
    let path = root.file_path(FILE).map_err(OpenError::Wall)?;
    let mut connection = Connection::open(path)?;
    schema::bring_up(&mut connection)?;
    Ok(connection)
}
