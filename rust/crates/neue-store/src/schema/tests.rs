//! The schema made new and brought up from each shipped version end the same, as `MigrationTest` holds Kotlin's.

use super::*;

/// The schema exactly as version 1 shipped it (`MigrationTest.version1`). History is fixed.
const VERSION_1: &[&str] = &[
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
    alternateIds    TEXT    NOT NULL DEFAULT ''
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
];

fn version_1() -> Connection {
    let connection = Connection::open_in_memory().expect("an in-memory database");
    for statement in VERSION_1 {
        connection.execute(statement, []).expect("version 1's schema");
    }
    connection.pragma_update(None, "user_version", 1).expect("stamped 1");
    connection
}

fn column(connection: &Connection, sql: &str) -> Vec<String> {
    let mut statement = connection.prepare(sql).expect("a query");
    statement.query_map([], |row| row.get::<_, String>(0)).expect("rows").map(|row| row.expect("a row")).collect()
}

fn objects(connection: &Connection) -> Vec<String> {
    column(connection, "SELECT type || ' ' || name FROM sqlite_master ORDER BY type, name")
}

fn columns_of(connection: &Connection, table: &str) -> Vec<String> {
    column(connection, &format!("SELECT name FROM pragma_table_info('{table}') ORDER BY name"))
}

fn tables(connection: &Connection) -> Vec<String> {
    column(connection, "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
}

fn fresh() -> Connection {
    let mut connection = Connection::open_in_memory().expect("an in-memory database");
    bring_up(&mut connection).expect("made");
    connection
}

#[test]
fn the_version_is_four() {
    // A table added with no migration leaves the version where it was, and nothing upgrades (MigrationTest).
    assert_eq!(VERSION, 4);
    assert_eq!(usize::try_from(VERSION - 1).expect("whole"), MIGRATIONS.len(), "one migration per step");
    assert_eq!(version(&fresh()).expect("read"), 4);
}

#[test]
fn every_shipped_version_migrates_to_the_new_schema() {
    let made = fresh();
    for start in 1..VERSION {
        let mut connection = version_1();
        // Version 2 and 3 are version 1 brought up so far, as devices that installed those builds have it.
        migrate(&connection, 1, start).expect("an older migration");
        connection.pragma_update(None, "user_version", start).expect("stamped");
        bring_up(&mut connection).expect("brought up");
        assert_eq!(version(&connection).expect("read"), VERSION, "from {start}");
        assert_eq!(objects(&made), objects(&connection), "from {start}");
        for table in tables(&made) {
            assert_eq!(columns_of(&made, &table), columns_of(&connection, &table), "columns of {table} from {start}");
        }
    }
}

#[test]
fn an_upgraded_install_keeps_its_decks() {
    let mut connection = version_1();
    connection
        .execute(
            "INSERT INTO deckEntity(id, name, main, extra, side, notes, extendedJson, createdAtEpochMs, updatedAtEpochMs)
             VALUES ('d1', 'Kept', '1,2,3', '4', '', 'note', '{\"groups\":[]}', 10, 20)",
            [],
        )
        .expect("a deck");
    bring_up(&mut connection).expect("brought up");
    let kept: (String, String, String) = connection
        .query_row("SELECT name, main, extendedJson FROM deckEntity WHERE id = 'd1'", [], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .expect("the deck");
    assert_eq!(kept, ("Kept".to_string(), "1,2,3".to_string(), "{\"groups\":[]}".to_string()));
    connection
        .execute("INSERT INTO preferenceEntity(prefKey, prefValue) VALUES ('neue.ui', '{}')", [])
        .expect("a pref");
}

#[test]
fn a_newer_database_is_refused_and_left_as_it_is() {
    let mut connection = fresh();
    connection.pragma_update(None, "user_version", 5).expect("stamped 5");
    assert!(matches!(bring_up(&mut connection), Err(OpenError::Newer { version: 5 })));
    assert_eq!(version(&connection).expect("read"), 5, "never written down");
}

#[test]
fn a_current_database_is_not_touched() {
    let mut connection = fresh();
    connection.execute("INSERT INTO preferenceEntity(prefKey, prefValue) VALUES ('k', 'v')", []).expect("a pref");
    bring_up(&mut connection).expect("opened again");
    assert_eq!(column(&connection, "SELECT prefValue FROM preferenceEntity"), ["v"]);
}

#[test]
fn the_preview_opens_its_own_file_behind_the_wall() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let root = neue_profile::DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let connection = crate::open(&root).expect("made");
    assert_eq!(version(&connection).expect("read"), VERSION);
    drop(connection);
    let again = crate::open(&root).expect("opened again");
    assert_eq!(objects(&again), objects(&fresh()));
}

#[test]
fn a_file_at_version_0_holding_tables_is_not_made_over() {
    let mut connection = version_1();
    connection.pragma_update(None, "user_version", 0).expect("stamped 0");
    let before = objects(&connection);
    assert!(matches!(bring_up(&mut connection), Err(OpenError::Sqlite(_))));
    assert_eq!(objects(&connection), before, "nothing made over it");
    assert_eq!(version(&connection).expect("read"), 0);
}

/// A database file in a scratch folder, at version 1 with one deck, as an older Kotlin build left it.
fn version_1_file(dir: &std::path::Path) -> std::path::PathBuf {
    let path = dir.join("kotlin-made.db");
    let file = Connection::open(&path).expect("a file");
    for statement in VERSION_1 {
        file.execute(statement, []).expect("version 1's schema");
    }
    file.execute(
        "INSERT INTO deckEntity(id, name, main, createdAtEpochMs, updatedAtEpochMs) VALUES ('d1', 'Kept', '1,2', 10, 20)",
        [],
    )
    .expect("a deck");
    file.pragma_update(None, "user_version", 1).expect("stamped 1");
    path
}

#[test]
fn a_file_written_elsewhere_is_read_and_never_written() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = version_1_file(dir.path());
    let bytes = std::fs::read(&path).expect("the file");
    let copy = crate::read_copy(&path).expect("read");
    assert_eq!(version(&copy).expect("read"), VERSION, "the copy is migrated");
    assert_eq!(objects(&copy), objects(&fresh()));
    assert_eq!(column(&copy, "SELECT name FROM deckEntity"), ["Kept"]);
    copy.execute("INSERT INTO preferenceEntity(prefKey, prefValue) VALUES ('k', 'v')", []).expect("the copy changes");
    drop(copy);
    assert_eq!(std::fs::read(&path).expect("the file"), bytes, "not a byte of the file changed");
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .expect("the folder")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["kotlin-made.db"], "no journal or other file left beside it");
}

#[test]
fn a_newer_file_is_refused_before_it_is_read() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = version_1_file(dir.path());
    Connection::open(&path).expect("the file").pragma_update(None, "user_version", 5).expect("stamped 5");
    let bytes = std::fs::read(&path).expect("the file");
    assert!(matches!(crate::read_copy(&path), Err(OpenError::Newer { version: 5 })));
    assert_eq!(std::fs::read(&path).expect("the file"), bytes);
}

#[test]
fn a_missing_file_is_not_made() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("none.db");
    assert!(matches!(crate::read_copy(&path), Err(OpenError::Sqlite(_))));
    assert!(!path.exists(), "read-only never makes the file");
}

#[test]
fn a_file_with_a_journal_beside_it_is_not_read() {
    for journal in ["-journal", "-wal"] {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let path = version_1_file(dir.path());
        let beside = dir.path().join(format!("kotlin-made.db{journal}"));
        std::fs::write(&beside, b"a write cut off").expect("a journal");
        assert!(matches!(crate::read_copy(&path), Err(OpenError::Unsettled { .. })), "{journal}");
        assert_eq!(std::fs::read(&beside).expect("the journal"), b"a write cut off", "left as it was");
    }
}
