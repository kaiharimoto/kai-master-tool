//! Made-up homes: a data folder holding every shape an older build wrote, whole, damaged, half copied and from a newer build
//! (`docs/rust/R8.md`, step 3). The shapes are `OldDataTest`'s own, read out of the Kotlin test as it stands: each document it
//! hands one of Kotlin's codecs is put where the app keeps that codec's files (`old_data`). A shape added there is in these homes
//! at once, and `old_shapes.rs` holds that each of its tests is read here at all.

mod old_data;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use neue_core::json;
use neue_core::model::deck::Deck;
use neue_profile::DataRoot;
use neue_store::OpenError;
use neue_store::adopt::{self, Stops};
use neue_store::files::{self, Reading};
use neue_store::start::{self, Began};
use neue_store::watch::Watch;
use neue_store::{check, decks, prefs, schema};
use old_data::Shape;
use rusqlite::Connection;

/// The shapes that are files of their own.
fn shapes() -> Vec<Shape> {
    old_data::shapes().into_iter().filter(|shape| shape.part.is_none()).collect()
}

/// Whether `shape` is a log, a document a line.
fn a_log(shape: &Shape) -> bool {
    Path::new(&shape.path).extension().is_some_and(|end| end == "jsonl")
}

fn is_json(shape: &Shape) -> bool {
    let documents: Vec<&str> = if a_log(shape) {
        shape.text.lines().filter(|line| !line.trim_ascii().is_empty()).collect()
    } else {
        vec![shape.text.as_str()]
    };
    documents.iter().all(|text| json::parse_strict(text).is_ok())
}

#[test]
fn every_shape_an_older_build_wrote_reads_and_what_it_held_comes_back() {
    let shapes = shapes();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    for shape in &shapes {
        let reading = files::read(&shape.path, &shape.text);
        let kind = shape.path.replace(|c: char| c.is_ascii_digit(), "");
        *kinds.entry(kind).or_default() += 1;
        let read = !matches!(reading, Reading::Unread | Reading::Unknown);
        if read == (shape.refused || !is_json(shape)) {
            wrong.push(format!("{} ({}): {reading:?}\n{}", shape.test, shape.path, shape.text));
        }
    }
    println!("{} shapes: {kinds:?}", shapes.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    // The test they are read from may be written another way one day: then this says so, and does not pass on nothing.
    assert!(shapes.len() >= 55 && kinds.len() >= 25, "{} shapes of {} kinds", shapes.len(), kinds.len());
}

#[test]
fn a_file_of_a_kind_is_written_again_by_the_reader_of_that_kind() {
    let taps = r#"{"id":"d-1","at":1,"target":"crew:c/1","kind":"good"}"#;
    assert_eq!(files::again("ai/feedback.jsonl", taps).as_deref().map(json::parse), Some(json::parse(taps)));
    assert_eq!(files::again("duel/replays/*.json", "{"), None, "one that does not read");
    assert_eq!(files::again("ai/feedback.jsonl.old", taps), None, "no such kind");
}

/// What a disk leaves of a file: cut short, emptied, filled with nothing after a power cut, or with a letter changed.
fn damaged(text: &str) -> Vec<(&'static str, Vec<u8>)> {
    let bytes = text.trim_ascii().as_bytes();
    let mut first = bytes.to_vec();
    first[0] = b'#';
    vec![
        ("cut in half", bytes[..bytes.len() / 2].to_vec()),
        ("short by its last letter", bytes[..bytes.len() - 1].to_vec()),
        ("empty", Vec::new()),
        ("filled with nothing", vec![0; bytes.len()]),
        ("its first letter changed", first),
        ("half of it nothing", [&bytes[..bytes.len() / 2], &vec![0; bytes.len() / 2][..]].concat()),
    ]
}

#[test]
fn a_damaged_file_is_never_taken_for_one_that_was_read() {
    for shape in shapes().iter().filter(|shape| !shape.refused && is_json(shape)) {
        for (how, bytes) in damaged(&shape.text) {
            // A log with no lines yet is a log.
            if bytes.is_empty() && a_log(shape) {
                continue;
            }
            let text = String::from_utf8_lossy(&bytes);
            let reading = files::read(&shape.path, &text);
            assert_eq!(reading, Reading::Unread, "{} ({}), {how}", shape.test, shape.path);
        }
    }
}

/// A home at `folder`, as the Kotlin app at schema `version` left it: its database with a deck and its settings, each shape in
/// its place, and what the preview does not read beside them.
fn home(folder: &Path, version: i64) -> PathBuf {
    let database = folder.join(check::DATABASE);
    let connection = Connection::open(&database).expect("a database");
    let first = "CREATE TABLE deckEntity (id TEXT NOT NULL PRIMARY KEY, name TEXT NOT NULL, main TEXT NOT NULL DEFAULT '', \
                 extra TEXT NOT NULL DEFAULT '', side TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '', \
                 extendedJson TEXT, createdAtEpochMs INTEGER NOT NULL, updatedAtEpochMs INTEGER NOT NULL);
                 CREATE TABLE cardSyncState (id INTEGER NOT NULL PRIMARY KEY, lastSyncEpochMs INTEGER NOT NULL, \
                 cardCount INTEGER NOT NULL);
                 CREATE TABLE cardEntity (id INTEGER NOT NULL PRIMARY KEY, name TEXT NOT NULL, type TEXT NOT NULL, \
                 frameType TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', race TEXT, \
                 attribute TEXT NOT NULL DEFAULT 'UNKNOWN', atk INTEGER, def INTEGER, level INTEGER, linkValue INTEGER, \
                 linkMarkers TEXT NOT NULL DEFAULT '', pendulumScale INTEGER, archetype TEXT, imageUrl TEXT, \
                 imageUrlSmall TEXT, tcgBanStatus TEXT NOT NULL DEFAULT 'UNLIMITED', \
                 ocgBanStatus TEXT NOT NULL DEFAULT 'UNLIMITED', alternateIds TEXT NOT NULL DEFAULT '');";
    connection.execute_batch(first).expect("version 1");
    schema::migrate(&connection, 1, version).expect("brought up");
    connection.pragma_update(None, "user_version", version).expect("stamped");
    connection
        .execute(
            "INSERT INTO deckEntity VALUES ('d1', 'Made up', '900000001,900000001,900000002', '900000003', '', 'notes', \
             '{\"groups\":[],\"kept\":{\"by\":1}}', 5, 6)",
            [],
        )
        .expect("a deck");
    if version >= 2 {
        prefs::upsert(&connection, "neue.ui", r#"{"theme":"INK","scale":1.25}"#).expect("settings");
        prefs::upsert(&connection, "neue.prep", r#"{"games":[]}"#).expect("prep");
    }
    drop(connection);
    for shape in shapes().iter().filter(|shape| !shape.refused && is_json(shape)) {
        put(folder, &shape.path, shape.text.as_bytes());
    }
    put(folder, "secrets/credentials.json", b"made-up key");
    put(folder, "ai/MEMORY.md", b"- made up\n");
    put(folder, "neue.lock", b"");
    put(folder, "card-art/1.jpg", b"no picture");
    database
}

fn put(folder: &Path, path: &str, bytes: &[u8]) {
    let file = folder.join(path);
    fs::create_dir_all(file.parent().expect("a folder")).expect("made");
    fs::write(file, bytes).expect("written");
}

/// Every file under `folder` with its bytes.
fn everything(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut left = vec![folder.to_path_buf()];
    while let Some(at) = left.pop() {
        for entry in fs::read_dir(&at).expect("listed").flatten() {
            if entry.path().is_dir() {
                left.push(entry.path());
            } else {
                match fs::read(entry.path()) {
                    Ok(bytes) => drop(out.insert(entry.path(), bytes)),
                    // Windows shows nobody the memory SQLite shares beside an open log, nor a file held as a lock. SQLite makes
                    // the first anew where it is not there, and the second holds nothing.
                    Err(why) if cfg!(windows) && why.raw_os_error() == Some(33) => {
                        let name = entry.path().to_string_lossy().into_owned();
                        assert!(name.ends_with("-shm") || name.ends_with("neue.lock"), "{name}: {why}");
                        if name.ends_with("neue.lock") {
                            assert_eq!(fs::metadata(entry.path()).expect("there").len(), 0, "a lock holds nothing");
                            out.insert(entry.path(), Vec::new());
                        }
                    }
                    Err(why) => panic!("{}: {why}", entry.path().display()),
                }
            }
        }
    }
    out
}

#[test]
fn a_home_of_every_schema_is_read_with_nothing_lost_and_not_a_byte_changed() {
    for version in 1..=schema::VERSION {
        let dir = tempfile::tempdir().expect("a scratch folder");
        home(dir.path(), version);
        let before = everything(dir.path());
        let report = check::check_copy(dir.path()).unwrap_or_else(|why| panic!("version {version}: {why:?}"));
        assert_eq!(report.lost, Vec::<String>::new(), "version {version}");
        assert_eq!(everything(dir.path()), before, "version {version}: the copy is as it was");
        assert!(report.unread.iter().any(|line| line == "secrets: not listed"));
        let said = [report.lines, report.moved, report.unread].concat().join("\n");
        assert!(!said.contains("made-up key") && !said.contains("Made up"), "no value: {said}");
    }
}

#[test]
fn a_damaged_file_in_a_home_is_said_and_the_rest_is_read() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    home(dir.path(), schema::VERSION);
    put(dir.path(), "duel/replays/broken.json", b"{\"header\":{");
    put(dir.path(), "ai/predictions.json", b"\0\0\0\0");
    let read = files::read_all(dir.path(), &["duel"]);
    assert!(read.kinds.contains_key("ai/predictions.json"), "{:?}", read.kinds.keys());
    assert!(!read.kinds.contains_key("duel/replays/*.json"), "a folder passed over is not read");
    assert!(read.kinds.keys().all(|kind| files::kinds().any(|known| known == *kind)));
    let report = check::check_copy(dir.path()).expect("run");
    assert_eq!(report.lost.len(), 2, "{:?}", report.lost);
    assert_eq!(report.lost[0], "ai/predictions.json: 1 of 1 do not read");
    assert!(report.lost[1].starts_with("duel/replays/*.json: 1 of "), "{:?}", report.lost);
}

#[test]
fn a_home_from_a_newer_app_or_half_copied_is_refused_and_left_as_it_was() {
    let refused = |change: &dyn Fn(&Path)| {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let database = home(dir.path(), schema::VERSION);
        change(&database);
        let before = everything(dir.path());
        let why = check::verdict(dir.path()).expect_err("refused").join("\n");
        assert_eq!(everything(dir.path()), before, "{why}");
        why
    };
    let newer = refused(&|database| {
        let connection = Connection::open(database).expect("opened");
        connection.pragma_update(None, "user_version", schema::VERSION + 1).expect("stamped");
    });
    assert!(newer.contains("written by a newer app"), "{newer}");
    let journal = refused(&|database| fs::write(format!("{}-journal", database.display()), b"x").expect("written"));
    assert!(journal.contains("lies beside the database"), "{journal}");
    // Cut where a copy stopped, emptied, and written over.
    for keep in [0.6, 0.1] {
        let cut = refused(&|database| {
            let bytes = fs::read(database).expect("read");
            fs::write(database, &bytes[..(bytes.len() as f64 * keep) as usize]).expect("written");
        });
        assert!(cut.contains("did not run") || cut.contains("lost"), "{cut}");
    }
    let nothing = refused(&|database| fs::write(database, [0; 8192]).expect("written"));
    assert!(nothing.contains("did not run"), "{nothing}");
}

/// The database alone, open in the Kotlin app as the copy is made: a write under way has its journal beside it.
#[test]
fn a_home_with_a_write_under_way_is_refused() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let database = home(dir.path(), schema::VERSION);
    let app = Connection::open(&database).expect("opened");
    app.execute_batch("BEGIN IMMEDIATE; UPDATE deckEntity SET name = 'Half'").expect("a write begun");
    assert!(check::check_copy(dir.path()).is_err(), "a write under way");
    app.execute_batch("ROLLBACK").expect("put back");
    drop(app);
    let report = check::check_copy(dir.path()).expect("settled");
    assert!(report.lost.is_empty());
    assert_eq!(decks::all(&neue_store::read_copy(&database).expect("read")).expect("decks")[0].entry.name, "Made up");
}

const NOW: Duration = Duration::ZERO;

/// The deck's name in a database.
fn name_in(held: &check::Snapshot) -> &str {
    &held.decks[0].entry.name
}

#[test]
fn the_first_start_keeps_the_data_as_it_was_and_the_next_keeps_that() {
    for version in 1..=schema::VERSION {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let database = home(dir.path(), version);
        let before = everything(dir.path());
        let kept = adopt::keep(dir.path(), "1.3.0", NOW).unwrap_or_else(|why| panic!("version {version}: {why:?}"));
        assert!(kept.copy.place.starts_with(adopt::KEPT), "{}", kept.copy.place);
        assert_eq!((kept.copy.version, name_in(&kept.copy.held)), (version, "Made up"));
        let copy = dir.path().join(&kept.copy.place).join(check::DATABASE);
        assert_eq!(fs::read(&copy).expect("kept"), before[&database], "byte for byte");
        drop(kept);
        let mut after = everything(dir.path());
        after.retain(|path, _| !path.starts_with(dir.path().join("backups")));
        assert_eq!(after, before, "nothing else changed");

        // Started again with nothing changed, it is the same copy.
        let again = adopt::keep(dir.path(), "1.3.0", NOW).expect("kept").copy.place;
        assert_eq!(again, format!("{}1.3.0", adopt::KEPT));

        // The app before this one is used again, then this one: that is kept too, and the first stays as it was.
        let app = Connection::open(&database).expect("opened");
        app.execute("UPDATE deckEntity SET name = 'Later'", []).expect("changed");
        drop(app);
        for _ in 0..2 {
            let later = adopt::keep(dir.path(), "1.3.0", NOW).expect("kept");
            assert_eq!(
                (later.copy.place.clone(), name_in(&later.copy.held)),
                (format!("{}1.3.0-2", adopt::KEPT), "Later")
            );
        }
        assert_eq!(fs::read(&copy).expect("kept"), before[&database], "the first as it was");
        assert_eq!(fs::read_dir(dir.path().join("backups")).expect("kept").count(), 2);
        assert_eq!(name_in(&adopt::keep(dir.path(), "1.3.1", NOW).expect("kept").copy.held), "Later");
    }
}

#[test]
fn a_deck_whose_payload_does_not_read_is_named() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let library = Connection::open(home(dir.path(), schema::VERSION)).expect("opened");
    assert_eq!(neue_store::decks::unread(&library).expect("read"), []);
    for (text, names) in [("{}", 0), (" ", 0), ("[]", 1), ("{\"groups\":", 1)] {
        library.execute("UPDATE deckEntity SET extendedJson = ?", [text]).expect("written");
        let named = neue_store::decks::unread(&library).expect("read");
        assert_eq!(named.len(), names, "{text}");
        assert!(named.iter().all(|of| (of.name.as_str(), of.text.as_str()) == ("Made up", text)), "{named:?}");
        // Nor is it written over: the text is still there for whoever can read it.
        let id: String = library.query_row("SELECT id FROM deckEntity", [], |row| row.get(0)).expect("a deck");
        let saved = neue_store::decks::save(&library, &id, "Later", &Deck::default(), None, "", 9);
        assert_eq!(saved.is_err(), names == 1, "{text}: {saved:?}");
        let there: Option<String> =
            library.query_row("SELECT extendedJson FROM deckEntity", [], |row| row.get(0)).expect("it");
        assert_eq!(there.as_deref(), (names == 1).then_some(text));
        library.execute("UPDATE deckEntity SET name = 'Made up'", []).expect("written");
        // Kept elsewhere, it is let go of, and only the text that was kept.
        for of in named {
            let other = neue_store::decks::Unread { text: "another".into(), ..of.clone() };
            neue_store::decks::let_go(&library, &other).expect("written");
            assert_eq!(neue_store::decks::unread(&library).expect("read"), std::slice::from_ref(&of));
            neue_store::decks::let_go(&library, &of).expect("written");
            assert_eq!(neue_store::decks::unread(&library).expect("read"), []);
        }
    }
}

/// A home whose app was ended in a write, as a crash or Android ends it: `begin` leaves the write as far as it goes, and the
/// files are taken as they then stand on the disk.
fn cut_off(begin: &str) -> tempfile::TempDir {
    let (first, second) = (tempfile::tempdir().expect("a folder"), tempfile::tempdir().expect("a folder"));
    let database = home(first.path(), schema::VERSION);
    let app = Connection::open(&database).expect("opened");
    let many = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 400) \
                INSERT INTO preferenceEntity SELECT 'made-up-' || i, hex(zeroblob(400)) FROM n;";
    app.execute_batch(many).expect("rows");
    app.execute_batch(begin).expect("a write");
    for (path, bytes) in everything(first.path()) {
        put(
            second.path(),
            &path.strip_prefix(first.path()).expect("inside").to_string_lossy().replace('\\', "/"),
            &bytes,
        );
    }
    second
}

#[test]
fn a_write_that_was_cut_off_is_settled_on_the_copy_and_never_on_the_original() {
    // A write the app had not finished, some of it in the file already: put back.
    let undone = cut_off(
        "PRAGMA cache_size = 2; BEGIN; UPDATE deckEntity SET name = 'Half'; \
         UPDATE preferenceEntity SET prefValue = 'half' WHERE prefKey LIKE 'made-up-%';",
    );
    // One it had finished, still only in the log beside the file, as Android keeps it.
    let done = cut_off("PRAGMA journal_mode = WAL; UPDATE deckEntity SET name = 'Done';");
    for (dir, beside, name) in [(&undone, "-journal", "Made up"), (&done, "-wal", "Done")] {
        let journal = dir.path().join(format!("{}{beside}", check::DATABASE));
        assert!(fs::metadata(&journal).is_ok_and(|meta| meta.len() > 0), "{beside}");
        let before = everything(dir.path());
        let kept = adopt::keep(dir.path(), "1.3.0", NOW).expect("kept");
        assert_eq!(name_in(&kept.copy.held), name, "{beside}");
        assert!(!kept.copy.held.prefs.iter().any(|(_, value)| value == "half"), "{beside}");
        let after = everything(dir.path());
        assert!(
            before.iter().all(|(path, bytes)| after.get(path) == Some(bytes)),
            "{beside}: the original is as it was"
        );
    }
}

#[test]
fn data_that_cannot_be_kept_is_left_as_it_was_and_why_is_said() {
    let refused = |change: &dyn Fn(&Path)| {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let database = home(dir.path(), schema::VERSION);
        change(&database);
        let before = everything(dir.path());
        let why = adopt::keep(dir.path(), "1.3.0", NOW).expect_err("refused");
        assert_eq!(everything(dir.path()), before, "{why:?}");
        why
    };
    let newer = refused(&|database| {
        let connection = Connection::open(database).expect("opened");
        connection.pragma_update(None, "user_version", 5).expect("stamped");
    });
    assert_eq!(newer, Stops::Newer(5));
    let cut = refused(&|database| {
        let bytes = fs::read(database).expect("read");
        fs::write(database, &bytes[..bytes.len() * 6 / 10]).expect("written");
    });
    assert!(matches!(cut, Stops::Damaged(_)), "{cut:?}");
    let nothing = refused(&|database| fs::write(database, [0; 8192]).expect("written"));
    assert!(matches!(nothing, Stops::Damaged(_)), "{nothing:?}");
    let emptied = refused(&|database| fs::write(database, b"").expect("written"));
    assert!(matches!(emptied, Stops::Damaged(_)), "{emptied:?}");
    let scribbled = refused(&|database| {
        let mut bytes = fs::read(database).expect("read");
        let page = bytes.len() / 2 / 4096 * 4096;
        bytes[page..page + 4096].fill(0xA5);
        fs::write(database, bytes).expect("written");
    });
    assert!(matches!(scribbled, Stops::Damaged(_)), "{scribbled:?}");
    let gone = refused(&|database| fs::remove_file(database).expect("removed"));
    assert_eq!(gone, Stops::Nothing);
}

/// Not a test of its own: a process the next one starts with the largest file it may write made small, as a full disk is.
#[test]
#[ignore = "the_disk_is_full runs it as a process of its own"]
fn on_a_full_disk() {
    let folder = PathBuf::from(std::env::var("NEUE_FULL_HOME").expect("run by a test"));
    if cfg!(target_os = "macos") {
        // A Mac's own disk keeps one file twice in the room of one, so a copy is made though there is no room for another: whole,
        // and read back as any is.
        let kept = adopt::keep(&folder, "1.3.0", NOW).expect("it needs no room");
        assert_eq!(name_in(&kept.copy.held), "Made up");
    } else {
        let why = adopt::keep(&folder, "1.3.0", NOW).expect_err("no room");
        assert!(matches!(why, Stops::NoRoom(bytes) if bytes > 8_192), "{why:?}");
        let backups = folder.join("backups");
        assert!(!backups.exists() || fs::read_dir(backups).expect("listed").next().is_none());
    }

    // A save of the preview's own: the file that was there stays whole.
    let own = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_at(&own.path().join("own")).expect("a folder of its own");
    root.write("kept.json", b"whole").expect("a small file");
    assert!(root.write("kept.json", &vec![b'x'; 65_536]).is_err(), "no room");
    assert_eq!(root.read("kept.json").expect("read"), b"whole");
    assert_eq!(everything(own.path()).len(), 2, "its marker and the file, and nothing half written");
}

#[cfg(unix)]
#[test]
fn the_disk_is_full() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    home(dir.path(), schema::VERSION);
    let before = everything(dir.path());
    // The signal that ends a process past its limit is passed by, so a write answers with an error, as on a full disk.
    let limited = "trap '' XFSZ; ulimit -f 16; exec \"$0\" --exact on_a_full_disk --ignored";
    let run = std::process::Command::new("sh")
        .args(["-c", limited])
        .arg(std::env::current_exe().expect("this program"))
        .env("NEUE_FULL_HOME", dir.path())
        .output()
        .expect("run");
    assert!(run.status.success(), "{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    let after = everything(dir.path());
    assert!(before.iter().all(|(path, bytes)| after.get(path) == Some(bytes)), "the data is as it was");
}

/// Not a test of its own: a process the next one starts where every file still fits and SQLite finds no room for the log's index.
#[test]
#[ignore = "a_disk_too_full_for_sqlite_says_the_room_that_is_needed runs it as a process of its own"]
fn on_a_disk_too_full_for_sqlite() {
    let folder = PathBuf::from(std::env::var("NEUE_FULL_HOME").expect("run by a test"));
    let library = fs::metadata(folder.join(check::DATABASE)).expect("there").len();
    // The library is asked after before the copy is made. What it finds is left to that, which knows the size.
    let root = DataRoot::open_taken_at(&folder).expect("a folder taken over");
    start::opens(&root).expect("the first start says it");
    let why = neue_store::open(&root).expect_err("no room").to_string();
    assert!(why.contains(neue_store::ROOM_ON) && !why.contains("I/O"), "{why}");
    let made = adopt::keep(&folder, "1.3.1", NOW).expect_err("no room");
    assert!(matches!(made, Stops::NoRoom(bytes) if bytes >= 2 * library), "{made:?}");
    let back = adopt::put_back(&folder, "backups/before-1.3.0", NOW).expect_err("no room");
    assert!(matches!(back, Stops::NoRoom(bytes) if bytes >= library), "{back:?}");
}

/// Of a disk that is full as SQLite settles or reads the copy, SQLite says no size: the way there and the way back both say it.
#[cfg(target_os = "linux")]
#[test]
fn a_disk_too_full_for_sqlite_says_the_room_that_is_needed() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    home(dir.path(), schema::VERSION);
    // Small enough to be written where the log's index, 32 KB, is not.
    let library = Connection::open(dir.path().join(check::DATABASE)).expect("opened");
    library
        .execute_batch("PRAGMA journal_mode = DELETE; PRAGMA page_size = 512; VACUUM; PRAGMA journal_mode = WAL;")
        .expect("small");
    drop(library);
    assert!(fs::metadata(dir.path().join(check::DATABASE)).expect("there").len() < 30_000);
    adopt::keep(dir.path(), "1.3.0", NOW).expect("kept");
    let before = everything(dir.path());
    let run = std::process::Command::new("sh")
        .args(["-c", "trap '' XFSZ; ulimit -f 60; exec \"$0\" --exact on_a_disk_too_full_for_sqlite --ignored"])
        .arg(std::env::current_exe().expect("this program"))
        .env("NEUE_FULL_HOME", dir.path())
        .output()
        .expect("run");
    let said = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success() && said.contains("1 passed"), "{said}{}", String::from_utf8_lossy(&run.stderr));
    // SQLite's own beside a library, nothing but zeros, go at the next reading.
    let left = everything(dir.path());
    let more: Vec<_> = left.iter().filter(|(path, _)| !before.contains_key(*path)).collect();
    assert!(before.iter().all(|(path, bytes)| left.get(path) == Some(bytes)), "nothing was changed");
    let beside = |path: &Path| ["-wal", "-shm"].iter().any(|own| path.ends_with(format!("{}{own}", check::DATABASE)));
    let names: Vec<_> = more.iter().map(|(path, _)| path).collect();
    assert!(more.iter().all(|(path, bytes)| beside(path) && bytes.iter().all(|byte| *byte == 0)), "left: {names:?}");
    // With room again it is kept as ever.
    adopt::keep(dir.path(), "1.3.1", NOW).expect("there is room");
}

/// Why a library did not open, as the person reads it: what they can do about it, or the library's own words.
#[test]
fn a_library_that_does_not_open_says_why_and_what_to_do() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let path = home(dir.path(), schema::VERSION);
    let library = Connection::open(&path).expect("opened");
    library.pragma_update(None, "user_version", schema::VERSION + 1).expect("a newer app's");
    drop(library);
    let root = DataRoot::open_taken_at(dir.path()).expect("a folder taken over");
    let newer = start::opens(&root).expect_err("a newer app wrote it");
    let first = "Your library could not be opened, and nothing was changed. ";
    assert_eq!(start::not_opened(&newer), format!("{first}{}", Stops::Newer(schema::VERSION + 1)));

    let held = neue_store::OpenError::Sqlite(rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(5), None));
    assert!(start::busy(&held));
    let close = "Another program has it open. Close that program, then open Neue again.";
    assert_eq!(start::not_opened(&held), format!("{first}{close}"));

    let other = neue_store::OpenError::Unsettled { journal: "made-up-journal".to_string() };
    assert_eq!(start::not_opened(&other), format!("{first}It says: {other}."));
}

/// Where not even a new file can be made, SQLite says of a whole library that it cannot open it. What stops the log's index here is
/// a folder in its place.
#[test]
fn a_library_whose_logs_index_cannot_be_made_is_left_to_what_comes_next() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    home(dir.path(), schema::VERSION);
    let path = dir.path().join(check::DATABASE);
    let library = Connection::open(&path).expect("opened");
    library.execute_batch("PRAGMA journal_mode = WAL;").expect("a log");
    drop(library);
    fs::create_dir(dir.path().join(format!("{}-shm", check::DATABASE))).expect("in its way");
    let root = DataRoot::open_taken_at(dir.path()).expect("a folder taken over");
    start::opens(&root).expect("the library itself is whole");
    assert!(!neue_store::damaged(&root), "and is not set aside");
    fs::remove_file(&path).expect("gone");
    fs::create_dir(&path).expect("what is no file");
    start::opens(&root).expect_err("no library to open");
}

/// Not a test of its own: a process the next one starts with a made-up home of the person's, and so with the Kotlin app's folder
/// in it.
#[test]
#[ignore = "the_kotlin_app_s_own_folder_is_not_opened runs it as a process of its own"]
fn at_the_kotlin_app_s_folder() {
    let folder = PathBuf::from(std::env::var("NEUE_KOTLINS_HOME").expect("run by a test"));
    assert_eq!(adopt::keep(&folder, "1.3.0", NOW).expect_err("shut"), Stops::NotYet);
}

/// The door is shut until the switch: where the folder is the Kotlin app's by its place, not even its lock is taken.
#[cfg(target_os = "linux")]
#[test]
fn the_kotlin_app_s_own_folder_is_not_opened() {
    let person = tempfile::tempdir().expect("a made-up home");
    let folder = person.path().join(".local/share/neue-master-tool");
    fs::create_dir_all(&folder).expect("made");
    home(&folder, schema::VERSION);
    let before = everything(person.path());
    let run = std::process::Command::new(std::env::current_exe().expect("this program"))
        .args(["--exact", "at_the_kotlin_app_s_folder", "--ignored"])
        .env("HOME", person.path())
        .env_remove("XDG_DATA_HOME")
        .env("NEUE_KOTLINS_HOME", &folder)
        .output()
        .expect("run");
    let said = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success() && said.contains("1 passed"), "{said}{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(everything(person.path()), before);
}

/// Every row reads and the file is still not whole: an index that lost its rows answers a search with nothing.
#[test]
fn a_database_that_reads_and_is_not_whole_is_damaged() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let connection = Connection::open(home(dir.path(), schema::VERSION)).expect("opened");
    let lost = "CREATE INDEX of_decks ON deckEntity(name); CREATE INDEX of_cards ON cardEntity(name); \
                PRAGMA writable_schema = ON; \
                UPDATE sqlite_master SET rootpage = (SELECT rootpage FROM sqlite_master WHERE name = 'of_cards') \
                WHERE name = 'of_decks';";
    connection.execute_batch(lost).expect("an index that is another's");
    drop(connection);
    let why = adopt::keep(dir.path(), "1.3.0", NOW).expect_err("refused");
    assert!(matches!(why, Stops::Damaged(_)), "{why:?}");
}

/// What a start that was cut off left is no part of the copy the next one makes.
#[test]
fn a_copy_that_was_cut_off_is_begun_again() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    home(dir.path(), schema::VERSION);
    let part = format!("{}1.3.0.making", adopt::KEPT);
    put(dir.path(), &format!("{part}/{}", check::DATABASE), b"half");
    put(dir.path(), &format!("{part}/{}-wal", check::DATABASE), b"of another");
    put(dir.path(), &format!("{part}/left"), b"by an older build");
    let kept = adopt::keep(dir.path(), "1.3.0", NOW).expect("kept");
    assert_eq!(name_in(&kept.copy.held), "Made up");
    let mut there: Vec<_> = everything(&dir.path().join(&kept.copy.place)).into_keys().collect();
    let own = [dir.path().join(&kept.copy.place).join("files"), dir.path().join(&kept.copy.place).join("sums.txt")];
    there.retain(|path| !own.iter().any(|own| path.starts_with(own)));
    assert_eq!(there, [dir.path().join(&kept.copy.place).join(check::DATABASE)]);
    assert!(!dir.path().join(part).exists());
}

/// A log that loses a line, and a document nothing is made of, are not read, however much of the rest is.
#[test]
fn a_line_lost_and_a_document_of_nothing_are_not_read() {
    let logs: Vec<Shape> =
        shapes().into_iter().filter(|shape| a_log(shape) && !shape.refused && is_json(shape)).collect();
    assert!(!logs.is_empty());
    for shape in logs {
        let more = format!("{}\n[]\n", shape.text.trim_ascii_end());
        assert_eq!(files::read(&shape.path, &more), Reading::Unread, "{}", shape.path);
    }
    assert_eq!(files::read("ai/evidence/d.json", r#"{"made":"up"}"#), Reading::Unread);
}

/// The rows of the list of stores (`stores.txt`), each cut into its parts.
fn rows() -> Vec<Vec<String>> {
    let list = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stores.txt")).expect("the list");
    let rows = list.lines().filter(|line| !line.starts_with([' ', '#', '-']) && line.contains(" | "));
    rows.map(|row| row.split(" | ").map(|part| part.trim_ascii().to_string()).collect()).collect()
}

/// The paths a row gives: a name with no folder of its own lies beside the one before it.
fn places(row: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut folder = String::new();
    for (at, place) in row[0].split(", ").enumerate() {
        let place = place.split(" (").next().expect("a place").trim_ascii();
        // What lies outside the data folder, or is not a name.
        if place == "..." || place.contains(' ') || place.starts_with("LaunchAgents") {
            continue;
        }
        let own = place.trim_end_matches('/').contains('/');
        out.push(if at == 0 || own { place.to_string() } else { format!("{folder}{place}") });
        if at == 0 {
            folder =
                place.rfind('/').filter(|_| !place.ends_with('/')).map_or(String::new(), |i| place[..=i].to_string());
        }
    }
    out
}

/// A file for every store on the list, by the paths its rows give: a `*` is a made-up name, and a folder has one file in it.
fn every_store() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for row in rows() {
        for mut path in places(&row) {
            if path.ends_with('/') {
                path.push_str("made-up.txt");
            }
            out.push((path.replace('*', "made-up"), row[2].clone()));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Whether `file` lies where `place` says: a `*` stands for any part of one name, and a folder holds whatever is beneath it.
fn lies_at(place: &str, file: &str) -> bool {
    let named = |pattern: &str, name: &str| match pattern.split_once('*') {
        None => pattern == name,
        Some((before, after)) => {
            name.len() >= before.len() + after.len() && name.starts_with(before) && name.ends_with(after)
        }
    };
    let (folder, place) = place.strip_suffix('/').map_or((false, place), |folder| (true, folder));
    let (place, file): (Vec<&str>, Vec<&str>) = (place.split('/').collect(), file.split('/').collect());
    let long_enough = if folder { file.len() > place.len() } else { file.len() == place.len() };
    long_enough && place.iter().zip(&file).all(|(pattern, name)| named(pattern, name))
}

/// A store nobody put on the list is in no backup, no move and no restore that is tried here. Each kind of file the app knows has its row.
#[test]
fn every_kind_of_file_is_on_the_list() {
    let places: Vec<String> = rows().iter().flat_map(|row| places(row)).collect();
    let missed: Vec<&str> = files::kinds()
        .filter(|kind| !places.iter().any(|place| lies_at(place, &kind.replace('*', "made-up"))))
        .collect();
    assert!(missed.is_empty(), "no row of tests/stores.txt for {missed:#?}");
    assert!(lies_at("a/*/b-*.json", "a/x/b-1.json") && lies_at("a/*/", "a/x/y/z") && lies_at("a/", "a/b"));
    assert!(!lies_at("a/*.json", "a/x/b.json") && !lies_at("a/*/", "a/x") && !lies_at("a/b.json", "a/c.json"));
}

/// Where a row says that the app opens it, the words it names stand in that file.
#[test]
fn what_a_row_says_of_the_code_stands() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let wrong: Vec<String> = rows()
        .iter()
        .filter(|row| {
            let stands = |proof: &String| {
                let (file, words) = proof.split_once(" :: ")?;
                fs::read_to_string(crates.join(file)).ok().filter(|text| text.contains(words))
            };
            match row[2].as_str() {
                "opened" | "format" => row.get(3).and_then(stands).is_none(),
                "rebuilt" | "device" | "none" => row.len() != 3,
                _ => true,
            }
        })
        .map(|row| row.join(" | "))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// B1375: a folder taken over is rid of what Kotlin left half written in it, but not of words that lie nowhere else, nor in the copy
/// that was kept of it.
#[test]
fn what_kotlin_left_half_written_long_ago_goes_once_the_folder_is_kept() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let folder = dir.path();
    home(folder, schema::VERSION);
    let halves = [
        "ai/decks/.here.md.tmp",
        "ai/decks/.sent.md.0a1b2c3d.ahead.tmp",
        "ai/guides/.guide-12.tmp",
        "ai/run/drafts.json.writing-12-0.tmp",
        "prep/next-round.json.writing-12-1.tmp",
    ];
    for whole in ["ai/decks/here.md", "ai/run/drafts.json", "prep/next-round.json"] {
        put(folder, whole, b"here");
    }
    for path in halves.iter().chain(&["ai/decks/.gone.md.tmp"]) {
        put(folder, path, b"words");
        let half = fs::File::options().write(true).open(folder.join(path)).expect("open");
        half.set_modified(SystemTime::now() - Duration::from_hours(48)).expect("its time");
    }
    let root = DataRoot::open_taken_at(folder).expect("a folder taken over");
    let Began::Kept(kept) = start::begin(&root, "2.0.0").expect("begun") else { panic!("the first start") };
    assert_eq!(kept.recovered, 1);
    assert_eq!(start::clear_halves(&root), 5);
    assert!(halves.iter().all(|half| !folder.join(half).exists()));
    assert_eq!(fs::read(folder.join("ai/decks/here.md")).expect("there"), b"here");
    assert_eq!(fs::read(folder.join("ai/decks/.gone.md.tmp")).expect("there"), b"words", "the only words there are");
    let copy = walked(&folder.join("backups"));
    assert!(copy.iter().any(|path| path.ends_with(".here.md.tmp")), "{copy:?}");
    assert_eq!(start::clear_halves(&root), 0);
}

/// Every file below `folder`.
fn walked(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).expect("listed").map(|entry| entry.expect("listed").path());
    entries.flat_map(|path| if path.is_dir() { walked(&path) } else { vec![path] }).collect()
}

/// B1082: on Windows the Kotlin app deleted a file before it gave the new one its name, so what a person wrote last can lie beside
/// where it should be, under a name nothing reads.
#[test]
fn what_was_cut_off_in_its_saving_is_copied_to_where_the_person_can_look() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let folder = dir.path();
    home(folder, schema::VERSION);
    let all: [(&str, &[u8]); 14] = [
        ("ai/decks/.gone.md.tmp", b"the newest"),
        ("duel/current.json.tmp", b"the newest"),
        ("lab/trials/t/.trial.json.tmp", b"the newest"),
        // Its file is there, so this one may be a half.
        ("ai/decks/here.md", b"here"),
        ("ai/decks/.here.md.tmp", b"ha"),
        // Of nothing, of no file's name, the machine's own, and what is never copied.
        ("ai/decks/.empty.md.tmp", b""),
        ("ai/decks/.sent.md.ahead.tmp", b"what a sync was about to put there"),
        ("present/pending-123.tmp", b"made up"),
        ("banlists/tcg.json.tmp", b"made up"),
        ("secrets/.credentials.json.tmp", b"planted"),
        ("ai/.credentials.tmp", b"planted"),
        ("lounge/.members.json.tmp", b"planted"),
        // One of another start lies there already.
        ("recovered/cut-off/duel/current.json", b"another"),
        ("recovered/deck.ydkx", b"a deck"),
    ];
    for (path, bytes) in all {
        put(folder, path, bytes);
    }
    let root = DataRoot::open_taken_at(folder).expect("a folder taken over");
    let Began::Kept(kept) = start::begin(&root, "2.0.0").expect("begun") else { panic!("the first start") };
    assert_eq!((kept.recovered, kept.unrecovered), (3, 0));
    let mut there = root.files("recovered").expect("listed");
    there.sort();
    // The note says this place, so a person finds it there by hand.
    assert_eq!(adopt::RECOVERED, "recovered/cut-off");
    let at = |name: &str| format!("{}/{name}", adopt::RECOVERED);
    let expected =
        [at("ai/decks/gone.md"), at("duel/current (2).json"), at("duel/current.json"), at("lab/trials/t/trial.json")];
    assert_eq!(there, [&expected[..], &["recovered/deck.ydkx".to_string()]].concat());
    assert_eq!(root.read(&there[0]).expect("read"), b"the newest");
    assert_eq!(root.read(&there[2]).expect("read"), b"another", "never written over");
    // Nothing is deleted, and nothing put in its place.
    assert!(all.iter().all(|(path, bytes)| fs::read(folder.join(path)).expect("there") == *bytes));
    assert!(!folder.join("ai/decks/gone.md").exists());
    let copy = fs::read(folder.join(&kept.place).join("files/ai/decks/.gone.md.tmp"));
    assert_eq!(copy.expect("in the kept copy"), b"the newest");
    root.write("backups/last-version.txt", b"2.0.0").expect("used here");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)), "and no start after it looks again");
}

/// One that cannot be copied is counted, and the start goes on.
#[test]
fn what_cannot_be_recovered_stops_no_start() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    home(dir.path(), schema::VERSION);
    put(dir.path(), "ai/decks/.gone.md.tmp", b"the newest");
    // A file where its folder would be.
    put(dir.path(), "recovered/cut-off/ai", b"a file");
    let root = DataRoot::open_taken_at(dir.path()).expect("a folder taken over");
    let Began::Kept(kept) = start::begin(&root, "2.0.0").expect("begun") else { panic!("the first start") };
    assert_eq!((kept.recovered, kept.unrecovered), (0, 1));
}

/// A home with a file in every store there is, none of them a plain word that would read as another's.
fn whole_home(folder: &Path) -> Vec<(String, String)> {
    home(folder, schema::VERSION);
    let stores = every_store();
    for (path, _) in &stores {
        if !folder.join(path).exists() {
            put(folder, path, format!("made up for {path}").as_bytes());
        }
    }
    stores
}

/// Every store the Kotlin app keeps is in the kept copy or is one of those left out on purpose, and each of the kept ones comes back.
#[test]
fn every_store_is_kept_and_put_back_or_left_out_on_purpose() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let stores = whole_home(dir.path());
    assert!(stores.len() > 90, "the list may be written another way: {stores:?}");
    let before = everything(dir.path());
    let kept = adopt::keep(dir.path(), "1.3.0", NOW).expect("kept");
    let place = dir.path().join(&kept.copy.place);
    let there: Vec<PathBuf> = everything(&place.join("files")).into_keys().collect();
    assert_eq!(kept.copy.files, there.len());
    drop(kept);
    let kept_too = |path: &str| there.contains(&place.join("files").join(path));

    let left: Vec<&str> = stores.iter().filter(|(path, _)| !kept_too(path)).map(|(path, _)| path.as_str()).collect();
    let on_purpose = [
        "ai/cache/made-up.txt",
        "ai/credentials.made-up",
        "ai/remote/desk.json",
        "ai/remote/devices.json",
        "ai/remote/mail-made-up",
        "ai/remote/started.json",
        "ai/run/made-up.txt",
        "ai/run/made-up.txt",
        "backups/made-up.nmtbackup",
        "backups/unread/made-up.txt",
        "browser/made-up.txt",
        "card-art-hd/made-up.txt",
        "card-art/made-up.txt",
        "cli-run/made-up.txt",
        "fxcache/made-up.txt",
        "kai_master_tool.db",
        "logs/neue.log",
        "lounge/members.json",
        "lounge/rooms/made-up.room",
        "neue.lock",
        "neue.open",
        "operator/alive.json",
        "operator/quit",
        "operator/update.log",
        "present/made-up/takes/made-up.txt",
        "secrets/made-up.txt",
        "seminar-audio/made-up/made-up.txt",
        "updates/class-archive-off",
        "updates/class-archive.json",
        "updates/neue-master-tool-made-up",
        "updates/notes.json",
        "voice/ggml-made-up.bin",
    ];
    assert_eq!(left, on_purpose, "a new store is kept, or put on this list with a reason in `adopt`'s own");

    // Used since: written over, removed, and something new made.
    let app = Connection::open(dir.path().join(check::DATABASE)).expect("opened");
    app.execute("UPDATE deckEntity SET name = 'Later'", []).expect("changed");
    drop(app);
    for (at, (path, _)) in stores.iter().filter(|(path, _)| kept_too(path)).enumerate() {
        if at % 2 == 0 {
            fs::remove_file(dir.path().join(path)).expect("removed");
        } else {
            put(dir.path(), path, b"later");
        }
    }
    put(dir.path(), "duel/replays/since.json", b"since");
    let used = everything(dir.path());

    let back = adopt::put_back(dir.path(), "backups/before-1.3.0", NOW).expect("put back");
    let after = everything(dir.path());
    for (path, bytes) in &before {
        assert_eq!(after.get(path), Some(bytes), "{}", path.display());
    }
    assert_eq!(back.since, 1);
    assert_eq!(after[&dir.path().join("duel/replays/since.json")], b"since", "what was made since stays");
    // Nothing written since is lost: all that was replaced lies aside.
    let aside = dir.path().join(back.aside.expect("something was replaced"));
    for (path, bytes) in &used {
        let file = path.strip_prefix(dir.path()).expect("inside");
        assert!(after.get(path) == Some(bytes) || after.get(&aside.join(file)) == Some(bytes), "{}", file.display());
    }
    assert!(!after.keys().any(|path| path.to_string_lossy().ends_with(".putting")));

    // Again, there is nothing to do, and nothing is made.
    let again = adopt::put_back(dir.path(), "backups/before-1.3.0", NOW).expect("again");
    assert_eq!(again, adopt::Back { place: again.place.clone(), put: 0, aside: None, since: 1 });
    assert_eq!(everything(dir.path()), after);
}

/// Whom the device lets in is not in the copy and does not come back: a phone let go of since stays gone, its letters read stay read, and a
/// guest who was asked to leave the Lounge stays out. A run's token and a half-written keys file of long ago lie in one place only.
#[test]
fn the_way_back_lets_in_nobody_who_was_let_go_of_since() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    home(dir.path(), schema::VERSION);
    let let_in = ["ai/remote/devices.json", "ai/remote/mail-seen.json", "ai/run/confirmed.json", "lounge/members.json"];
    for path in let_in {
        put(dir.path(), path, b"two phones");
    }
    put(dir.path(), "ai/run/token", b"made-up key");
    put(dir.path(), "ai/.credentials.tmp", b"made-up key");
    let place = adopt::keep(dir.path(), "1.3.0", NOW).expect("kept").copy.place;
    let copy = everything(&dir.path().join(&place));
    assert!(copy.values().all(|bytes| bytes != b"made-up key" && bytes != b"two phones"), "{:?}", copy.keys());

    for path in let_in {
        put(dir.path(), path, b"one phone");
    }
    fs::remove_file(dir.path().join("ai/run/token")).expect("removed");
    put(dir.path(), "ai/MEMORY.md", b"later");
    adopt::put_back(dir.path(), &place, NOW).expect("put back");
    let after = everything(dir.path());
    for path in let_in {
        assert_eq!(after[&dir.path().join(path)], b"one phone", "{path}");
    }
    assert!(!dir.path().join("ai/run/token").exists());
    assert_eq!(after[&dir.path().join("ai/MEMORY.md")], b"- made up\n", "the rest went back");
}

/// What the way back leans on beyond the bytes: a file keeps its time, by which sync tells the newer; a log beside the newer
/// database is not read into the older one; and a copy that lost its database, or a name that leads out, is not put back.
#[test]
fn the_way_back_keeps_times_leaves_no_log_and_takes_only_a_whole_copy() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let database = home(dir.path(), schema::VERSION);
    let file = dir.path().join("ai/MEMORY.md");
    let long_ago = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    fs::File::options().write(true).open(&file).expect("it").set_modified(long_ago).expect("set");
    let place = adopt::keep(dir.path(), "1.3.0", NOW).expect("kept").copy.place;

    put(dir.path(), "ai/MEMORY.md", b"later");
    let app = Connection::open(&database).expect("opened");
    app.execute_batch("PRAGMA journal_mode = WAL; UPDATE deckEntity SET name = 'Later';").expect("changed");
    // Ended in the middle: its log stays.
    let ended = everything(dir.path());
    drop(app);
    for (path, bytes) in
        ended.iter().filter(|(path, _)| path.to_string_lossy().starts_with(&*database.to_string_lossy()))
    {
        fs::write(path, bytes).expect("as it was when it ended");
    }
    let back = adopt::put_back(dir.path(), &place, NOW).expect("put back");
    assert_eq!(fs::metadata(&file).expect("it").modified().expect("a time"), long_ago);
    assert!(!dir.path().join(format!("{}-wal", check::DATABASE)).exists());
    let library = neue_store::read_copy(&database).expect("read");
    assert_eq!(decks::all(&library).expect("decks")[0].entry.name, "Made up");
    let aside = dir.path().join(back.aside.expect("set aside"));
    let newer = Connection::open(aside.join(check::DATABASE)).expect("opened");
    let name: String = newer.query_row("SELECT name FROM deckEntity", [], |row| row.get(0)).expect("a deck");
    assert_eq!(name, "Later", "with the log it needs");

    let before = everything(dir.path());
    for no in ["", "backups", "backups/before-", "backups/before-../../ai", "backups/before-9.9.9", "ai"] {
        assert_eq!(adopt::put_back(dir.path(), no, NOW), Err(Stops::Nothing), "{no}");
    }
    assert_eq!(everything(dir.path()), before);
    fs::write(dir.path().join(&place).join(check::DATABASE), [0; 8192]).expect("spoilt");
    let before = everything(dir.path());
    assert!(matches!(adopt::put_back(dir.path(), &place, NOW), Err(Stops::Damaged(_))));
    assert_eq!(everything(dir.path()), before);
}

/// The trial a person runs on a copy: it passes on a whole home, says counts and no names, and writes nothing in it.
#[test]
fn the_move_is_tried_without_a_byte_of_the_copy_written() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    whole_home(dir.path());
    let before = everything(dir.path());
    let said = neue_store::trial::verdict(dir.path()).expect("passed").join("\n");
    assert_eq!(everything(dir.path()), before);
    assert!(said.contains("1 decks") && said.contains("as it was"), "{said}");
    assert!(!said.contains("made-up") && !said.contains("Made up"), "{said}");

    fs::write(dir.path().join(check::DATABASE), [0; 8192]).expect("spoilt");
    let before = everything(dir.path());
    let said = neue_store::trial::verdict(dir.path()).expect_err("stopped").join("\n");
    assert!(said.contains("could not be read"), "{said}");
    assert_eq!(everything(dir.path()), before);
}

/// A made-up folder of the Kotlin app's, opened as the switch will open the real one.
fn taken(folder: &Path, last: &str) -> DataRoot {
    home(folder, schema::VERSION);
    if !last.is_empty() {
        put(folder, "backups/last-version.txt", last.as_bytes());
    }
    DataRoot::open_taken_at(folder).expect("a made-up one")
}

/// This app has been here: it says so as it opens (`backups::opened`).
fn used(root: &DataRoot, version: &str) {
    root.write("backups/last-version.txt", version.as_bytes()).expect("written");
}

/// A phone's process outlives its window: a first start that could not keep the data is made again when the window is, and never passed by.
#[test]
fn a_first_start_that_stopped_is_made_again_in_the_same_process() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = taken(dir.path(), "1.3.3");
    let done = std::sync::Mutex::new(false);
    let library = dir.path().join(check::DATABASE);
    let whole = fs::read(&library).expect("read");
    fs::write(&library, b"no library").expect("written");
    for _ in 0..2 {
        assert!(
            start::begin_once(&root, "2.0.0", &done, &Watch::default()).is_err(),
            "it stops as often as it is opened"
        );
    }
    fs::write(&library, whole).expect("written");
    assert!(
        matches!(start::begin_once(&root, "2.0.0", &done, &Watch::default()), Ok(Began::Kept(_))),
        "and keeps the data once it can"
    );
    assert!(
        matches!(start::begin_once(&root, "2.0.0", &done, &Watch::default()), Ok(Began::AsEver)),
        "then it is open"
    );
}

#[test]
fn a_start_keeps_what_the_kotlin_app_left_and_only_that() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = taken(dir.path(), "1.3.3");
    start::is_there(&root).expect("there");
    let began = |version: &str| start::begin(&root, version).expect("begun");
    let Began::Kept(kept) = began("2.0.0") else { panic!("the first start") };
    assert_eq!((kept.place.as_str(), kept.held.decks.len()), ("backups/before-1.3.3", 1));
    // Ended before it said which version it is: the same copy is found again, and no other made.
    assert!(matches!(began("2.0.0"), Began::Kept(again) if again.place == kept.place));
    used(&root, "2.0.0");
    assert!(matches!(began("2.0.0"), Began::AsEver));
    // A newer one of this app's, then the Kotlin app again with a change made in it, then this one.
    assert!(matches!(began("2.0.1"), Began::AsEver));
    used(&root, "2.0.1");
    used(&root, "1.3.3");
    put(dir.path(), "ai/MEMORY.md", b"in the Kotlin app\n");
    assert!(matches!(began("2.0.1"), Began::Kept(second) if second.place == "backups/before-1.3.3-2"));
    assert_eq!(start::kept(&root).len(), 2);
    assert!(start::kept(&root).iter().all(|place| start::version_of(place) == "1.3.3"));
    // It began over that app's data when the last of them was kept: now, by the disk's own clock.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a day").as_millis();
    let since = i64::try_from(now).expect("a day") - start::began(&root).expect("it did");
    assert!((-60_000..600_000).contains(&since), "{since}");

    // Its own version is a line, however it is ended, and one that is no plain name makes no other folder.
    used(&root, "2.0.1\n");
    assert!(matches!(began("2.0.1"), Began::AsEver));
    for (odd, place) in [("1.4.0/../x y", "before-1.4.0---x-y"), ("1.4.0\n", "before-1.4.0"), ("..", "before--")] {
        used(&root, odd);
        assert!(matches!(began("2.0.1"), Began::Kept(kept) if kept.place == format!("backups/{place}")), "{odd:?}");
        used(&root, "2.0.1");
    }

    // The library is the Kotlin app's own file, so that it finds what this app made.
    let library = neue_store::open(&root).expect("opened");
    neue_store::decks::save(&library, "d2", "Made since", &Deck::default(), None, "", 9).expect("saved");
    drop(library);
    let kotlins = neue_store::read_copy(&dir.path().join(check::DATABASE)).expect("read");
    assert_eq!(decks::all(&kotlins).expect("decks").len(), 2);
    assert!(!dir.path().join(neue_store::FILE).exists());
}

#[test]
fn what_was_kept_is_put_back_by_the_next_start_once_it_is_asked_for() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = taken(dir.path(), "");
    let closed = Watch::default();
    closed.stop();
    assert!(closed.stopping() && matches!(start::begin_watched(&root, "2.0.0", &closed), Err(Stops::Asked)));
    assert!(start::kept(&root).is_empty(), "a window closed over it leaves nothing");
    let watch = Watch::default();
    let Ok(Began::Kept(kept)) = start::begin_watched(&root, "2.0.0", &watch) else { panic!("the first start") };
    assert!(watch.far().of > 0 && watch.far().done == watch.far().of, "told to its last file: {:?}", watch.far());
    assert_eq!((kept.place.as_str(), start::version_of(&kept.place)), ("backups/before-earlier", "earlier"));
    used(&root, "2.0.0");
    put(dir.path(), "ai/MEMORY.md", b"later");

    assert_eq!(start::ask_back(&root, "backups/before-9"), Err(Stops::Nothing));
    start::ask_back(&root, &kept.place).expect("asked");
    assert!(start::is_asked(&root) && start::asked(&root).as_ref() == Some(&kept.place));
    assert_eq!(start::kept_at(&root, &kept.place), start::began(&root), "the only one is the last");
    assert!(start::kept_at(&root, "backups/before-9").is_none());
    start::ask_no_more(&root).expect("taken back");
    assert_eq!(start::asked(&root), None);
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)));
    start::ask_back(&root, &kept.place).expect("asked");
    let Ok(Began::PutBack(back)) = start::begin(&root, "2.0.0") else { panic!("put back") };
    assert_eq!((back.put, &back.place), (1, &kept.place), "only what had changed");
    assert_eq!(fs::read(dir.path().join("ai/MEMORY.md")).expect("it"), b"- made up\n");
    assert!(!start::is_asked(&root) && matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)), "once");

    // A copy that a disk spoilt since is not put over what is there, and the app opens on that.
    put(dir.path(), "ai/MEMORY.md", b"later");
    fs::write(dir.path().join(&kept.place).join("files/ai/MEMORY.md"), b"\0\0\0").expect("spoilt");
    start::ask_back(&root, &kept.place).expect("asked");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::NotPutBack(Stops::Damaged(_)))));
    assert_eq!(fs::read(dir.path().join("ai/MEMORY.md")).expect("it"), b"later");
    assert!(!start::is_asked(&root));
}

#[test]
fn a_start_that_cannot_keep_the_data_stops_and_leaves_it() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = taken(dir.path(), "1.3.3");
    fs::write(dir.path().join(check::DATABASE), [0; 8192]).expect("spoilt");
    let before = everything(dir.path());
    assert!(matches!(start::begin(&root, "2.0.0"), Err(Stops::Damaged(_))));
    assert_eq!(everything(dir.path()), before);
    put(dir.path(), "duel/replays/broken.json", b"{\"header\":{");
    assert_eq!(start::unread(&root), [("duel".to_string(), 1)]);

    // The preview's own folder has none of this, whatever is written in it.
    let elsewhere = tempfile::tempdir().expect("a scratch folder");
    let own = DataRoot::open_at(&elsewhere.path().join("own")).expect("its own");
    own.create_dir("backups/before-1.3.3").expect("a folder");
    own.write("backups/before-1.3.3/sums.txt", b"").expect("written");
    own.write("backups/last-version.txt", b"1.3.3").expect("written");
    let as_it_was = everything(&elsewhere.path().join("own"));
    start::came_back(&own, "2.0.0").expect("nothing to do");
    assert_eq!(everything(&elsewhere.path().join("own")), as_it_was);
    own.write("backups/put-back.txt", b"backups/before-1.3.3").expect("written");
    assert!(matches!(start::begin(&own, "2.0.0"), Ok(Began::AsEver)));
    assert!(!start::is_asked(&own) && start::kept(&own).is_empty());

    // Somebody new has nothing to keep.
    let new = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_taken_at(new.path()).expect("a made-up one");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)));
    assert_eq!(start::began(&root), None);
}

/// What the check said was lost of a folder with everything in it, and was not: an app of a World, which is read by its folder's
/// name, and a pool with no word of when it was saved.
#[test]
fn an_app_s_file_and_a_pool_saved_at_no_time_are_not_lost() {
    let app =
        |slug: &str| format!(r#"{{"slug":"{slug}","name":"Tally","kind":"js","version":2,"created":5,"updated":6}}"#);
    let path = "world/w1/apps/tally/app.json";
    assert_eq!(files::read(path, &app("tally")), Reading::Whole);
    assert_eq!(files::read(path, &app("Not A Slug")), Reading::Moved(vec!["slug".to_string()]));
    assert_eq!(files::read(path, "{\"slug\":"), Reading::Unread);

    let dir = tempfile::tempdir().expect("a scratch folder");
    let library = Connection::open(home(dir.path(), schema::VERSION)).expect("opened");
    let card =
        "INSERT INTO cardEntity(id, name, type, frameType) VALUES (900000001, 'Made up', 'Normal Monster', 'normal')";
    library.execute(card, []).expect("a card");
    drop(library);
    assert_eq!(check::check_copy(dir.path()).expect("run").lost, Vec::<String>::new());
}

/// A library that comes back while the app is open is kept once if the Kotlin app was the last to use it, and is not kept again.
#[test]
fn a_library_that_comes_back_is_kept_where_the_kotlin_app_was_last() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    home(dir.path(), schema::VERSION);
    let root = DataRoot::open_taken_at(dir.path()).expect("a folder taken over");
    root.create_dir("backups").expect("made");
    root.write("backups/last-version.txt", b"1.3.3").expect("written");
    for _ in 0..2 {
        start::came_back(&root, "2.0.0").expect("kept");
        assert_eq!(start::kept(&root), ["backups/before-1.3.3"]);
        assert_eq!(root.read("backups/last-version.txt").expect("read"), b"2.0.0");
        assert_eq!(root.read("backups/taken-by.txt").expect("read"), b"2.0.0", "a line each, once");
    }
    // The folder itself away, as on a drive that is not in: said, with nothing made in its place.
    let away = dir.path().with_extension("away");
    fs::rename(dir.path(), &away).expect("away");
    let why = start::came_back(&root, "2.0.0");
    let made = dir.path().exists();
    fs::rename(&away, dir.path()).expect("back");
    assert!(matches!(why, Err(Stops::Away(_))) && !made, "{why:?}");
}

/// The library of a folder taken over is asked whether it opens before a byte of the folder is written: a newer app's is refused, one
/// with a write cut off beside it is not, and one that a way back may mend is left to that.
#[test]
fn whether_the_library_opens_is_asked_with_nothing_written() {
    let dir = tempfile::tempdir().expect("done");
    let root = taken(dir.path(), "1.3.3");
    let library = dir.path().join(check::DATABASE);
    let before = everything(dir.path());
    start::opens(&root).expect("it opens");
    assert_eq!(everything(dir.path()), before);
    let bare = tempfile::tempdir().expect("done");
    let nothing = DataRoot::open_taken_at(bare.path()).expect("a made-up one");
    start::opens(&nothing).expect("a library that is not there is not one that does not open");
    assert!(everything(bare.path()).is_empty());

    // A write cut off: the file and its journal as they stood in the middle of one.
    let cut = tempfile::tempdir().expect("done");
    let whole = taken(cut.path(), "1.3.3");
    let db = Connection::open(&library).expect("done");
    db.execute_batch("PRAGMA cache_size = 1; BEGIN; CREATE TABLE made_up (words TEXT);").expect("done");
    for _ in 0..200 {
        db.execute("INSERT INTO made_up VALUES (?1)", ["lantern ".repeat(200)]).expect("done");
    }
    for name in [check::DATABASE.to_string(), format!("{}-journal", check::DATABASE)] {
        fs::copy(dir.path().join(&name), cut.path().join(&name)).expect("done");
    }
    db.execute_batch("ROLLBACK").expect("done");
    drop(db);
    let halves = everything(cut.path());
    start::opens(&whole).expect("opening it settles that");
    assert_eq!(everything(cut.path()), halves);
    let settled = neue_store::open(&whole).expect("settled");
    assert!(settled.prepare("SELECT words FROM made_up").is_err(), "what was cut off is not there");

    let Ok(Began::Kept(kept)) = start::begin(&root, "2.0.0") else { panic!("kept") };
    used(&root, "2.0.0");
    Connection::open(&library).expect("done").pragma_update(None, "user_version", 99).expect("done");
    let other = Connection::open(&library).expect("done");
    other.execute_batch("BEGIN EXCLUSIVE").expect("held");
    let why = start::opens(&root).expect_err("another program has it");
    assert!(start::busy(&why) && start::not_opened(&why).ends_with("Close that program, then open Neue again."));
    drop(other);
    let before = everything(dir.path());
    let why = start::opens(&root).expect_err("a newer app's");
    assert!(why.to_string().contains("written by a newer app") && !start::busy(&why), "{why}");
    assert!(start::not_opened(&why).contains("nothing was changed. ") && start::not_opened(&why).contains("newer"));
    assert_eq!(everything(dir.path()), before);
    start::ask_back(&root, &kept.place).expect("done");
    start::opens(&root).expect("what is put back is what opens");
}

/// Each reason a library does not open is said in words a person can act on, and that nothing was changed.
#[test]
fn why_a_library_did_not_open_is_said() {
    let held = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY), None);
    for (why, words) in [
        (OpenError::Sqlite(held), "Another program has it open. Close that program, then open Neue again."),
        (OpenError::Newer { version: 9 }, "newer"),
        (OpenError::Unsettled { journal: "made-up.db-wal".into() }, "It says: "),
    ] {
        let said = start::not_opened(&why);
        assert!(said.starts_with("Your library could not be opened, and nothing was changed. "), "{said}");
        assert!(said.contains(words), "{said}");
    }
}

/// Nobody is called by somebody else's name: a new home's owner has said none, and a document that leaves the name out goes on
/// as it was written, by whose app it was.
#[test]
fn a_new_home_has_no_name_for_the_lounge_and_a_document_without_one_goes_on_as_it_is() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let library = neue_store::open(&root).expect("the database");
    let read = || prefs::neue_ui(&library).expect("read").value;
    assert_eq!(read().lounge.nick, "");
    // Kept, it is still nobody's, and a name given stays.
    for name in ["", "Rowan"] {
        let mut settings = read();
        settings.lounge.nick = name.into();
        prefs::save_neue_ui(&library, &settings).expect("stored");
        assert_eq!(read().lounge.nick, name);
    }
    prefs::upsert(&library, neue_core::stored::documents::NEUE_UI, r#"{"theme":"Ink"}"#).expect("stored");
    assert_eq!(read().lounge.nick, "kai");
}
