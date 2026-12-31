//! The person's keys (`secrets.rs`): kept, taken away, and never lost to a file that would not read.

use neue_profile::DataRoot;
use neue_store::secrets::{Seal, Secrets};

fn root() -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    (dir, root)
}

/// Shuts by turning every byte over, and opens nothing that was not shut so.
struct Over;

impl Seal for Over {
    fn shut(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        Ok(std::iter::once(7).chain(plain.iter().map(|b| !b)).collect())
    }
    fn open(&self, kept: &[u8]) -> Result<Vec<u8>, String> {
        match kept.split_first() {
            Some((7, rest)) => Ok(rest.iter().map(|b| !b).collect()),
            _ => Err("not shut here".into()),
        }
    }
}

#[test]
fn a_key_is_kept_and_taken_away() {
    for seal in [false, true] {
        let (_dir, root) = root();
        let made = || Secrets::new(root.clone(), seal.then(|| Box::new(Over) as Box<dyn Seal>));
        let secrets = made();
        assert_eq!((secrets.get("a"), secrets.values()), (None, Vec::new()));
        secrets.put("a", "one \"two\"\n\u{e9}").expect("kept");
        secrets.put("b", "three").expect("kept");
        secrets.put("a", "four").expect("kept again");
        assert_eq!(secrets.put_if("a", "five", |kept| kept == Some("one")), Ok(false));
        assert_eq!(secrets.put_if("c", "six", |kept| kept.is_some()), Ok(false));
        assert_eq!(secrets.put_if("b", "three", |kept| kept == Some("three")), Ok(true));
        let again = made();
        assert_eq!((again.get("a").as_deref(), again.get("b").as_deref()), (Some("four"), Some("three")));
        let mut values = again.values();
        values.sort();
        assert_eq!(values, ["four", "three"]);
        again.remove("a").expect("gone");
        assert_eq!((secrets.get("a"), secrets.get("b").as_deref()), (None, Some("three")));
        let at = if seal { "secrets/credentials.bin" } else { "secrets/credentials.json" };
        let kept = root.read(at).expect("its file");
        assert_eq!(kept.windows(5).any(|part| part == b"three"), !seal);
        // One in the place of another leaves nothing of it.
        secrets.put("a", "seven").expect("kept");
        secrets.put("a", "eight").expect("kept");
        assert_eq!(secrets.put_if("a", "ninth", |kept| kept == Some("eight")), Ok(true));
        assert_eq!(secrets.values().len(), 2);
        let mut kept = root.read(at).expect("its file");
        if seal {
            kept = Over.open(&kept).expect("opened");
        }
        let held = |word: &[u8]| kept.windows(5).filter(|part| *part == word).count();
        assert_eq!((held(b"ninth"), held(b"seven"), held(b"eight"), held(b"three")), (1, 0, 0, 1));
        assert!(!format!("{secrets:?}").contains("three"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let allowed =
                std::fs::metadata(root.file_path(at).expect("its place")).expect("there").permissions().mode();
            assert_eq!(allowed & 0o777, 0o600, "its owner's alone");
        }
    }
}

#[test]
fn a_file_kotlin_wrote_is_read() {
    let (_dir, root) = root();
    root.create_dir("secrets").expect("made");
    root.write("secrets/credentials.json", br#"{"sync:webdav":"word","n":5,"none":null,"list":[1]}"#).expect("written");
    let secrets = Secrets::new(root.clone(), None);
    assert_eq!((secrets.get("sync:webdav").as_deref(), secrets.get("n").as_deref()), (Some("word"), Some("5")));
    assert_eq!((secrets.get("none"), secrets.get("list")), (None, None));
    assert_eq!((secrets.look("n"), secrets.look("none")), (Ok(Some("5".into())), Ok(None)));
    root.write("secrets/credentials.json", b" \n").expect("written");
    secrets.put("a", "one").expect("a blank file is an empty store");
}

#[test]
fn a_file_that_does_not_read_is_never_written_over() {
    let (_dir, root) = root();
    root.create_dir("secrets").expect("made");
    for (seal, at) in [(false, "secrets/credentials.json"), (true, "secrets/credentials.bin")] {
        for broken in [&b"{\"a\":\"on"[..], b"[]", b"\xff\xfe"] {
            root.write(at, broken).expect("written");
            let secrets = Secrets::new(root.clone(), seal.then(|| Box::new(Over) as Box<dyn Seal>));
            assert_eq!((secrets.get("a"), secrets.values()), (None, Vec::new()));
            assert!(secrets.look("a").is_err(), "not known, which is not none");
            for why in [secrets.put("a", "a made-up key"), secrets.remove("a")] {
                assert!(!why.expect_err("refused").contains("made-up"));
            }
            assert_eq!(root.read(at).expect("its file"), broken);
        }
    }
}

#[test]
fn a_folder_that_cannot_be_looked_into_is_not_taken_for_an_empty_one() {
    let (dir, root) = root();
    // Where the folder should be there is something the system will not look into.
    std::fs::write(dir.path().join("data/secrets"), "in the way").expect("written");
    let secrets = Secrets::new(root, None);
    let why = secrets.put("a", "one").expect_err("refused");
    assert!(why.starts_with("The keys file could not be read."), "{why}");
    assert!(secrets.look("a").is_err(), "not known, which is not none");
}

/// The data folder went with its drive: its keys are not known, and are not taken for none.
#[test]
fn keys_that_are_away_with_the_folder_are_not_taken_for_none() {
    let (dir, root) = root();
    let secrets = Secrets::new(root, None);
    secrets.put("a", "one").expect("kept");
    std::fs::rename(dir.path().join("data"), dir.path().join("away")).expect("away");
    assert!(secrets.look("a").is_err() && secrets.look("b").is_err());
    assert!(secrets.put("b", "two").expect_err("refused").starts_with("The keys file could not be read."));
    std::fs::rename(dir.path().join("away"), dir.path().join("data")).expect("back");
    assert_eq!((secrets.get("a").as_deref(), secrets.get("b")), (Some("one"), None));
}

/// Not asked where the tests are root's, whom the system refuses nothing.
#[cfg(unix)]
#[test]
fn a_folder_the_system_will_not_show_is_not_taken_for_one_with_no_keys() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, root) = root();
    let secrets = Secrets::new(root, None);
    secrets.put("a", "one").expect("kept");
    let folder = dir.path().join("data/secrets");
    let may = |mode| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).expect("set");
    may(0o000);
    let refused = std::fs::read_dir(&folder).is_err();
    let (looked, put) = (secrets.look("a"), secrets.put("b", "two"));
    may(0o700);
    if refused {
        assert!(looked.is_err(), "not known, which is not none");
        assert!(put.is_err_and(|why| why.starts_with("The keys file could not be read.")));
    }
    assert_eq!(secrets.get("a").as_deref(), Some("one"), "it is there again");
}

/// Opens nothing any more, and says so.
struct Gone;

impl Seal for Gone {
    fn shut(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        Ok(plain.to_vec())
    }
    fn open(&self, _: &[u8]) -> Result<Vec<u8>, String> {
        Err("no such key".into())
    }
    fn lost(&self, _: &[u8]) -> bool {
        true
    }
}

#[test]
fn a_store_is_begun_anew_only_when_it_can_never_be_read() {
    let (_dir, root) = root();
    let plain = Secrets::new(root.clone(), None);
    plain.put("a", "one").expect("kept");
    assert!(!plain.lost() && !plain.unread() && plain.begin_anew().is_err());
    assert_eq!(plain.get("a").as_deref(), Some("one"));
    root.write("secrets/credentials.json", b"{\"a\":\"on").expect("cut short");
    assert!(plain.lost());
    plain.begin_anew().expect("begun anew");
    assert!(!plain.lost() && plain.values().is_empty());
    plain.put("b", "two").expect("kept");
    // A seal that only refuses now may open later: that is not lost, and neither is a store with nothing in it.
    root.write("secrets/credentials.bin", b"\x01").expect("another's");
    let busy = Secrets::new(root.clone(), Some(Box::new(Over)));
    assert!(busy.unread() && !busy.lost() && busy.begin_anew().is_err());
    let gone = Secrets::new(root.clone(), Some(Box::new(Gone)));
    assert!(gone.lost());
    gone.begin_anew().expect("begun anew");
    assert!(!gone.lost(), "there is nothing left to lose");
    assert_eq!(plain.get("b").as_deref(), Some("two"), "another store's file is not touched");
    // What could not be read is beside it, whole, and one put aside before is never written over.
    assert_eq!(root.read("secrets/credentials.bin.old-1").expect("aside"), b"\x01");
    assert_eq!(root.read("secrets/credentials.json.old-1").expect("aside"), b"{\"a\":\"on");
    root.write("secrets/credentials.json", b"[1]").expect("another's shape");
    plain.begin_anew().expect("begun anew");
    assert_eq!(root.read("secrets/credentials.json.old-1").expect("as it was"), b"{\"a\":\"on");
    assert_eq!(root.read("secrets/credentials.json.old-2").expect("aside"), b"[1]");
}

/// Refuses its first opening, as a system that is busy for a moment, and says of what it is shown whether it could open it.
struct Busy(std::sync::atomic::AtomicBool);

impl Seal for Busy {
    fn shut(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        Over.shut(plain)
    }
    fn open(&self, kept: &[u8]) -> Result<Vec<u8>, String> {
        if self.0.swap(false, std::sync::atomic::Ordering::SeqCst) { Err("busy".into()) } else { Over.open(kept) }
    }
    fn lost(&self, kept: &[u8]) -> bool {
        Over.open(kept).is_err()
    }
}

/// Whether keys are lost is judged of the bytes that did not open, and of a file the system would not give nothing is judged.
#[test]
fn a_file_that_is_refused_for_a_moment_is_never_lost() {
    let (_dir, root) = root();
    let busy = Secrets::new(root.clone(), Some(Box::new(Busy(false.into()))));
    busy.put("a", "one").expect("kept");
    let refusing = Secrets::new(root.clone(), Some(Box::new(Busy(true.into()))));
    assert!(!refusing.lost(), "good bytes, and a refusal of the moment");
    let refusing = Secrets::new(root.clone(), Some(Box::new(Busy(true.into()))));
    assert!(refusing.begin_anew().is_err());
    assert_eq!(refusing.get("a").as_deref(), Some("one"));
    // Bytes that opened and are no store of keys will be none at the next look.
    root.write("secrets/credentials.bin", &Over.shut(b"[]").expect("shut")).expect("written");
    assert!(busy.lost());
}

/// The desk's file, which another program holds for a moment and lets go of: the first reading is refused, and those after are not.
#[cfg(unix)]
#[test]
fn a_file_held_for_the_first_reading_alone_is_not_lost() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, root) = root();
    let plain = Secrets::new(root.clone(), None);
    plain.put("a", "one").expect("kept");
    let path = root.file_path("secrets/credentials.json").expect("a path");
    let allow = |mode| std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).expect("set");
    allow(0o000);
    // An administrator reads it all the same, and there is nothing to try.
    if std::fs::read(&path).is_err() {
        assert!(plain.unread() && !plain.lost() && plain.begin_anew().is_err());
    }
    allow(0o600);
    assert!(!plain.lost());
    assert_eq!(plain.get("a").as_deref(), Some("one"));
}

/// A folder that lets a file be read by its name and will not be listed holds its keys all the same.
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_listed_loses_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, root) = root();
    let secrets = Secrets::new(root.clone(), None);
    secrets.put("a", "one").expect("kept");
    let folder = root.file_path("secrets/credentials.json").expect("its place");
    let folder = folder.parent().expect("its folder").to_path_buf();
    let allow = |mode| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).expect("set");
    for mode in [0o300, 0o000] {
        allow(mode);
        // The administrator, whom nothing is refused, reads it either way; anybody else is told, or keeps both.
        let kept = Secrets::new(root.clone(), None).put("b", "two");
        allow(0o700);
        let after = Secrets::new(root.clone(), None);
        assert_eq!(after.get("a").as_deref(), Some("one"), "{mode:o}");
        assert_eq!(after.get("b").is_some(), kept.is_ok(), "{mode:o}");
        after.remove("b").expect("gone");
    }
}

/// On Windows a keys file another program has open, and shares for reading alone, cannot be replaced: the person is told, every key is
/// as it was, no copy lies beside them, and once the program lets go the key is kept (B1012).
#[cfg(windows)]
#[test]
fn keys_held_by_another_program_are_whole_and_a_new_one_is_not_called_kept() {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let (_dir, root) = root();
    let secrets = Secrets::new(root.clone(), None);
    secrets.put("one", "1").expect("kept");
    let at = root.file_path("secrets/credentials.json").expect("its place");
    let before = std::fs::read(&at).expect("read");
    let held = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&at).expect("held");
    let said = Err("The keys file could not be written.".to_string());
    assert_eq!((secrets.put("two", "2"), secrets.remove("one")), (said.clone(), said));
    assert_eq!((secrets.get("one").as_deref(), secrets.get("two")), (Some("1"), None));
    assert_eq!(std::fs::read(&at).expect("read"), before);
    let there = std::fs::read_dir(at.parent().expect("its folder")).expect("read").count();
    assert_eq!(there, 1, "and no other copy is left");
    // Let go of while the key is being kept, as a virus scanner does: it is tried again, and nobody is told anything.
    let scanner = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(20));
        drop(held);
    });
    secrets.put("two", "2").expect("kept as soon as it is let go");
    scanner.join().expect("let go");
    assert_eq!((secrets.get("one").as_deref(), secrets.get("two").as_deref()), (Some("1"), Some("2")));
}
