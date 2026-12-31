//! A synced folder as a place (`folder_place.rs`), on folders of a test's own.

use std::fs;
use std::path::Path;

use neue_core::sync::sync::SyncStore;
use neue_store::folder_place::{self, FolderPlace};

fn place() -> (tempfile::TempDir, FolderPlace) {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let place = FolderPlace::new(dir.path());
    (dir, place)
}

fn names(folder: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(folder)
        .map(|all| all.map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    out.sort();
    out
}

#[test]
fn a_file_is_written_whole_and_read_back() {
    let (dir, place) = place();
    assert_eq!(place.label(), dir.path().display().to_string());
    assert_eq!(place.list("devices").expect("nothing yet"), Vec::<String>::new());
    assert_eq!(place.read("devices/rs-1.json").expect("nothing yet"), None);
    place.delete("devices/rs-1.json").expect("nothing to delete");
    assert!(names(dir.path()).is_empty(), "looking makes nothing");
    let root = dir.path().join("NeueMasterTool");
    // What a sync cut off left, longer than what comes: it may be another device's, at it now, and is passed by.
    fs::create_dir_all(root.join("devices")).expect("made");
    fs::write(root.join("devices/.rs-1.json.tmp"), "half of a longer one").expect("left");
    place.write("devices/rs-1.json", b"one").expect("written");
    place.write("devices/rs-1.json", b"two").expect("written over");
    assert_eq!(place.read("devices/rs-1.json").expect("read"), Some(b"two".to_vec()));
    assert_eq!(names(&root.join("devices")), [".rs-1.json.tmp", "rs-1.json"], "nothing of its own is left beside it");
    for other in [".hidden", "half.tmp", "b.json"] {
        fs::write(root.join("devices").join(other), "x").expect("written");
    }
    fs::create_dir(root.join("devices/folder.json")).expect("made");
    assert_eq!(place.list("devices").expect("listed"), ["b.json", "rs-1.json"]);
    assert_eq!(place.read("devices/folder.json").expect("no file"), None);
    place.delete("devices/rs-1.json").expect("deleted");
    assert_eq!(place.list("devices").expect("listed"), ["b.json"]);
    place.write("blobs/abc", b"a blob").expect("written");
    assert_eq!(place.list("blobs").expect("listed"), ["abc"], "a blob's name has no kind");
}

/// What is about to be sent lies beside its place, under a name no device reads, until it is put there; what is never put goes with the
/// sync, and what a sync that was ended left goes a day later.
#[test]
fn what_is_written_ahead_is_nobodys_until_it_is_put_in_its_place() {
    let (dir, place) = place();
    assert!(place.near());
    let blobs = dir.path().join("NeueMasterTool/blobs");
    let named = |n: usize| (format!("blobs/{n}"), vec![b'a'; n + 1]);
    place.ahead((0..10).map(named).chain([("../out".to_string(), Vec::new())]).collect());
    assert_eq!(names(&blobs).len(), 10);
    assert!(names(&blobs).iter().all(|name| name.starts_with('.') && name.ends_with(".ahead.tmp")));
    assert_eq!(place.list("blobs").expect("listed"), Vec::<String>::new());
    assert_eq!(place.read("blobs/3").expect("none yet"), None);
    for (name, bytes) in (0..5).map(named) {
        place.write(&name, &bytes).expect("written");
        assert_eq!(place.read(&name).expect("read"), Some(bytes));
    }
    place.write("blobs/5", b"another").expect("written as it is");
    assert_eq!(place.read("blobs/5").expect("read"), Some(b"another".to_vec()));
    place.settle();
    let left = |days: u64, name: &str| {
        let file = fs::File::create(blobs.join(name)).expect("left");
        let ago = std::time::SystemTime::now() - std::time::Duration::from_hours(24 * days + 1);
        file.set_modified(ago).expect("an hour more");
    };
    left(0, ".x.ahead.tmp");
    left(1, ".y.ahead.tmp");
    left(1, ".z.tmp");
    // As the apps before called one, today's and an old one's; and another program's.
    let hash = "0123456789abcdef".repeat(4);
    left(0, ".rs-1.json.tmp");
    left(1, ".rs-2.json.tmp");
    left(1, &format!(".{hash}.tmp"));
    left(1, ".syncthing.rs-1.json.tmp");
    // Nor what only looks like one.
    let near = [format!(".{}.tmp", &hash[1..]), format!(".{}g.tmp", &hash[1..]), "..json.tmp".to_string()];
    for name in &near {
        left(1, name);
    }
    assert_eq!(place.list("blobs").expect("listed"), ["0", "1", "2", "3", "4", "5"]);
    drop(place);
    let mut stay = names(&blobs);
    stay.retain(|name| !near.contains(name));
    assert_eq!(stay.len() + near.len(), names(&blobs).len(), "another's");
    assert_eq!(
        stay,
        [".rs-1.json.tmp", ".syncthing.rs-1.json.tmp", ".x.ahead.tmp", ".z.tmp", "0", "1", "2", "3", "4", "5"]
    );
    // A folder that is gone is not made again.
    let gone = dir.path().join("gone");
    FolderPlace::new(&gone).ahead(vec![named(1)]);
    assert!(!gone.exists());
}

#[test]
fn no_name_leaves_the_folder() {
    let (dir, place) = place();
    fs::write(dir.path().join("theirs.txt"), "theirs").expect("written");
    for name in [
        "../theirs.txt",
        "devices/../../theirs.txt",
        "/etc/hosts",
        "devices//x",
        "",
        "devices/.x",
        "a\\b",
        "c:x",
        "a\nb",
    ] {
        assert!(place.read(name).is_err(), "{name:?}");
        assert!(place.write(name, b"ours").is_err(), "{name:?}");
        assert!(place.delete(name).is_err(), "{name:?}");
        assert!(place.list(name).is_err(), "{name:?}");
    }
    assert_eq!(names(dir.path()), ["theirs.txt"]);
}

#[test]
fn a_folder_that_is_gone_is_an_error_and_is_never_made() {
    let (dir, _) = place();
    let gone = dir.path().join("unplugged");
    let place = FolderPlace::new(&gone);
    for why in [
        place.list("devices").err(),
        place.read("devices/x.json").err(),
        place.write("devices/x.json", b"x").err(),
        place.delete("devices/x.json").err(),
    ] {
        let why = why.expect("an error").to_string();
        assert!(why.starts_with("The sync folder is not there any more."), "{why}");
    }
    assert!(!gone.exists());
}

/// The other device's own set, chosen in place of the folder it lies in, is that set, and no second one is made inside it (LATER 66).
#[test]
fn a_folder_that_is_a_set_itself_is_used_as_it_is() {
    let (dir, place) = place();
    place.write("devices/rs-1.json", b"one").expect("written");
    place.write("blobs/x", b"two").expect("written");
    let set = dir.path().join("NeueMasterTool");
    let other = FolderPlace::new(&set);
    assert_eq!(other.list("devices").expect("read"), ["rs-1.json"]);
    assert_eq!((other.beside(), place.beside()), (None, None));
    other.write("devices/rs-2.json", b"three").expect("written");
    assert_eq!(place.read("devices/rs-2.json").expect("read"), Some(b"three".to_vec()));
    assert_eq!(names(&set), ["blobs", "devices"], "nothing is made inside it");
    // One that has another's set in it already, by an app from before this, goes on as it was: its devices know that one.
    fs::create_dir_all(set.join("NeueMasterTool/devices")).expect("made");
    fs::write(set.join("NeueMasterTool/devices/rs-3.json"), "x").expect("written");
    assert_eq!(FolderPlace::new(&set).list("devices").expect("read"), ["rs-3.json"]);
    // But a device that is among this one's is not taken out of it by another's second set (an older app makes one still), unless it is
    // of that one already.
    let mine = |device: &str| FolderPlace::new(&set).of(device).list("devices").expect("read");
    assert_eq!(mine("rs-1"), ["rs-1.json", "rs-2.json"]);
    assert_eq!(
        (mine("rs-3"), mine("rs-new"), mine("")),
        (vec!["rs-3.json".into()], vec!["rs-3.json".into()], vec!["rs-3.json".into()])
    );
    // That there are two is said, and which of them this device is in, to those who chose the folder around both too.
    let beside = |device: &str| FolderPlace::new(&set).of(device).beside();
    assert_eq!((beside("rs-1"), beside("rs-3"), place.beside()), (Some("outer"), Some("inner"), Some("outer")));
    fs::write(set.join("NeueMasterTool/devices/rs-1.json"), "x").expect("written");
    assert_eq!(beside("rs-1"), Some("inner"));
    assert_eq!(mine("rs-1"), ["rs-1.json", "rs-3.json"]);
    // And a folder of the person's own that only has one of its names is no set.
    let own = tempfile::tempdir().expect("a scratch folder");
    fs::create_dir_all(own.path().join("devices")).expect("made");
    FolderPlace::new(own.path()).write("devices/rs-1.json", b"one").expect("written");
    assert_eq!(names(own.path()), ["NeueMasterTool", "devices"]);
    assert_eq!(FolderPlace::new(own.path()).beside(), None);
    // Nor is one that has no more than the app's name.
    let empty = own.path().join("another/NeueMasterTool");
    fs::create_dir_all(&empty).expect("made");
    FolderPlace::new(&empty).write("devices/rs-1.json", b"one").expect("written");
    assert_eq!(names(&empty), ["NeueMasterTool"]);
}

/// Something that is no file where one goes: it is said, it stays, and no half of what was to be there is left beside it.
#[test]
fn a_folder_in_a_file_s_place_is_said_and_stays() {
    let (dir, place) = place();
    let devices = dir.path().join("NeueMasterTool/devices");
    fs::create_dir_all(devices.join("rs-1.json/inside")).expect("made");
    assert!(place.write("devices/rs-1.json", b"x").is_err());
    assert_eq!(names(&devices), ["rs-1.json"]);
    place.ahead(vec![("devices/rs-1.json".to_string(), b"x".to_vec())]);
    assert!(place.write("devices/rs-1.json", b"x").is_err());
    assert_eq!(names(&devices), ["rs-1.json"]);
    assert!(place.delete("devices/rs-1.json").is_err(), "it is not taken for gone");
    assert!(devices.join("rs-1.json/inside").is_dir());
}

#[test]
fn a_file_is_measured_before_it_is_read() {
    let (dir, place) = place();
    place.write("blobs/x", b"x").expect("written");
    let file = fs::File::options().write(true).open(dir.path().join("NeueMasterTool/blobs/x")).expect("open");
    file.set_len(folder_place::MOST + 1).expect("a hole, which takes no room");
    assert!(place.read("blobs/x").expect_err("too large").to_string().contains("too large"));
}

#[cfg(unix)]
#[test]
fn a_link_leads_nowhere() {
    use std::os::unix::fs::symlink;
    let (dir, place) = place();
    let theirs = tempfile::tempdir().expect("another folder");
    fs::write(theirs.path().join("secret.json"), "secret").expect("written");
    let root = dir.path().join("NeueMasterTool");
    fs::create_dir(&root).expect("made");
    symlink(theirs.path(), root.join("devices")).expect("a link");
    assert!(place.list("devices").is_err());
    assert!(place.read("devices/secret.json").is_err());
    assert!(place.write("devices/new.json", b"x").is_err());
    assert_eq!(names(theirs.path()), ["secret.json"]);
    // A file that is a link is no file, and what is written takes the link's place.
    fs::create_dir(root.join("blobs")).expect("made");
    symlink(theirs.path().join("secret.json"), root.join("blobs/a")).expect("a link");
    symlink(theirs.path().join("secret.json"), root.join("blobs/.a.tmp")).expect("a link");
    assert_eq!((place.list("blobs").expect("listed"), place.read("blobs/a").expect("no file")), (Vec::new(), None));
    place.write("blobs/a", b"ours").expect("written");
    assert_eq!(place.read("blobs/a").expect("read"), Some(b"ours".to_vec()));
    assert_eq!(fs::read(theirs.path().join("secret.json")).expect("theirs"), b"secret");
}

/// Two devices at the same content in one folder, at one moment, as when both keep the same copy of a deck: neither is told that its
/// file could not be saved, and it is there whole (seen on day 5's walk).
#[test]
fn two_devices_put_the_same_file_at_once() {
    let folder = tempfile::tempdir().expect("a folder");
    let bytes = vec![7_u8; 100_000];
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                let place = FolderPlace::new(folder.path());
                for n in 0..60 {
                    place.write(&format!("blobs/{n}"), &bytes).expect("saved");
                    assert_eq!(place.read(&format!("blobs/{n}")).expect("read").as_ref(), Some(&bytes));
                }
            });
        }
    });
    let left = std::fs::read_dir(folder.path().join("NeueMasterTool/blobs")).expect("there").count();
    assert_eq!(left, 60, "nothing half-written is left");
}
