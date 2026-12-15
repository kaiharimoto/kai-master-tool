//! The schema, as `SQLDelight` makes it new and as its migrations bring an older one up to it.
//!
//! The statements are the `.sq` and `.sqm` files' own, in their order, with their comments left out. A migration file
//! once shipped is never changed or renumbered (`CLAUDE.md`, "Release Contract"): devices are stamped with the version
//! it reached.

use rusqlite::Connection;

use crate::OpenError;

/// `MasterToolDatabase.Schema.version`: one more than the number of migration files.
pub const VERSION: i64 = 4;

/// The statements that make the schema new, as `Card.sq`, `Deck.sq` and `Preference.sq` declare it.
pub const CREATE: &[&str] = &[
    "CREATE TABLE cardEntity (
    id              INTEGER NOT NULL PRIMARY KEY,
    name            TEXT    NOT NULL,
    type            TEXT    NOT NULL,
    frameType       TEXT    NOT NULL,
    description     TEXT    NOT NULL DEFAULT '',
    race            TEXT,
    attribute       TEXT    NOT NULL DEFAULT 'UNKNOWN',
    atk             INTEGER,
    def             INTEGER,
    level           INTEGER,
    linkValue       INTEGER,
    linkMarkers     TEXT    NOT NULL DEFAULT '',
    pendulumScale   INTEGER,
    archetype       TEXT,
    imageUrl        TEXT,
    imageUrlSmall   TEXT,
    tcgBanStatus    TEXT    NOT NULL DEFAULT 'UNLIMITED',
    ocgBanStatus    TEXT    NOT NULL DEFAULT 'UNLIMITED',
    alternateIds    TEXT    NOT NULL DEFAULT '',
    konamiId        INTEGER,
    tcgDate         TEXT,
    ocgDate         TEXT,
    formats         TEXT    NOT NULL DEFAULT '',
    genesysPoints   INTEGER
)",
    "CREATE INDEX cardEntity_name ON cardEntity(name)",
    "CREATE INDEX cardEntity_archetype ON cardEntity(archetype)",
    "CREATE TABLE cardSyncState (
    id              INTEGER NOT NULL PRIMARY KEY,
    lastSyncEpochMs INTEGER NOT NULL,
    cardCount       INTEGER NOT NULL
)",
    "CREATE TABLE deckEntity (
    id                TEXT    NOT NULL PRIMARY KEY,
    name              TEXT    NOT NULL,
    main              TEXT    NOT NULL DEFAULT '',
    extra             TEXT    NOT NULL DEFAULT '',
    side              TEXT    NOT NULL DEFAULT '',
    notes             TEXT    NOT NULL DEFAULT '',
    extendedJson      TEXT,
    createdAtEpochMs  INTEGER NOT NULL,
    updatedAtEpochMs  INTEGER NOT NULL
)",
    "CREATE INDEX deckEntity_updatedAt ON deckEntity(updatedAtEpochMs)",
    "CREATE TABLE preferenceEntity (
    prefKey   TEXT NOT NULL PRIMARY KEY,
    prefValue TEXT NOT NULL
)",
];

/// Each migration's statements: `migrations/1.sqm` takes version 1 to 2, and so on.
pub const MIGRATIONS: &[&[&str]] = &[
    // 1 -> 2: app-level preferences.
    &["CREATE TABLE preferenceEntity (
    prefKey   TEXT NOT NULL PRIMARY KEY,
    prefValue TEXT NOT NULL
)"],
    // 2 -> 3: nothing. It moves the version past the 3 that v1.1.0's devices were stamped with.
    &["DROP TABLE IF EXISTS schemaVersionSyncNoOp"],
    // 3 -> 4 (1.1.0, Phase B): each card's release data.
    &[
        "ALTER TABLE cardEntity ADD COLUMN konamiId INTEGER",
        "ALTER TABLE cardEntity ADD COLUMN tcgDate TEXT",
        "ALTER TABLE cardEntity ADD COLUMN ocgDate TEXT",
        "ALTER TABLE cardEntity ADD COLUMN formats TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE cardEntity ADD COLUMN genesysPoints INTEGER",
    ],
];

/// The database's `user_version`.
///
/// # Errors
///
/// SQLite fails.
pub fn version(connection: &Connection) -> rusqlite::Result<i64> {
    connection.query_row("PRAGMA user_version", [], |row| row.get(0))
}

/// Makes a new database whole, or migrates an older one, in one transaction, and stamps it [`VERSION`].
///
/// # Errors
///
/// SQLite fails, or the database is newer than [`VERSION`], which is left as it is.
pub fn bring_up(connection: &mut Connection) -> Result<(), OpenError> {
    let found = version(connection)?;
    if found > VERSION {
        return Err(OpenError::Newer { version: found });
    }
    if found == VERSION {
        return Ok(());
    }
    let transaction = connection.transaction()?;
    if found == 0 {
        for statement in CREATE {
            transaction.execute(statement, [])?;
        }
    } else {
        let from = usize::try_from(found - 1).map_err(|_| OpenError::Newer { version: found })?;
        for statements in MIGRATIONS.iter().skip(from) {
            for statement in *statements {
                transaction.execute(statement, [])?;
            }
        }
    }
    transaction.pragma_update(None, "user_version", VERSION)?;
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests;
