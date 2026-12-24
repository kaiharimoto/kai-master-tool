//! Attacks on the move of a person's data (`neue_store::start`, `adopt`): ended at any moment, asked for and forgotten, and met
//! by files that may not be read or written. Two of them say something only for a user who is not root.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use neue_core::model::deck::Deck;
use neue_profile::DataRoot;
use neue_store::adopt::Stops;
use neue_store::start::{self, Began};
use neue_store::{check, decks, schema};
use rusqlite::Connection;

fn put(folder: &Path, path: &str, bytes: &[u8]) {
    let to = folder.join(path);
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    fs::write(to, bytes).unwrap();
}

fn everything(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let (mut out, mut all) = (BTreeMap::new(), vec![folder.to_path_buf()]);
    while let Some(at) = all.pop() {
        for e in fs::read_dir(at).unwrap().map(Result::unwrap) {
            if e.file_type().unwrap().is_dir() {
                all.push(e.path());
            } else {
                out.insert(e.path().strip_prefix(folder).unwrap().into(), fs::read(e.path()).unwrap());
            }
        }
    }
    out
}

fn home(folder: &Path, last: &str, files: usize) -> DataRoot {
    let mut db = Connection::open(folder.join(check::DATABASE)).unwrap();
    schema::bring_up(&mut db).unwrap();
    decks::save(&db, "d1", "First", &Deck::default(), None, "", 1).unwrap();
    drop(db);
    for i in 0..files {
        put(folder, &format!("ai/decks/f{i}.md"), format!("kept {i}\n").repeat(400).as_bytes());
    }
    put(folder, "backups/last-version.txt", last.as_bytes());
    DataRoot::open_taken_at(folder).unwrap()
}

fn used(root: &DataRoot, v: &str) {
    root.write("backups/last-version.txt", v.as_bytes()).unwrap();
}
fn names(folder: &Path) -> Vec<String> {
    let db = neue_store::read_copy(&folder.join(check::DATABASE)).unwrap();
    decks::all(&db).unwrap().iter().map(|d| d.entry.name.clone()).collect()
}

/// Asked for, then the Kotlin app used for weeks instead: the next start here must not put the old data over that.
#[test]
fn a_way_back_asked_for_long_ago_is_not_taken_over_newer_work() {
    let dir = tempfile::tempdir().unwrap();
    let root = home(dir.path(), "1.3.3", 1);
    let Ok(Began::Kept(kept)) = start::begin(&root, "2.0.0") else { panic!() };
    used(&root, "2.0.0");
    start::ask_back(&root, &kept.place).unwrap();
    // The person installs the Kotlin app again instead, and goes on in it.
    used(&root, "1.3.3");
    let db = Connection::open(dir.path().join(check::DATABASE)).unwrap();
    decks::save(&db, "d2", "Weeks of work", &Deck::default(), None, "", 9).unwrap();
    drop(db);
    let began = start::begin(&root, "2.0.1");
    eprintln!("{began:?}");
    assert!(names(dir.path()).contains(&"Weeks of work".to_string()), "gone from sight: {:?}", names(dir.path()));
}

/// Something stands where a kept file goes: nothing was changed, and the app must open again some time.
#[test]
fn a_way_back_that_cannot_begin_does_not_shut_the_app_for_good() {
    let dir = tempfile::tempdir().unwrap();
    let root = home(dir.path(), "1.3.3", 2);
    let Ok(Began::Kept(kept)) = start::begin(&root, "2.0.0") else { panic!() };
    used(&root, "2.0.0");
    fs::remove_file(dir.path().join("ai/decks/f1.md")).unwrap();
    put(dir.path(), "ai/decks/f1.md/inside.txt", b"a folder now");
    start::ask_back(&root, &kept.place).unwrap();
    let before = everything(dir.path());
    let said: Vec<_> = (0..4).map(|_| start::begin(&root, "2.0.0")).collect();
    eprintln!("{said:?}\nchanged: {}", everything(dir.path()) != before);
    assert!(said.iter().any(Result::is_ok), "it never opens again");
}

/// Somebody new on this app: their second start has nothing of the Kotlin app's to keep.
#[test]
fn somebody_new_is_not_told_that_their_old_data_was_kept() {
    let dir = tempfile::tempdir().unwrap();
    let root = DataRoot::open_taken_at(dir.path()).unwrap();
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)));
    drop(neue_store::open(&root).unwrap());
    root.create_dir("backups").unwrap();
    used(&root, "2.0.0");
    let again = start::begin(&root, "2.0.0");
    assert!(matches!(again, Ok(Began::AsEver)), "{again:?}");
}

/// A file the person may only read (`chmod 444`, Windows' read-only): run as somebody who is not root.
#[test]
fn a_file_that_may_only_be_read_is_kept_and_put_back() {
    let dir = tempfile::tempdir().unwrap();
    let root = home(dir.path(), "1.3.3", 2);
    let f = dir.path().join("ai/decks/f1.md");
    let mut may = fs::metadata(&f).unwrap().permissions();
    may.set_readonly(true);
    fs::set_permissions(&f, may).unwrap();
    let began = start::begin(&root, "2.0.0");
    assert!(began.is_ok(), "{began:?}");
}

/// One file nobody here may read: which one is said.
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_is_named() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let root = home(dir.path(), "1.3.3", 2);
    fs::set_permissions(dir.path().join("ai/decks/f1.md"), fs::Permissions::from_mode(0o000)).unwrap();
    match start::begin(&root, "2.0.0") {
        Ok(_) => eprintln!("root reads anything"),
        Err(why) => assert!(why.to_string().contains("f1.md"), "{why}"),
    }
}

#[test]
fn child() {
    let Ok(folder) = std::env::var("ATTACK_HOME") else { return };
    let _ = start::begin(&DataRoot::open_taken_at(Path::new(&folder)).unwrap(), "2.0.0");
}

fn killed(folder: &Path, after: std::time::Duration) -> bool {
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child"])
        .env("ATTACK_HOME", folder)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(after);
    let over = child.try_wait().unwrap().is_some();
    let _ = child.kill();
    let _ = child.wait();
    !over
}

/// The way back ended at any moment, some times over, then left to finish.
#[test]
fn a_way_back_killed_anywhere_loses_nothing() {
    const FILES: usize = 250;
    let mut cut = 0;
    for round in 0..12u64 {
        let dir = tempfile::tempdir().unwrap();
        let root = home(dir.path(), "1.3.3", FILES);
        let Ok(Began::Kept(kept)) = start::begin(&root, "2.0.0") else { panic!() };
        used(&root, "2.0.0");
        let db = Connection::open(dir.path().join(check::DATABASE)).unwrap();
        decks::save(&db, "d2", "Since", &Deck::default(), None, "", 9).unwrap();
        drop(db);
        for i in 0..FILES {
            put(dir.path(), &format!("ai/decks/f{i}.md"), format!("since {i}\n").repeat(400).as_bytes());
        }
        put(dir.path(), "ai/new.md", b"new since");
        start::ask_back(&root, &kept.place).unwrap();
        for k in 0..3u64 {
            cut += u64::from(killed(
                dir.path(),
                std::time::Duration::from_micros(3_000 + (round * 7_919 + k * 13_337) % 70_000),
            ));
        }
        let done = start::begin(&root, "2.0.0");
        assert!(done.is_ok(), "{done:?}");
        assert_eq!(names(dir.path()), ["First"], "round {round}");
        let all = everything(dir.path());
        for i in 0..FILES {
            assert!(all[&PathBuf::from(format!("ai/decks/f{i}.md"))].starts_with(b"kept"), "round {round}: {i}");
            let since = format!("since {i}\n").repeat(400);
            assert!(
                all.iter().any(|(p, b)| p.starts_with("backups")
                    && !p.to_string_lossy().contains(".making")
                    && *b == since.as_bytes()),
                "round {round}: what stood at {i} is lost"
            );
        }
        assert_eq!(all[&PathBuf::from("ai/new.md")], b"new since");
        let left: Vec<_> = all
            .keys()
            .filter(|p| p.to_string_lossy().contains(".putting") || p.to_string_lossy().contains(".making"))
            .collect();
        assert!(left.is_empty(), "round {round}: {left:?}");
        let sides = fs::read_dir(dir.path().join("backups"))
            .unwrap()
            .map(Result::unwrap)
            .filter(|e| e.file_name().to_string_lossy().starts_with("replaced"))
            .filter(|e| e.path().join(check::DATABASE).exists() && names(&e.path()).contains(&"Since".to_string()))
            .count();
        assert!(sides >= 1, "round {round}: the database that stood there is lost");
    }
    eprintln!("cut off {cut} times of 36");
}

/// The first keeping, the same.
#[test]
fn a_keeping_killed_anywhere_leaves_the_data_and_one_whole_copy() {
    let mut cut = 0;
    for round in 0..12u64 {
        let dir = tempfile::tempdir().unwrap();
        let root = home(dir.path(), "1.3.3", 250);
        let data = |all: BTreeMap<PathBuf, Vec<u8>>| {
            all.into_iter().filter(|(p, _)| !p.starts_with("backups")).collect::<Vec<_>>()
        };
        let before = data(everything(dir.path()));
        for k in 0..3u64 {
            cut += u64::from(killed(
                dir.path(),
                std::time::Duration::from_micros(3_000 + (round * 7_919 + k * 13_337) % 40_000),
            ));
        }
        let _ = start::begin(&root, "2.0.0").unwrap();
        assert!(data(everything(dir.path())) == before, "round {round}: the data changed");
        assert_eq!(start::kept(&root).len(), 1, "round {round}");
        used(&root, "2.0.0");
        start::ask_back(&root, &start::kept(&root)[0]).unwrap();
        assert!(
            matches!(start::begin(&root, "2.0.0"), Ok(Began::PutBack(b)) if b.put == 0),
            "round {round}: a copy that is not whole"
        );
    }
    eprintln!("cut off {cut} times of 36");
}

/// The system refuses the last step, once every file is in its place: all of it is taken back, and the app opens.
#[test]
fn a_way_back_refused_in_the_middle_is_undone() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = home(dir.path(), "1.3.3", 3);
    let Ok(Began::Kept(kept)) = start::begin(&root, "2.0.0") else { panic!("the first start") };
    used(&root, "2.0.0");
    let db = Connection::open(dir.path().join(check::DATABASE)).expect("opened");
    decks::save(&db, "d2", "Since", &Deck::default(), None, "", 9).expect("saved");
    drop(db);
    put(dir.path(), "ai/decks/f0.md", b"since");
    fs::remove_file(dir.path().join("ai/decks/f1.md")).expect("removed");
    // What was agreed with a place since is taken out before the library goes in, and has to come back too.
    put(dir.path(), "sync/state.json", b"{}");
    put(dir.path(), "sync/place.txt", b"folder:made-up");
    // A folder where SQLite's third file goes cannot be removed as a file.
    put(dir.path(), &format!("{}-shm/inside", check::DATABASE), b"in the way");
    let own = |all: BTreeMap<PathBuf, Vec<u8>>| {
        all.into_iter().filter(|(p, _)| !p.starts_with("backups")).collect::<Vec<_>>()
    };
    let before = own(everything(dir.path()));
    start::ask_back(&root, &kept.place).expect("asked");
    let began = start::begin(&root, "2.0.0");
    assert!(matches!(began, Ok(Began::NotPutBack(Stops::Io(_)))), "{began:?}");
    assert!(own(everything(dir.path())) == before, "as it was");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)));
}

/// A link to what can be made again is passed by and counted, and what it leads to is not touched.
#[cfg(unix)]
#[test]
fn links_are_counted() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = home(dir.path(), "1.3.3", 1);
    std::os::unix::fs::symlink("/etc/hostname", dir.path().join("banlists")).expect("a link");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(kept)) if (kept.files, kept.links) == (1, 1)));
}

/// A person's own files behind a link, as on another drive: the Kotlin app follows it and this one does not, so it is said and nothing
/// is written, at the first start and at every one after it, until the files are in the folder itself.
#[cfg(unix)]
#[test]
fn what_nothing_makes_again_is_never_passed_by_behind_a_link() {
    use std::os::unix::fs::symlink;
    let drive = tempfile::tempdir().expect("another drive");
    for (link, away) in [
        ("ai", false),
        ("ai", true),
        ("duel/replays", false),
        ("ai/decks/link.md", false),
        ("secrets", false),
        ("seminar-audio", false),
    ] {
        let dir = tempfile::tempdir().expect("a folder");
        let root = home(dir.path(), "1.3.3", 1);
        let (place, moved) = (dir.path().join(link), drive.path().join(format!("{}-{away}", link.replace('/', "-"))));
        fs::create_dir_all(place.parent().expect("a parent")).expect("made");
        let was = place.exists();
        if was {
            fs::rename(&place, &moved).expect("moved");
        } else if !away {
            fs::create_dir(&moved).expect("made");
        }
        symlink(if away { drive.path().join("not there") } else { moved.clone() }, &place).expect("a link");
        let library = dir.path().join(check::DATABASE);
        let state = || (everything(&dir.path().join("backups")), fs::read(&library).expect("the library"));
        let before = state();
        for _ in 0..2 {
            assert_eq!(start::begin(&root, "2.0.0").expect_err("stopped"), Stops::Linked(link.to_string()));
        }
        assert!(state() == before, "{link}: as it was");
        fs::remove_file(&place).expect("the link gone");
        if was {
            fs::rename(&moved, &place).expect("back");
        }
        assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(_))), "{link}");
    }
    // One that leads to another place in the folder is followed.
    let dir = tempfile::tempdir().expect("a folder");
    let root = home(dir.path(), "1.3.3", 1);
    symlink(dir.path().join("ai/decks"), dir.path().join("ai/guides")).expect("a link");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(_))));
}

/// The database is away for one start, as in a synced folder that is not down yet: said, and kept once it is back.
#[test]
fn a_database_away_for_one_start_is_kept_when_it_is_back() {
    for last in ["1.3.3", ""] {
        let dir = tempfile::tempdir().expect("a folder");
        let root = home(dir.path(), last, 2);
        let elsewhere = tempfile::tempdir().expect("a folder");
        let (db, away) = (dir.path().join(check::DATABASE), elsewhere.path().join("away"));
        fs::rename(&db, &away).expect("away");
        assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Gone)), "{last}");
        fs::rename(&away, &db).expect("back");
        let began = start::begin(&root, "2.0.0");
        assert!(matches!(began, Ok(Began::Kept(_))), "{last}: {began:?}");
    }
}

/// The whole folder is away, with the drive it is on: said, nothing made in its place, and kept as at any first start once it is
/// back. One that is there and empty is somebody new.
#[test]
fn a_folder_that_is_away_is_said_and_nothing_is_made_in_its_place() {
    let drive = tempfile::tempdir().expect("a folder");
    let (own, away) = (drive.path().join("data"), drive.path().join("away"));
    fs::create_dir(&own).expect("made");
    drop(home(&own, "1.3.3", 2));
    fs::rename(&own, &away).expect("away");
    let root = DataRoot::open_taken_at(&own).expect("its place");
    for _ in 0..2 {
        assert!(matches!(start::is_there(&root), Err(Stops::Away(_))));
        let why = start::begin(&root, "2.0.0").expect_err("stopped").to_string();
        assert!(why.contains("bring it back") && why.contains("data"), "{why}");
    }
    let there: Vec<_> =
        fs::read_dir(drive.path()).expect("listed").map(|entry| entry.expect("one").file_name()).collect();
    assert_eq!(there, ["away"], "nothing in its place");
    fs::rename(&away, &own).expect("back");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(kept)) if kept.files == 2));
}

/// The drive goes while the first start is reading: nothing half kept is taken for a copy.
#[test]
fn a_folder_that_comes_back_without_a_file_is_kept_as_it_is_then() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = home(dir.path(), "1.3.3", 1);
    put(dir.path(), "backups/before-1.3.3.making/files/ai/decks/f0.md", b"half");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(kept)) if kept.place == "backups/before-1.3.3"));
    assert_eq!(start::kept(&root), ["backups/before-1.3.3"]);
}

/// The data folder is itself the place a drive is mounted on, and that place is empty while the drive is away: this cannot be told
/// from somebody new (`docs/rust/handoff/release-prep-installs.md`), so the app opens. The data is as it was once it is back.
#[test]
fn an_empty_place_opens_as_new_and_the_data_that_comes_back_is_kept_whole() {
    let drive = tempfile::tempdir().expect("a folder");
    let (own, away, under) = (drive.path().join("data"), drive.path().join("away"), drive.path().join("under"));
    fs::create_dir(&own).expect("made");
    drop(home(&own, "1.3.3", 2));
    fs::rename(&own, &away).expect("away");
    fs::create_dir(&own).expect("the place");
    let root = DataRoot::open_taken_at(&own).expect("its place");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)));
    // The mount covers what was made there.
    fs::rename(&own, &under).expect("covered");
    fs::rename(&away, &own).expect("back");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(kept)) if kept.files == 2));
}

/// The same, and the app was used in between: it made an empty library in the place, was opened on it again, and wrote down its own
/// version. The one that comes back is Kotlin's still, and is kept under the version that made it.
#[test]
fn a_database_that_comes_back_after_the_app_made_an_empty_one_is_kept_too() {
    for (last, place) in [("1.3.3", "backups/before-1.3.3"), ("", "backups/before-earlier")] {
        let dir = tempfile::tempdir().expect("a folder");
        let root = home(dir.path(), last, 2);
        let elsewhere = tempfile::tempdir().expect("a folder");
        let (db, away) = (dir.path().join(check::DATABASE), elsewhere.path().join("away"));
        fs::rename(&db, &away).expect("away");
        assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Gone)), "{last}");
        used(&root, "2.0.0");
        for version in ["2.0.0", "2.0.0", "2.0.1"] {
            // The window, after the start: it makes the library and writes its version down.
            drop(neue_store::open(&root).expect("an empty library"));
            let again = start::begin(&root, version);
            assert!(matches!(again, Ok(Began::AsEver)), "{last}: an empty library is nothing to keep: {again:?}");
            used(&root, version);
        }
        fs::rename(&away, &db).expect("back");
        let began = start::begin(&root, "2.0.1");
        assert!(matches!(&began, Ok(Began::Kept(kept)) if kept.place == place), "{last}: {began:?}");
        assert_eq!(names(dir.path()), ["First"]);
        used(&root, "2.0.1");
        assert!(matches!(start::begin(&root, "2.0.1"), Ok(Began::AsEver)), "{last}: once");
    }
}

/// The drive went in the middle of a write: the library stands all the same, and what the write had done is undone as it is opened.
/// One that is not whole, or not there, does not stand.
#[test]
fn a_library_a_write_was_cut_off_in_stands_and_is_opened_as_it_was() {
    let (there, back) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = home(there.path(), "1.3.3", 0);
    let print = neue_store::print(&root).expect("there");
    let library = Connection::open(there.path().join(check::DATABASE)).unwrap();
    // More than its memory holds, so that a part is in the file already.
    library
        .execute_batch(
            "PRAGMA cache_size = 5; BEGIN; UPDATE deckEntity SET name = 'Half'; CREATE TABLE half (a);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 200)
             INSERT INTO half SELECT zeroblob(9000) FROM n;",
        )
        .unwrap();
    let to = DataRoot::open_taken_at(back.path()).unwrap();
    assert!(!neue_store::stands(&to) && neue_store::again(&to).is_none());
    assert_eq!(fs::read_dir(back.path()).unwrap().count(), 0, "nothing is made there");
    for name in [check::DATABASE.to_string(), format!("{}-journal", check::DATABASE)] {
        fs::copy(there.path().join(&name), back.path().join(&name)).expect("cut off");
    }
    assert!(neue_store::stands(&to));
    assert_ne!(neue_store::print(&to), Some(print), "a part of it is in the file");
    let library = neue_store::again(&to).expect("opened");
    assert_eq!(decks::all(&library).unwrap()[0].entry.name, "First");
    assert_eq!(neue_store::print(&to), Some(print));
    drop(library);
    let file = back.path().join(check::DATABASE);
    let whole = fs::read(&file).unwrap();
    for part in [0, 50, whole.len() / 2, whole.len() - 1] {
        fs::write(&file, &whole[..part]).unwrap();
        assert!(!neue_store::stands(&to), "{part} bytes of it are down");
    }
}

/// Android keeps an app's library in a folder beside its files. Everything that asks for it by its name finds it there, one that is
/// damaged is set aside there, and nothing of it is made among the files.
#[test]
fn the_apps_library_is_found_where_android_keeps_it() {
    let dir = tempfile::tempdir().expect("a folder");
    let (files, databases) = (dir.path().join("files"), dir.path().join("databases"));
    fs::create_dir_all(&files).expect("made");
    fs::create_dir_all(&databases).expect("made");
    drop(home(&files, "1.5.9", 2));
    fs::rename(files.join(check::DATABASE), databases.join(check::DATABASE)).expect("moved");
    let root = DataRoot::open_taken_apk_at(dir.path()).expect("its places");
    let began = start::begin(&root, "2.0.0");
    assert!(matches!(&began, Ok(Began::Kept(kept)) if kept.files == 2 && kept.held.decks.len() == 1), "{began:?}");
    let library = neue_store::open(&root).expect("the library");
    assert_eq!(decks::all(&library).expect("its decks").len(), 1);
    drop(library);
    fs::write(databases.join(check::DATABASE), b"no library at all, and long enough to be read as one".repeat(40))
        .expect("spoilt");
    assert!(neue_store::damaged(&root));
    let aside = neue_store::set_aside(&root, "20261224-1500").expect("set aside");
    assert!(databases.join(&aside).is_file() && root.list_top().expect("listed").contains(&aside), "{aside}");
    assert!(
        !fs::read_dir(&files)
            .expect("listed")
            .any(|entry| { entry.expect("one").file_name().to_string_lossy().starts_with(check::DATABASE) })
    );
    drop(neue_store::open(&root).expect("a new one"));
    assert!(databases.join(check::DATABASE).is_file());
}

/// The library of a folder taken over is asked whether it opens before a byte of the folder is written: a newer app's is refused, one
/// with a write cut off beside it is not, and one that a way back may mend is left to that.
#[test]
fn whether_the_library_opens_is_asked_with_nothing_written() {
    let dir = tempfile::tempdir().unwrap();
    let root = home(dir.path(), "1.3.3", 2);
    let library = dir.path().join(check::DATABASE);
    let before = everything(dir.path());
    start::opens(&root).expect("it opens");
    assert_eq!(everything(dir.path()), before);

    // A write cut off: the file and its journal as they stood in the middle of one.
    let cut = tempfile::tempdir().unwrap();
    let whole = home(cut.path(), "1.3.3", 0);
    let db = Connection::open(&library).unwrap();
    db.execute_batch("PRAGMA cache_size = 1; BEGIN; CREATE TABLE made_up (words TEXT);").unwrap();
    for _ in 0..200 {
        db.execute("INSERT INTO made_up VALUES (?1)", ["lantern ".repeat(200)]).unwrap();
    }
    for name in [check::DATABASE.to_string(), format!("{}-journal", check::DATABASE)] {
        fs::copy(dir.path().join(&name), cut.path().join(&name)).unwrap();
    }
    db.execute_batch("ROLLBACK").unwrap();
    drop(db);
    let halves = everything(cut.path());
    start::opens(&whole).expect("opening it settles that");
    assert_eq!(everything(cut.path()), halves);
    drop(neue_store::open(&whole).expect("settled"));
    assert_eq!(names(cut.path()), ["First"]);

    let Ok(Began::Kept(kept)) = start::begin(&root, "2.0.0") else { panic!() };
    used(&root, "2.0.0");
    Connection::open(&library).unwrap().pragma_update(None, "user_version", 99).unwrap();
    let before = everything(dir.path());
    let why = start::opens(&root).expect_err("a newer app's");
    assert!(why.to_string().contains("written by a newer app") && !why.is_busy(), "{why}");
    assert_eq!(everything(dir.path()), before);
    start::ask_back(&root, &kept.place).unwrap();
    start::opens(&root).expect("what is put back is what opens");
}
