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
    // What a sync cut off left, longer than what comes.
    fs::create_dir_all(root.join("devices")).expect("made");
    fs::write(root.join("devices/.rs-1.json.tmp"), "half of a longer one").expect("left");
    place.write("devices/rs-1.json", b"one").expect("written");
    place.write("devices/rs-1.json", b"two").expect("written over");
    assert_eq!(place.read("devices/rs-1.json").expect("read"), Some(b"two".to_vec()));
    assert_eq!(names(&root.join("devices")), ["rs-1.json"], "nothing is left beside it");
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
