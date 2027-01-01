//! B1599: a drive that has no full wait, as a Mac's over the network, is written to all the same.

use std::fs;
use std::path::Path;

/// Every file the app waits for goes through the one door.
#[test]
fn nothing_waits_for_the_disk_but_by_the_door() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates");
    let (mut folders, mut read, mut found) = (vec![crates.to_path_buf()], 0, Vec::new());
    while let Some(folder) = folders.pop() {
        for one in fs::read_dir(&folder).expect("a folder").map(|one| one.expect("one").path()) {
            if one.is_dir() {
                // What ships is under `src`: a test may ask the system itself.
                if one.file_name().is_none_or(|name| name != "tests" && name != "target") {
                    folders.push(one);
                }
            } else if one.extension().is_some_and(|kind| kind == "rs") {
                read += 1;
                let text = fs::read_to_string(&one).expect("text");
                if [".sync_all(", ".sync_data(", "::sync_all", "::sync_data"].iter().any(|word| text.contains(word)) {
                    found.push(one.strip_prefix(crates).expect("inside").to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    assert!(read > 500, "the crates were looked through: {read}");
    assert_eq!(found, ["neue-profile/src/settled.rs"]);
}

#[cfg(unix)]
#[test]
fn a_drive_without_the_full_wait_is_written_to_and_one_that_fails_is_not() {
    use neue_profile::{DataRoot, refusing, together};
    use rustix::io::Errno;

    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_at(&dir.path().join("preview")).expect("a folder of the preview's own");
    for (n, why) in [Errno::NOTSUP, Errno::OPNOTSUPP, Errno::INVAL, Errno::NOTTY].into_iter().enumerate() {
        let (file, beside) = (format!("{n}.json"), dir.path().join(format!("{n}")));
        refusing(why.raw_os_error(), || {
            root.write(&file, b"a").expect("written");
            root.append_line(&file, b"b\n").expect("a line more");
            root.put_in_place(&file, "last.json").expect("put in its place");
            together::written(&beside, b"c").expect("the sync folder's");
        });
        assert_eq!(root.read("last.json").expect("read"), b"a\nb\n");
        assert_eq!(fs::read(&beside).expect("read"), b"c");
    }
    for why in [Errno::IO, Errno::NOSPC, Errno::DQUOT, Errno::ROFS] {
        let beside = dir.path().join("failed");
        refusing(why.raw_os_error(), || {
            assert!(root.write("failed.json", b"a").is_err(), "{why}");
            assert!(together::written(&beside, b"a").is_err(), "{why}");
        });
        assert!(root.is_none("failed.json") && !beside.exists(), "{why}: nothing is left");
    }
    root.write("after.json", b"a").expect("only while it was asked to");
}
