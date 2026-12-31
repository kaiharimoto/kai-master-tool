//! A backup and the question tray: what the person has answered since it was made is not asked again for its sake, and what a yes did on this
//! device is in no backup.

use neue_core::ai::questions::asking::{self, Ask, Held, Here};
use neue_core::ai::questions::doing;
use neue_core::ai::questions::tray::{self, Asker, State, Tray};
use neue_profile::DataRoot;
use neue_store::backup;

const PATH: &str = "ai/questions/d1.json";
const HERE: Here = Here { now: 50, on: "desk", via: "desk" };

fn asked(tray: &Tray, claim: &str) -> (Tray, String) {
    let ask = Ask {
        claim: claim.into(),
        why: "It lost twice.".into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "It goes last.".into(),
        does: None,
        by: Asker { who: "ai".into(), run: String::new(), task: String::new() },
        outside: Vec::new(),
        unlike: String::new(),
    };
    match asking::hold(tray, &ask, 1) {
        Held::New(tray, id) => (tray, id),
        other => panic!("{other:?}"),
    }
}

fn put(root: &DataRoot, path: &str, bytes: &[u8]) {
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
    root.write(path, bytes).expect("written");
}

#[test]
fn a_backup_put_back_asks_nothing_the_person_has_said_no_to_since() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let connection = neue_store::open(&root).expect("the database");
    let write = |tray: &Tray| put(&root, PATH, tray::encode(tray).expect("written").as_bytes());
    let read = || tray::read(std::str::from_utf8(&root.read(PATH).expect("there")).expect("text")).expect("a tray");
    let (tray, one) = asked(&Tray::of("d1"), "The Harbour goes");
    let (then, two) = asked(&tray, "The Moth stays");
    write(&then);
    let record = format!("ai/{}", doing::PATH);
    put(&root, &record, b"{\"taken\":[]}");
    let made = backup::Made { version: "2.0.0", reason: "By hand", device: "Desk", at: 1 };
    let bytes = backup::write(&connection, &root, &made).expect("made");
    let old = backup::read(&bytes).expect("a backup");
    // Since then: a no, and one of the two lost from the file.
    let print = tray.get(&one).expect("there").print();
    write(&asking::answer(&tray, &one, &print, false, "Never.", &HERE).expect("taken"));
    put(&root, &record, b"{\"taken\":[],\"of\":\"now\"}");
    backup::restore(&connection, &root, &old, 77).expect("restored");
    let after = read();
    assert_eq!(after.get(&one).map(tray::Question::state), Some(State::No));
    assert_eq!(after.get(&two).map(tray::Question::state), Some(State::Open), "what the backup had is back");
    assert_eq!(root.read(&record).expect("there"), b"{\"taken\":[],\"of\":\"now\"}", "this device's own");
    // What does not read now is put back as the backup has it, and nothing there is as before.
    put(&root, PATH, b"{");
    backup::restore(&connection, &root, &old, 78).expect("restored");
    assert_eq!(read(), then);
    root.remove_file(PATH).expect("gone");
    backup::restore(&connection, &root, &old, 79).expect("restored");
    assert_eq!(read(), then);
}
