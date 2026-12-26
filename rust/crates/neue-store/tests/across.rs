//! The backups the Kotlin app made on machines in other languages, taken here, and one given back (`AcrossLanguagesTest`): its first
//! test leaves them in the folder `NEUE_ACROSS` names, this one restores each and writes `rust.nmtbackup` beside them, and its second
//! takes that on every one of those machines. Without the folder there is nothing to do.

use std::fs;
use std::path::PathBuf;

use neue_core::json::{self, Element};
use neue_profile::DataRoot;
use neue_store::{backup, decks, prefs};

#[test]
fn a_backup_from_a_machine_in_another_language_is_taken_and_one_given_back() {
    let Some(folder) = std::env::var_os("NEUE_ACROSS").map(PathBuf::from) else { return };
    let mut taken = 0;
    for file in fs::read_dir(&folder).expect("the folder").map(|entry| entry.expect("an entry").path()) {
        if !file.to_string_lossy().ends_with("By hand.nmtbackup") {
            continue;
        }
        let read = backup::read(&fs::read(&file).expect("the file")).expect("a backup");
        let dir = tempfile::tempdir().expect("a temporary folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let connection = neue_store::open(&root).expect("the database");
        let done = backup::restore(&connection, &root, &read, 77).expect("restored");
        assert!(done.left.is_empty(), "{}: left {:?}", file.display(), done.left);
        let deck = decks::by_id(&connection, "across-deck").expect("asked").expect("the deck");
        assert_eq!((deck.entry.name.as_str(), deck.entry.notes.as_str()), ("I\u{15f}\u{131}k \u{130}nci", "1,5"));
        let said = json::to_text(&Element::Object(deck.extended.expect("its payload")));
        assert!(said.contains("1234.5") && said.contains("I\u{11e}DIR \u{131}\u{11f}d\u{131}r"), "{said}");
        let settings = prefs::neue_ui(&connection).expect("read").value;
        assert_eq!(
            (neue_core::kotlin::float_to_string(settings.scale).as_str(), settings.foil.as_str()),
            ("1.15", "across")
        );
        let webs = prefs::webs(&connection).expect("read").value.webs;
        assert_eq!((webs.len(), webs[0].entries[0].share), (1, Some(25)));
        let made = backup::Made { version: "2.0.0", reason: "By hand", device: "Desk", at: 1_798_243_200_000 };
        fs::write(folder.join("rust.nmtbackup"), backup::write(&connection, &root, &made).expect("written"))
            .expect("there");
        taken += 1;
    }
    assert!(taken > 0, "no backup in {}", folder.display());
}
