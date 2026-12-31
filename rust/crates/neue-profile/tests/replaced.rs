//! A file read over and over while another thread puts a new one in its place, as the app writes every file: it is whole each time, and
//! it is always there (B1413).

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_profile::DataRoot;

#[test]
fn a_file_is_there_while_another_takes_its_place() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_at(&dir.path().join("preview")).expect("a folder of the preview's own");
    root.write("a.json", &[b'0'; 4_000]).expect("written");
    let path = dir.path().join("preview").join("a.json");
    let done = AtomicBool::new(false);
    let (mut read, mut plain, mut refused) = (0, 0, Vec::new());
    let (at, mut elsewhere) = (fs::canonicalize(&path).expect("there"), Vec::new());
    let replaced = thread::scope(|threads| {
        let writes = threads.spawn(|| {
            let mut n = 0_u32;
            while !done.load(Ordering::SeqCst) {
                n += 1;
                let digit = b'0' + u8::try_from(n % 10).expect("a digit");
                root.write("a.json", &[digit; 4_000]).expect("written");
            }
            n
        });
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(3) {
            // As the system gives it to whoever asks once.
            if let Err(why) = fs::read(&path) {
                refused.push(why.raw_os_error());
            }
            plain += 1;
            match fs::canonicalize(&path) {
                Ok(place) if place == at => {}
                Ok(place) => elsewhere.push(place.parent().expect("a folder").display().to_string()),
                Err(why) => elsewhere.push(format!("{:?}", why.raw_os_error())),
            }
            let said = root.read("a.json");
            if !said.as_ref().is_ok_and(|said| said.len() == 4_000 && said.iter().all(|b| *b == said[0])) {
                done.store(true, Ordering::SeqCst);
                panic!("read {read} times, then: {said:?}");
            }
            read += 1;
        }
        done.store(true, Ordering::SeqCst);
        writes.join().expect("it wrote")
    });
    let mut numbers = refused.clone();
    numbers.sort_unstable();
    numbers.dedup();
    println!("replaced {replaced} times, read {read}; asked once {plain}, refused {}: {numbers:?}", refused.len());
    let many = elsewhere.len();
    elsewhere.sort_unstable();
    elsewhere.dedup();
    println!("said to stand elsewhere {many} times: {elsewhere:?}");
    assert!(replaced > 0 && read > 0);
}

/// Only what is surely not there is none: not what cannot be read or looked at, nor a path the wall refuses (B1422).
#[test]
fn only_what_is_surely_not_there_is_none() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_at(&dir.path().join("preview")).expect("a folder of the preview's own");
    root.create_dir("ai/decks").expect("made");
    root.write("ai/a.md", b"a").expect("written");
    for none in ["b.md", "ai/b.md", "nowhere/b.md", "ai/a.md/b.md", "ai/a.md/b/c.md"] {
        assert!(root.is_none(none), "{none}");
    }
    root.refuse("ai/a.md", 1);
    for there in ["ai/a.md", "ai/decks", "../b.md", "ai//b.md", ""] {
        assert!(!root.is_none(there), "{there:?}");
    }
    assert!(
        root.read("ai/a.md").is_err() && root.read("ai/a.md").is_ok(),
        "refused as often as was asked, by every clone"
    );
    #[cfg(unix)]
    {
        // The wall refuses the very path of a file of two names, so no more is known of it than that.
        fs::hard_link(dir.path().join("preview/ai/a.md"), dir.path().join("second.md")).expect("a second name");
        assert!(root.file_path("ai/a.md").is_err() && !root.is_none("ai/a.md"));
        std::os::unix::fs::symlink(dir.path().join("gone"), dir.path().join("preview/link.md")).expect("a link");
        assert!(!root.is_none("link.md"));
    }
}
