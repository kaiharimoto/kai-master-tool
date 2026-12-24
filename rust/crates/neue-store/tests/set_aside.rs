//! A damaged library set aside (B519): the file and its journals together, or nothing at all.

use neue_profile::DataRoot;
use neue_store::{FILE, set_aside};

fn root() -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    root.write(FILE, b"the file").expect("written");
    root.write(&format!("{FILE}-journal"), b"its journal").expect("written");
    (dir, root)
}

/// What a file of the folder holds, or nothing where it is not there.
fn held(root: &DataRoot, name: &str) -> Option<String> {
    root.read(name).ok().map(|bytes| String::from_utf8(bytes).expect("text"))
}

#[test]
fn a_journal_goes_with_its_library_and_is_never_read_into_the_new_one() {
    let (_dir, root) = root();
    let to = set_aside(&root, "2026-12-23").expect("moved");
    assert_eq!(held(&root, &to).as_deref(), Some("the file"));
    assert_eq!(held(&root, &format!("{to}-journal")).as_deref(), Some("its journal"));
    assert_eq!((held(&root, FILE), held(&root, &format!("{FILE}-journal"))), (None, None));
}

/// A name that is taken by what cannot be seen through: a link to nothing.
#[cfg(unix)]
#[test]
fn where_the_library_will_not_go_its_journal_comes_back_to_it() {
    let (dir, root) = root();
    let taken = root.file_path(FILE).expect("its path").with_file_name(format!("{FILE}.damaged-2026-12-23"));
    std::os::unix::fs::symlink(dir.path().join("nothing"), &taken).expect("a link");
    assert!(set_aside(&root, "2026-12-23").is_err());
    assert_eq!(held(&root, FILE).as_deref(), Some("the file"));
    assert_eq!(held(&root, &format!("{FILE}-journal")).as_deref(), Some("its journal"), "never one without the other");
}
