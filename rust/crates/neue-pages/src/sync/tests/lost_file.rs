//! A file the place has lost, while the lists name it (B1162): whoever has it still sends it again, and nothing else is.

use super::*;
use neue_core::sync::sync_engine::ManifestCache;

/// Where the content of the deck `id`, as `device` has it, lies.
fn blob(pair: &Pair, device: &Device, id: &str) -> std::path::PathBuf {
    let hash = device.holds()[&format!("decks/{id}.json")].clone();
    pair.folder.path().join("NeueMasterTool/blobs").join(hash)
}

/// A device that begins with nothing, and so asks for every file.
fn new_one(pair: &Pair) -> (Device, Result<SyncReport, SyncError>) {
    let tablet = Device::new("Tablet");
    let done = tablet.sync(&pair.place());
    (tablet, done)
}

fn with_two_decks() -> Pair {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.desk.deck("b", "Reed", &[2]);
    pair.settle();
    pair
}

#[test]
fn a_file_the_place_lost_is_sent_again_once_by_one_that_has_it() {
    let pair = with_two_decks();
    let at = blob(&pair, &pair.desk, "a");
    let whole = std::fs::read(&at).expect("there");
    std::fs::remove_file(&at).expect("lost");
    assert!(new_one(&pair).1.is_err_and(|why| why.to_string().contains("is missing from the store")));
    // Whichever comes first sends it, and the other finds it there: nobody has more to say.
    assert_eq!(pair.sync(&pair.phone).sent, 1);
    assert!(pair.sync(&pair.desk).nothing() && pair.sync(&pair.phone).nothing());
    assert_eq!(std::fs::read(&at).expect("there again"), whole);
    let (tablet, done) = new_one(&pair);
    done.expect("it goes on");
    assert_eq!(tablet.decks(), ["Moss", "Reed"]);
}

/// Each file of the folder `from` put in `to` too, where it is not or is another.
fn copied(from: &Path, to: &Path) {
    for folder in ["NeueMasterTool/devices", "NeueMasterTool/blobs"] {
        std::fs::create_dir_all(to.join(folder)).expect("a folder");
        for file in std::fs::read_dir(from.join(folder)).expect("there").flatten() {
            std::fs::copy(file.path(), to.join(folder).join(file.file_name())).expect("copied");
        }
    }
}

#[test]
fn two_devices_that_each_wait_for_the_others_lost_file_do_not_both_stop() {
    let pair = with_two_decks();
    let apart = tempfile::tempdir().expect("a folder");
    copied(pair.folder.path(), apart.path());
    pair.desk.deck("a", "Moss, later", &[1, 2]);
    pair.phone.deck("b", "Reed, later", &[2, 3]);
    pair.sync(&pair.desk);
    // The phone's went out before it saw that.
    pair.phone.sync(&FolderPlace::new(apart.path())).expect("synced");
    let own = memory::on_disk(&pair.phone.root).expect("agreed").device;
    let list = format!("NeueMasterTool/devices/{own}.json");
    std::fs::copy(apart.path().join(&list), pair.folder.path().join(&list)).expect("copied");
    std::fs::remove_file(blob(&pair, &pair.desk, "a")).expect("lost");
    assert!(!blob(&pair, &pair.phone, "b").exists());
    assert!(pair.desk.sync(&pair.place()).is_err(), "the phone's is not there yet");
    pair.sync(&pair.phone);
    pair.settle();
    assert_eq!(pair.desk.decks(), ["Moss, later", "Reed, later"]);
}

/// A place that counts how often it is asked which files it has.
struct Counts(FolderPlace, std::cell::Cell<u32>);

impl SyncStore for Counts {
    fn label(&self) -> String {
        self.0.label()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        self.1.set(self.1.get() + u32::from(folder == "blobs"));
        self.0.list(folder)
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.0.read(name)
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.0.write(name, bytes)
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.0.delete(name)
    }
}

#[test]
fn the_place_is_asked_as_the_app_starts_once_an_hour_and_when_the_person_asks() {
    let pair = with_two_decks();
    let place = Counts(pair.place(), std::cell::Cell::new(0));
    let mut known = ManifestCache::default();
    let asked = |known: &mut ManifestCache, later: i64| {
        NOW.with(|now| now.set(now.get() + later));
        let device = &pair.desk;
        let who = Who {
            switched: false,
            name: device.name,
            root: &device.root,
            version: "1",
            clock: Rc::new(now),
            books: &BookLock::default(),
            meanwhile: &crate::meanwhile::Meanwhile::default(),
        };
        let before = place.1.get();
        run_once(&place, "here", &who, device, Some(known)).0.expect("synced");
        place.1.get() - before
    };
    assert_eq!([0, 180_000, 180_000].map(|later| asked(&mut known, later)), [1, 0, 0]);
    assert_eq!([3_600_000, 180_000].map(|later| asked(&mut known, later)), [1, 0]);
    known.look_again();
    assert_eq!(asked(&mut known, 0), 1);
    assert_eq!(asked(&mut known, -86_400_000), 1, "a clock set back is no hour that never ends");
}

#[test]
fn a_deck_deleted_elsewhere_is_not_sent_again() {
    let pair = with_two_decks();
    let at = blob(&pair, &pair.desk, "a");
    pair.phone.drop_deck("a");
    pair.sync(&pair.phone);
    std::fs::remove_file(&at).expect("lost");
    pair.settle();
    assert!(!at.exists(), "nobody asks for it");
    assert_eq!((pair.desk.decks(), pair.phone.decks()), (vec!["Reed".to_string()], vec!["Reed".to_string()]));
}
