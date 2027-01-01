//! The wall round a synced place (`sync/own_place.rs`), on made-up places: one a Kotlin app has used is left as it was.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use neue_core::sync::own_place::{self, OwnPlace};
use neue_core::sync::sync::{SyncError, SyncStore};

/// A place in memory, and every name written there.
#[derive(Default)]
struct Place {
    files: RefCell<BTreeMap<String, Vec<u8>>>,
    wrote: RefCell<Vec<String>>,
}

impl Place {
    fn of(names: &[&str]) -> Self {
        let place = Self::default();
        for name in names {
            place.files.borrow_mut().insert((*name).to_string(), b"theirs".to_vec());
        }
        place
    }
}

impl SyncStore for Place {
    fn label(&self) -> String {
        "Here".into()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        let within = format!("{folder}/");
        Ok(self.files.borrow().keys().filter_map(|n| n.strip_prefix(&within)).map(str::to_string).collect())
    }
    fn lengths(&self, folder: &str) -> Option<HashMap<String, i64>> {
        let within = format!("{folder}/");
        let long = |(n, b): (&String, &Vec<u8>)| {
            Some((n.strip_prefix(&within)?.to_string(), i64::try_from(b.len()).expect("a length")))
        };
        Some(self.files.borrow().iter().filter_map(long).collect())
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        Ok(self.files.borrow().get(name).cloned())
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.wrote.borrow_mut().push(name.to_string());
        self.files.borrow_mut().insert(name.to_string(), bytes.to_vec());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.files.borrow_mut().remove(name);
        Ok(())
    }
}

fn hash(of: char) -> String {
    format!("blobs/{}", String::from(of).repeat(64))
}

#[test]
fn a_place_kotlin_has_used_is_refused_and_nothing_is_written() {
    let (blob, ours) = (hash('a'), format!("devices/{}one.json", own_place::DEVICE));
    for names in [
        vec!["devices/d1234567.json"],
        vec![&blob],
        vec!["devices/d1234567.json", &ours, own_place::MARK],
        vec![own_place::MARK, "devices/phone.json"],
    ] {
        let place = Place::of(&names);
        let why = OwnPlace::met(&place).err().expect("refused").to_string();
        assert!(why.starts_with("Neue already syncs here") && why.contains("Nothing was changed."), "{why}");
        assert!(place.wrote.borrow().is_empty(), "{names:?}: {:?}", place.wrote.borrow());
    }
}

#[test]
fn an_empty_place_is_marked_and_a_marked_one_is_only_read() {
    let place = Place::of(&["devices/desktop.ini"]);
    let met = OwnPlace::met(&place).expect("empty");
    assert_eq!(
        (met.label(), met.list("devices").expect("read")),
        ("Here".to_string(), vec!["desktop.ini".to_string()])
    );
    drop(met);
    assert_eq!(*place.wrote.borrow(), [own_place::MARK]);
    place.files.borrow_mut().insert(hash('b'), Vec::new());
    OwnPlace::met(&place).expect("the preview's own");
    assert_eq!(place.wrote.borrow().len(), 1);
    // Another preview's list came before its mark: a folder's app brings files in any order.
    let ours = format!("devices/{}two.json", own_place::DEVICE);
    let early = Place::of(&[&ours, &hash('c')]);
    OwnPlace::met(&early).expect("a preview's");
    assert_eq!(*early.wrote.borrow(), [own_place::MARK]);
}

#[test]
fn a_kotlin_app_that_joins_in_the_middle_is_told_nothing() {
    let place = Place::default();
    let met = OwnPlace::met(&place).expect("empty");
    met.write(&hash('d'), b"x").expect("a content");
    place.files.borrow_mut().insert("devices/d7654321.json".into(), Vec::new());
    let list = format!("devices/{}one.json", own_place::DEVICE);
    assert!(met.write(&list, b"{}").expect_err("refused").to_string().starts_with("Neue already syncs here"));
    assert!(!place.files.borrow().contains_key(&list));
    // The first look is handed on once, and the next is a look of its own.
    assert_eq!(met.list("devices").expect("read"), Vec::<String>::new());
    assert_eq!(met.list("devices").expect("read"), ["d7654321.json"]);
}

#[test]
fn only_what_a_sync_writes_is_written_and_nothing_is_deleted() {
    let place = Place::default();
    let met = OwnPlace::met(&place).expect("empty");
    let odd = format!("blobs/{}", "g".repeat(64));
    let up = format!("devices/{}../../x.json", own_place::DEVICE);
    for name in [
        "devices/d1.json",
        "blobs/short",
        "blobs/../x",
        "x",
        own_place::MARK,
        &up,
        "blobs/abc",
        &odd,
        "devices/rs-1.txt",
    ] {
        assert!(matches!(met.write(name, b""), Err(SyncError::Fault(_))), "{name}");
    }
    met.write("devices/rs-1.json", b"{}").expect("its own list");
    assert!(met.delete("devices/rs-1.json").is_err());
    assert_eq!(met.read("devices/rs-1.json").expect("read"), Some(b"{}".to_vec()));
    assert_eq!(met.stamps("devices").expect("read"), None);
}

/// How long a file is there is all that tells one cut off as it was sent from a whole one.
#[test]
fn how_long_its_files_are_is_handed_on() {
    let place = Place::default();
    let met = OwnPlace::met(&place).expect("empty");
    met.write(&hash('d'), b"four").expect("a content");
    assert_eq!(met.lengths("blobs"), Some(HashMap::from([("d".repeat(64), 4)])));
}
