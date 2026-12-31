//! A granted folder as a place (`tree_place.rs`), over a made-up provider of documents: ids that say nothing, names that may
//! be its own, a rename it may not know, and an app that may end between any two things it does.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use neue_core::sync::sync::{SyncError, SyncStore};
use neue_store::folder_place::MOST;
use neue_store::tree_place::{self, Document, Documents, TreePlace};

/// What it is in, its name, and what it holds; a folder holds nothing.
type Held = (String, String, Option<Vec<u8>>);

#[derive(Default)]
struct Provider {
    /// By id.
    all: RefCell<BTreeMap<String, Held>>,
    made: Cell<usize>,
    looked: Cell<usize>,
    cannot_rename: bool,
    /// What it puts after a name it is given.
    adds: &'static str,
    /// How many more things it does before the app has ended.
    lasts: Cell<Option<usize>>,
    large: Cell<bool>,
    /// Whether a file that is written under its own name fails, and leaves half.
    fails: Cell<bool>,
}

impl Provider {
    fn goes_on(&self) -> Result<(), String> {
        match self.lasts.get() {
            Some(0) => Err("it ended".into()),
            Some(n) => {
                self.lasts.set(Some(n - 1));
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn put(&self, parent: &str, name: &str, holds: Option<&str>) -> String {
        self.made.set(self.made.get() + 1);
        let id = format!("doc {}", self.made.get());
        let held = holds.map(|text| text.as_bytes().to_vec());
        self.all.borrow_mut().insert(id.clone(), (parent.into(), name.into(), held));
        id
    }

    fn id(&self, parent: &str, name: &str) -> Option<String> {
        let all = self.all.borrow();
        all.iter().find(|(_, (p, n, _))| p == parent && n == name).map(|(id, _)| id.clone())
    }

    /// What is in the app's folder's `folder`, by name.
    fn holds(&self, folder: &str) -> Vec<(String, String)> {
        let Some(ours) = self.id("root", "NeueMasterTool").and_then(|ours| self.id(&ours, folder)) else {
            return Vec::new();
        };
        let all = self.all.borrow();
        let inside = all.values().filter(|(parent, _, _)| *parent == ours);
        let text =
            |held: &Option<Vec<u8>>| held.as_ref().map_or("a folder".into(), |b| String::from_utf8_lossy(b).into());
        let mut out: Vec<(String, String)> = inside.map(|(_, name, held)| (name.clone(), text(held))).collect();
        out.sort();
        out
    }
}

impl Documents for &Provider {
    fn root(&self) -> Result<String, String> {
        Ok("root".into())
    }
    fn children(&self, id: &str) -> Result<Vec<Document>, String> {
        self.goes_on()?;
        self.looked.set(self.looked.get() + 1);
        let all = self.all.borrow();
        let inside = all.iter().filter(|(_, (parent, _, _))| parent == id);
        Ok(inside
            .map(|(id, (_, name, held))| Document { id: id.clone(), name: name.clone(), folder: held.is_none() })
            .collect())
    }
    fn make(&self, parent: &str, name: &str, folder: bool) -> Result<Document, String> {
        self.goes_on()?;
        let taken = if self.id(parent, name).is_some() { " (1)" } else { "" };
        let name = format!("{name}{taken}{}", self.adds);
        let id = self.put(parent, &name, (!folder).then_some(""));
        Ok(Document { id, name, folder })
    }
    fn read(&self, id: &str, most: u64) -> Result<Option<Vec<u8>>, String> {
        self.goes_on()?;
        assert_eq!(most, MOST);
        if self.large.get() {
            return Ok(None);
        }
        self.all.borrow().get(id).and_then(|(_, _, held)| held.clone()).map(Some).ok_or("no such file".into())
    }
    fn write(&self, id: &str, bytes: &[u8]) -> Result<(), String> {
        let ends = self.goes_on();
        let mut all = self.all.borrow_mut();
        let fails = self.fails.get() && !all[id].1.starts_with('.');
        let ends = if fails { Err("no room".into()) } else { ends };
        // One that ends as it writes leaves half.
        let held = &mut all.get_mut(id).ok_or("no such file")?.2;
        let much = if ends.is_ok() { bytes.len() } else { bytes.len() / 2 };
        *held = Some(bytes[..much].to_vec());
        ends
    }
    fn rename(&self, id: &str, name: &str) -> Result<Document, String> {
        self.goes_on()?;
        if self.cannot_rename {
            return Err("it cannot".into());
        }
        let parent = self.all.borrow().get(id).ok_or("no such file")?.0.clone();
        let taken = if self.id(&parent, name).is_some() { " (1)" } else { "" };
        let mut all = self.all.borrow_mut();
        let (parent, _, held) = all.remove(id).ok_or("no such file")?;
        // Known by another id from now on, as a provider of paths does.
        let (id, name) = (format!("{id} renamed"), format!("{name}{taken}"));
        all.insert(id.clone(), (parent, name.clone(), held));
        Ok(Document { id, name, folder: false })
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        self.goes_on()?;
        self.all.borrow_mut().remove(id).map(drop).ok_or("no such file".into())
    }
}

fn place(provider: &Provider) -> TreePlace<&Provider> {
    TreePlace::new("Phone/Sync".into(), provider)
}

fn said(why: &SyncError) -> String {
    why.to_string()
}

#[test]
fn a_file_is_written_whole_and_read_back() {
    for cannot_rename in [false, true] {
        let provider = Provider { cannot_rename, ..Provider::default() };
        provider.put("root", "holiday.txt", Some("the person's own"));
        let ours = place(&provider);
        assert_eq!(ours.label(), "Phone/Sync");
        assert_eq!(ours.list("devices").expect("nothing yet"), Vec::<String>::new());
        assert_eq!(ours.read("devices/rs-1.json").expect("nothing yet"), None);
        ours.delete("devices/rs-1.json").expect("nothing to delete");
        assert_eq!(provider.all.borrow().len(), 1, "looking makes nothing");
        ours.write("neue-rust-preview.txt", b"the mark").expect("written");
        ours.write("devices/rs-1.json", b"one").expect("written");
        ours.write("devices/rs-1.json", b"two").expect("written over");
        for ours in [ours, place(&provider)] {
            assert_eq!(ours.read("devices/rs-1.json").expect("read"), Some(b"two".to_vec()));
            assert_eq!(ours.read("neue-rust-preview.txt").expect("read"), Some(b"the mark".to_vec()));
            assert_eq!(ours.list("devices").expect("listed"), ["rs-1.json"]);
        }
        assert_eq!(provider.holds("devices"), [("rs-1.json".into(), "two".into())], "nothing is left beside it");
        let devices = provider.id(&provider.id("root", "NeueMasterTool").expect("ours"), "devices").expect("made");
        provider.put(&devices, ".hidden", Some("x"));
        provider.put(&devices, "half.tmp", Some("x"));
        provider.put(&devices, "folder.json", None);
        provider.put(&devices, "b.json", Some("b"));
        let ours = place(&provider);
        assert_eq!(ours.list("devices").expect("listed"), ["b.json", "rs-1.json"]);
        assert_eq!(ours.read("devices/folder.json").expect("no file"), None);
        assert!(ours.write("devices/folder.json", b"x").is_err());
        ours.delete("devices/folder.json").expect("no file of ours");
        ours.delete("devices/rs-1.json").expect("deleted");
        assert_eq!(ours.list("devices").expect("listed"), ["b.json"]);
        assert_eq!(place(&provider).list("devices").expect("listed"), ["b.json"]);
        assert!(provider.id("root", "holiday.txt").is_some());
    }
}

/// The app's own folder granted in place of the one it lies in: the same set is met, and no second one made in it (LATER 66).
#[test]
fn a_folder_that_is_a_set_itself_is_used_as_it_is() {
    let provider = Provider::default();
    provider.put("root", "devices", None);
    let own = place(&provider);
    assert_eq!(own.list("devices").expect("read"), Vec::<String>::new());
    own.write("devices/rs-1.json", b"one").expect("written");
    assert!(provider.id("root", "NeueMasterTool").is_some(), "one with a single name of its is the person's own");
    for (label, both) in [("Phone/Sync/NeueMasterTool", false), ("Phone/Renamed", true)] {
        let provider = Provider::default();
        let devices = provider.put("root", "devices", None);
        provider.put(&devices, "rs-1.json", Some("one"));
        if both {
            provider.put("root", "blobs", None);
        }
        let ours = TreePlace::new(label.into(), &provider);
        assert_eq!(ours.list("devices").expect("read"), ["rs-1.json"], "{label}");
        ours.write("devices/rs-2.json", b"two").expect("written");
        assert_eq!(ours.beside(), None);
        assert!(provider.id(&devices, "rs-2.json").is_some() && provider.id("root", "NeueMasterTool").is_none());
        // Another's second set in it takes only the devices with it that are of that one, or of neither.
        let inner = provider.put("root", "NeueMasterTool", None);
        let theirs = provider.put(&inner, "devices", None);
        provider.put(&theirs, "rs-3.json", Some("three"));
        let of = |device: &str| TreePlace::new(label.into(), &provider).of(device).list("devices").expect("read");
        assert_eq!(of("rs-1"), ["rs-1.json", "rs-2.json"], "{label}");
        assert_eq!(
            (of("rs-3"), of("rs-new"), of("")),
            (vec!["rs-3.json".into()], vec!["rs-3.json".into()], vec!["rs-3.json".into()])
        );
        let beside = |device: &str| TreePlace::new(label.into(), &provider).of(device).beside();
        assert_eq!((beside("rs-1"), beside("rs-3")), (Some("outer"), Some("inner")), "{label}");
        provider.put(&theirs, "rs-1.json", Some("one"));
        assert_eq!(of("rs-1"), ["rs-1.json", "rs-3.json"], "{label}");
    }
}

#[test]
fn a_folder_is_read_once_however_much_is_asked_of_it() {
    let provider = Provider::default();
    let ours = place(&provider);
    for n in 0..40 {
        ours.write(&format!("blobs/{n}"), b"x").expect("written");
        assert_eq!(ours.list("blobs").expect("listed").len(), n + 1, "a blob's name has no kind");
    }
    assert_eq!(provider.looked.get(), 3, "the granted folder, the app's and the blobs'");
}

#[test]
fn an_app_that_ends_anywhere_leaves_no_half_of_a_file_under_its_name() {
    for cannot_rename in [false, true] {
        let mut steps = 0;
        for lasts in 0.. {
            let provider = Provider { cannot_rename, ..Provider::default() };
            place(&provider).write("devices/rs-1.json", b"what was there").expect("written");
            provider.lasts.set(Some(lasts));
            let ours = place(&provider);
            let ended =
                ours.write("blobs/abc", b"a blob").and_then(|()| ours.write("devices/rs-1.json", b"what comes"));
            provider.lasts.set(None);
            let blobs = provider.holds("blobs");
            let blob = blobs.iter().find(|(name, _)| name == "abc").map(|(_, held)| held.as_str());
            let device = provider.holds("devices").into_iter().find(|(name, _)| name == "rs-1.json");
            if cannot_rename {
                // Kotlin's way, where there is no other: what cannot be tidied by an app that ended is left.
                assert!(ended.is_err() || (blob, device.is_some()) == (Some("a blob"), true));
            } else {
                assert!(blob.is_none_or(|held| held == "a blob"), "after {lasts}: {blobs:?}");
                assert!(device.is_none_or(|(_, held)| held == "what was there" || held == "what comes"));
            }
            // The next one makes it good, and leaves nothing beside it.
            let again = place(&provider);
            again.write("blobs/abc", b"a blob").expect("written");
            again.write("devices/rs-1.json", b"what comes").expect("written");
            let whole = [("rs-1.json".to_string(), "what comes".to_string())];
            assert_eq!(provider.holds("devices"), whole, "after {lasts}");
            assert_eq!(provider.holds("blobs"), [("abc".into(), "a blob".into())], "after {lasts}");
            if ended.is_ok() {
                steps = lasts;
                break;
            }
        }
        assert!(steps > 8, "{steps}");
    }
}

#[test]
fn a_provider_that_does_otherwise_is_said_in_words() {
    // One that names a file its own way: what it made is taken away again.
    let provider = Provider { adds: ".bin", ..Provider::default() };
    let why = place(&provider).write("devices/rs-1.json", b"x").expect_err("refused");
    assert!(said(&why).contains("by other names"), "{why}");
    assert!(provider.all.borrow().is_empty());
    // A file that came under the name since it was looked at: nothing is left beside it, and it is not written over.
    let provider = Provider::default();
    let ours = place(&provider);
    ours.write("devices/rs-1.json", b"x").expect("written");
    let folder = provider.id(&provider.id("root", "NeueMasterTool").expect("ours"), "devices").expect("made");
    provider.put(&folder, "rs-2.json", Some("theirs"));
    assert!(ours.write("devices/rs-2.json", b"x").is_err());
    let names = [("rs-1.json".into(), "x".into()), ("rs-2.json".into(), "theirs".into())];
    assert_eq!(provider.holds("devices"), names);
    provider.large.set(true);
    let why = ours.read("devices/rs-1.json").expect_err("refused");
    assert!(said(&why).contains("too large"), "{why}");
    // A grant taken back is no empty folder.
    provider.lasts.set(Some(0));
    for why in [place(&provider).list("devices").map(drop), place(&provider).read("devices/x").map(drop)] {
        assert!(said(&why.expect_err("refused")).contains("Choose it again"));
    }
    let why = ours.read("devices/rs-1.json").expect_err("refused");
    assert_eq!(said(&why), "A file in the folder could not be read: it ended");
    // One that cannot rename, and fails as it writes: what was made for it goes, and what was there stays.
    let provider = Provider { cannot_rename: true, ..Provider::default() };
    let ours = place(&provider);
    ours.write("devices/rs-1.json", b"what was there").expect("written");
    provider.fails.set(true);
    assert!(ours.write("devices/rs-2.json", b"what comes").is_err());
    assert_eq!(provider.holds("devices"), [("rs-1.json".into(), "what was there".into())]);
    provider.fails.set(false);
    ours.write("devices/rs-2.json", b"what comes").expect("written");
    assert_eq!(provider.holds("devices").len(), 2);
    // The app's own folder is a file.
    let provider = Provider::default();
    provider.put("root", "NeueMasterTool", Some("a file"));
    assert!(place(&provider).write("devices/x", b"x").is_err() && provider.all.borrow().len() == 1);
}

#[test]
fn a_folder_is_said_as_the_picker_showed_it() {
    let labels = ["primary:Documents/Sync", "primary:", "1A2B-3C4D:a:b", "msf-12", " "].map(tree_place::label);
    assert_eq!(labels, ["Documents/Sync", "primary:", "a:b", "msf-12", " "]);
}

#[test]
fn no_name_a_stranger_gave_is_asked_for() {
    let provider = Provider::default();
    let ours = place(&provider);
    for name in ["../theirs.txt", "devices/../x", "/x", "devices//x", "", "devices/.x", "a\\b", "a:b", "a\nb"] {
        assert!(ours.read(name).is_err(), "{name:?}");
        assert!(ours.write(name, b"x").is_err(), "{name:?}");
        assert!(ours.delete(name).is_err() && ours.list(name).is_err(), "{name:?}");
    }
    assert_eq!((provider.looked.get(), provider.all.borrow().len()), (0, 0));
}
