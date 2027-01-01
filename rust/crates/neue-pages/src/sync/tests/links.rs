//! B1760: a link, or a file with a second name, in the folders that sync. The app follows neither, so a sync stops before it changes
//! anything, and says what stands where: it was said to be held by another program, which nobody could make let go of it.
#![cfg(unix)]

use std::os::unix::fs::symlink;
use std::path::PathBuf;

use super::{Device, Pair};

const GUIDE: &str = r#"{"title":"Moss","chapters":[{"id":"c","title":"One","summary":"w","sections":[]}]}"#;
const FILES: [(&str, &str); 5] = [
    ("ai/guides/a.book.json", GUIDE),
    ("world/w/files/a.js", "\"one\""),
    ("world/w/files/b.js", "\"two\""),
    ("custom-art/1/own.png", "\"one\""),
    ("duel/rulings.json", "\"one\""),
];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Nowhere,
    Elsewhere,
    Named,
}

/// Two devices that agree on all of [`FILES`], and then `at` of the desk's made what `kind` says: with where the thing itself is now.
fn stands(at: &str, kind: Kind) -> (Pair, PathBuf, PathBuf) {
    let pair = Pair::new();
    for (path, text) in FILES {
        pair.desk.write(path, text);
    }
    pair.settle();
    let here = pair.desk.dir.path().join("data").join(at);
    let real = pair.desk.dir.path().join("elsewhere");
    assert!(here.exists(), "{at}");
    if kind == Kind::Named {
        std::fs::hard_link(&here, &real).expect("a second name");
    } else {
        std::fs::rename(&here, &real).expect("moved");
        let to = if kind == Kind::Nowhere { pair.desk.dir.path().join("nothing") } else { real.clone() };
        symlink(to, &here).expect("a link");
    }
    pair.desk.restart();
    (pair, here, real)
}

fn stops(pair: &Pair) -> String {
    let why = pair.desk.sync(&pair.place()).expect_err("it stops").to_string();
    // The other goes on, and has lost nothing by it.
    pair.sync(&pair.phone);
    for (path, text) in FILES {
        assert!(pair.phone.read(path).is_some(), "{path} {text}: {why}");
    }
    why
}

fn whole(device: &Device) {
    for (path, _) in FILES {
        assert!(device.read(path).is_some(), "{path}");
    }
}

#[test]
fn a_sync_says_which_file_or_folder_is_a_link() {
    let own = ["sync/state.json", "sync/folders.json", "sync"];
    for (at, kind) in own.iter().flat_map(|at| [(at, Kind::Nowhere), (at, Kind::Elsewhere)]) {
        let (pair, here, real) = stands(at, kind);
        let says = format!(
            "Put the file or folder itself back at \u{201c}{at}\u{201d} in the data folder. A link stands in its place, which Neue does not follow, so sync \
             has stopped. Nothing was changed."
        );
        assert_eq!(stops(&pair), says);
        // Done as it says, all is as it was.
        std::fs::remove_file(&here).expect("the link goes");
        std::fs::rename(&real, &here).expect("put back");
        pair.desk.restart();
        pair.settle();
        whole(&pair.desk);
        whole(&pair.phone);
    }
}

#[test]
fn a_sync_says_which_folder_to_put_back() {
    let folders = ["ai", "ai/guides", "world", "world/w", "duel", "custom-art"];
    for (at, kind) in folders.iter().flat_map(|at| [(at, Kind::Nowhere), (at, Kind::Elsewhere)]) {
        let (pair, here, real) = stands(at, kind);
        let why = stops(&pair);
        assert!(
            why.starts_with(&format!("Put the folder \u{201c}{at}\u{201d} back in the data folder.")),
            "{at}: {why}"
        );
        std::fs::remove_file(&here).expect("the link goes");
        std::fs::rename(&real, &here).expect("put back");
        pair.desk.restart();
        pair.settle();
        whole(&pair.desk);
        whole(&pair.phone);
    }
}

#[test]
fn a_sync_says_which_file_has_a_second_name() {
    for at in FILES.map(|(path, _)| path).into_iter().chain(["sync/state.json", "sync/folders.json"]) {
        let (pair, here, _) = stands(at, Kind::Named);
        let says = format!(
            "Put a plain copy in the place of \u{201c}{at}\u{201d} in the data folder. The file there has a second name elsewhere, as programs that save space \
             give it, so sync has stopped. Nothing was changed."
        );
        assert_eq!(stops(&pair), says);
        let copy = pair.desk.dir.path().join("copy");
        std::fs::copy(&here, &copy).expect("a copy");
        std::fs::rename(&copy, &here).expect("in its place");
        pair.desk.restart();
        pair.settle();
        whole(&pair.desk);
        whole(&pair.phone);
    }
}
