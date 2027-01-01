//! A file the place has lost, while the lists name it (B1162): whoever has it still sends it again, and nothing else is.

use super::*;
use neue_core::sync::own_place::OwnPlace;
use neue_core::sync::sync_engine::ManifestCache;
use neue_store::guide_art;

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

/// A place that says how long its files are, as a server does.
struct Long(FolderPlace, std::path::PathBuf);

impl SyncStore for Long {
    fn label(&self) -> String {
        self.0.label()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        self.0.list(folder)
    }
    fn lengths(&self, folder: &str) -> Option<HashMap<String, i64>> {
        let all = std::fs::read_dir(self.1.join("NeueMasterTool").join(folder)).ok()?.flatten();
        let long = |f: std::fs::DirEntry| {
            let length = i64::try_from(f.metadata().expect("there").len()).expect("a length");
            (f.file_name().into_string().expect("a name"), length)
        };
        Some(all.map(long).collect())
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

/// Some servers keep the half of a file whose line went on its way up. Behind the wall every sync goes through, it was taken for the
/// whole of it, and every other device stopped there for good.
#[test]
fn a_file_that_stands_there_short_is_sent_again_before_and_after_it_was_agreed() {
    let pair = with_two_decks();
    let long = Long(pair.place(), pair.folder.path().to_path_buf());
    let sync = |device: &Device| device.sync(&OwnPlace::met(&long).expect("its own"));
    // It went up in part as this device sent it, and nothing was agreed.
    pair.desk.deck("c", "Fern", &[3]);
    let fern = blob(&pair, &pair.desk, "c");
    std::fs::write(&fern, b"{").expect("cut");
    sync(&pair.desk).expect("synced");
    assert_ne!(std::fs::read(&fern).expect("there"), b"{");
    sync(&pair.phone).expect("nothing stops it");
    // A version before this one agreed it as it stood.
    let moss = blob(&pair, &pair.desk, "a");
    let whole = std::fs::read(&moss).expect("there");
    std::fs::write(&moss, &whole[..1]).expect("cut");
    let tablet = Device::new("Tablet");
    assert!(sync(&tablet).is_err_and(|why| why.to_string().contains("did not arrive whole")));
    assert_eq!(sync(&pair.desk).expect("synced").sent, 1);
    assert_eq!(std::fs::read(&moss).expect("there"), whole);
    assert!(sync(&pair.desk).expect("synced").nothing(), "once");
    sync(&tablet).expect("it goes on");
    assert_eq!(tablet.decks(), ["Fern", "Moss", "Reed"]);
}

#[test]
fn a_guides_artwork_that_stands_there_short_is_sent_again_by_who_has_it() {
    let pair = Pair::new();
    let root = &pair.desk.root;
    let id = guide_art::install(root, b"<p>A made-up cover</p>", "cover.html").expect("taken");
    root.create_dir("ai/guides").expect("made");
    let home = format!(r#"{{"enabled":true,"artwork":"custom","assetId":"{id}"}}"#);
    let text = format!(r#"{{"deckId":"d1","title":"A guide","home":{home}}}"#);
    root.write("ai/guides/d1.book.json", text.as_bytes()).expect("written");
    let long = Long(pair.place(), pair.folder.path().to_path_buf());
    let sync = |device: &Device| device.sync(&OwnPlace::met(&long).expect("its own")).expect("synced");
    sync(&pair.desk);
    let at = pair.folder.path().join("NeueMasterTool/blobs").join(&id);
    let whole = std::fs::read(&at).expect("sent");
    std::fs::write(&at, &whole[..whole.len() / 2]).expect("cut");
    sync(&pair.phone);
    assert!(!guide_art::installed(&pair.phone.root, &id));
    sync(&pair.desk);
    assert_eq!(std::fs::read(&at).expect("there"), whole);
    sync(&pair.phone);
    assert!(guide_art::installed(&pair.phone.root, &id));
}
