//! The saved decks by name alone, for a list that shows no cards (`docs/improve/your-decks.md`). Not Kotlin's, which reads every
//! deck whole for any list of them.

use rusqlite::Connection;

/// Every saved deck's id, name and when it was last saved, the last saved first, as [`crate::decks::all`] has them.
///
/// # Errors
///
/// SQLite fails.
pub fn lately(connection: &Connection) -> rusqlite::Result<Vec<(String, String, i64)>> {
    let mut statement =
        connection.prepare("SELECT id, name, updatedAtEpochMs FROM deckEntity ORDER BY updatedAtEpochMs DESC")?;
    statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?.collect()
}
