//! B1601: the library of a data folder on a share is written to only while the line to it stands.

use std::fs;
use std::time::Duration;

use neue_core::sync::sha256;
use neue_profile::{DataRoot, lock::Hold};
use neue_store::{Database, check::DATABASE};

struct Share {
    dir: tempfile::TempDir,
    root: DataRoot,
    hold: Option<Hold>,
}

impl Share {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a scratch folder");
        fs::create_dir(dir.path().join("data")).expect("made");
        let root = DataRoot::open_shared_at(&dir.path().join("data")).expect("a share");
        let hold = root.hold(Duration::ZERO).expect("it can be locked");
        Share { dir, root, hold }
    }

    /// The library's file, by what is in it.
    fn file(&self) -> String {
        sha256::hex(&fs::read(self.dir.path().join("data").join(DATABASE)).expect("the library"))
    }
}

/// So much that `SQLite`'s own memory does not hold it: two megabytes, where nobody says otherwise.
fn much(library: &Database) -> rusqlite::Result<()> {
    library.execute_batch("BEGIN IMMEDIATE")?;
    let mut puts =
        library.prepare("INSERT INTO preferenceEntity (prefKey, prefValue) VALUES (?1, ?2)").expect("a statement");
    for n in 0..800 {
        puts.execute((format!("made-up.{n}"), "x".repeat(10_000)))?;
    }
    Ok(())
}

fn count(library: &Database) -> i64 {
    library.query_row("SELECT count(*) FROM preferenceEntity", [], |row| row.get(0)).expect("counted")
}

/// A write longer than its memory: no byte of it is in the file before the line is asked, and none after a no.
#[test]
fn a_long_write_over_a_line_that_is_cut_leaves_the_file_as_it_was() {
    for again in [false, true] {
        let share = Share::new();
        let mut library = neue_store::open(&share.root).expect("a library");
        if again {
            drop(library);
            library = neue_store::again(&share.root).expect("opened anew");
        }
        let (before, rows) = (share.file(), count(&library));
        much(&library).expect("written in memory");
        assert_eq!(share.file(), before, "the file moved before the line was asked");
        share.root.share_goes(true);
        assert!(library.execute_batch("COMMIT").is_err());
        share.root.share_goes(false);
        assert!(library.is_autocommit(), "undone");
        assert_eq!(share.file(), before);
        assert_eq!(count(&library), rows);
        assert!(library.execute("DELETE FROM preferenceEntity", []).is_err(), "and nothing mends it by itself");
        assert!(share.root.line_is_cut());
    }
}

/// While the line stands it is written as ever, the longest write too; and once the folder is held anew.
#[test]
fn while_the_line_stands_all_is_written() {
    let mut share = Share::new();
    let library = neue_store::open(&share.root).expect("a library");
    much(&library).expect("written in memory");
    library.execute_batch("COMMIT").expect("kept");
    share.root.share_goes(true);
    assert!(library.execute("DELETE FROM preferenceEntity", []).is_err());
    share.root.share_goes(false);
    share.hold = None;
    share.hold = share.root.hold(Duration::ZERO).expect("it can be locked");
    assert!(share.hold.is_some());
    share.root.nobody_was_here();
    library.execute("DELETE FROM preferenceEntity WHERE prefKey LIKE 'made-up.%'", []).expect("the same connection");
}

/// No library is made in a folder that nobody holds.
#[test]
fn a_folder_that_is_not_held_gets_no_library() {
    let mut share = Share::new();
    share.hold = None;
    share.root.share_waits(Duration::from_secs(2));
    assert!(neue_store::open(&share.root).is_err());
}
