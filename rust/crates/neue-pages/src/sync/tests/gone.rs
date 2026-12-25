//! A device that opens with one of its stores gone or older (`docs/rust/BUGS.md`, B183's kin): nothing is deleted on the others, and
//! nothing they wrote since is undone. What the person deletes is deleted, a whole folder of it too.

use super::*;

/// One file of each kind that lies in a folder of the data folder.
const FILES: [&str; 14] = [
    "ai/MEMORY.md",
    "ai/decks/a.md",
    "ai/playbooks/a.json",
    "ai/evidence/a.json",
    "ai/guides/a.md",
    "ai/sessions/talk.json",
    "custom-art/1.png",
    "present/p1.json",
    "duel/replays/r1.json",
    "duel/combos/a.json",
    "world/w1/world.json",
    "shootout/a/hands.jsonl",
    "deckversions/a/1.json",
    "effects/asked.json",
];

/// The folder a file's whole store lies in.
fn store_of(at: &str) -> &str {
    let mut parts = at.match_indices('/').map(|(i, _)| i);
    let first = parts.next().expect("a folder");
    let two = at.starts_with("ai/") || at.starts_with("duel/");
    &at[..parts.next().filter(|_| two).unwrap_or(first)]
}

/// Two devices that agree on every one of [`FILES`], and on another beside each.
fn agreed() -> Pair {
    let pair = Pair::new();
    for at in FILES {
        pair.desk.write(at, r#"{"made":"up"}"#);
    }
    pair.settle();
    pair
}

fn gone(device: &Device, folder: &str) {
    std::fs::remove_dir_all(device.root.file_path(folder).expect("its place")).expect("gone");
}

#[test]
fn a_store_that_is_gone_here_is_not_deleted_there() {
    let mut deleted = Vec::new();
    for at in FILES {
        for made_again in [false, true] {
            let pair = agreed();
            let folder = store_of(at);
            gone(&pair.desk, folder);
            if made_again {
                // The app makes its folders as it opens.
                pair.desk.root.create_dir(folder).expect("made");
            }
            pair.settle();
            if pair.phone.read(at).is_none() || pair.desk.read(at).is_none() {
                deleted.push((folder, made_again));
            }
        }
    }
    assert!(deleted.is_empty(), "{deleted:?}");
}

#[test]
fn an_older_copy_of_a_store_undoes_nothing_there() {
    let mut undone = Vec::new();
    for at in FILES {
        let pair = agreed();
        let folder = store_of(at);
        let from = pair.desk.root.file_path(folder).expect("its place");
        let kept = pair.desk.dir.path().join("older");
        over_the_switch::copy(&from, &kept, ("", ""));
        pair.phone.write(at, r#"{"made":"up","since":"there"}"#);
        pair.settle();
        gone(&pair.desk, folder);
        over_the_switch::copy(&kept, &from, ("", ""));
        pair.settle();
        if !pair.phone.read(at).is_some_and(|text| text.contains("since")) {
            undone.push(folder);
        }
    }
    assert!(undone.is_empty(), "{undone:?}");
}

/// The webs and Prep lie in the library, whose mark goes with it.
#[test]
fn webs_and_prep_that_went_with_the_library_are_not_deleted_there() {
    for older in [false, true] {
        let pair = Pair::new();
        let web = |name: &str, at: i64| {
            let text = format!(r#"{{"id":"w","name":"{name}","updatedAtEpochMs":{at}}}"#);
            let web = sync::decode::<neue_core::stored::generated::DeckWeb>(&text).expect("a web");
            pair.desk.app.borrow_mut().with(|webs: &mut Webs, app| webs.adopt(app, web));
        };
        web("First", 5);
        pair.settle();
        let library = pair.desk.dir.path().join("data").join(neue_store::FILE);
        let kept = std::fs::read(&library).expect("a copy of it");
        web("Second", 9);
        pair.settle();
        pair.desk.lose_the_library();
        if older {
            pair.desk.app.borrow_mut().library = None;
            std::fs::write(&library, &kept).expect("put back");
            pair.desk.restart();
        }
        pair.settle();
        for device in [&pair.desk, &pair.phone] {
            let names = device
                .app
                .borrow_mut()
                .with(|webs: &mut Webs, _| webs.library().webs.iter().map(|w| w.name.clone()).collect::<Vec<_>>());
            assert_eq!(names, ["Second"], "older {older}: {}", device.name);
        }
    }
}

/// What the person deletes stays deleted: one file, and every file of a store.
#[test]
fn what_is_deleted_by_hand_is_deleted_there() {
    for at in FILES {
        let pair = agreed();
        pair.desk.root.remove_file(at).expect("deleted");
        pair.settle();
        assert_eq!((pair.desk.read(at), pair.phone.read(at)), (None, None), "{at}");
    }
}

/// Gone while a sync runs, and made again empty by its end: that sync agreed nothing for the folder that stands there now. So it is
/// in the first sync that marks, too.
#[test]
fn a_store_that_goes_in_the_middle_of_a_sync_is_met_afresh_by_the_next() {
    for marked in [true, false] {
        let pair = agreed();
        if !marked {
            forget_the_marks(&pair.desk);
        }
        pair.desk.write("ai/decks/b.md", "- made here");
        pair.desk.meanwhile.replace(Some(Box::new(|desk: &Device| {
            gone(desk, "ai/playbooks");
            desk.root.create_dir("ai/playbooks").expect("made");
        })));
        let _ = pair.desk.sync(&pair.place());
        pair.settle();
        for device in [&pair.desk, &pair.phone] {
            assert!(device.read("ai/playbooks/a.json").is_some(), "marked {marked}: {}", device.name);
        }
    }
}

/// As an app before the marks left it.
fn forget_the_marks(device: &Device) {
    device.root.remove_file("sync/folders.json").expect("agreed");
    for at in FILES {
        let _ = device.root.remove_file(&format!("{}/{}", store_of(at), sync::STORE_MARK));
    }
}

/// What was agreed before there were marks holds, so an update brings nothing back that was deleted; and it is marked by the next sync,
/// though nothing is new.
#[test]
fn what_was_agreed_before_there_were_marks_holds() {
    for at in FILES {
        let pair = agreed();
        forget_the_marks(&pair.desk);
        pair.desk.root.remove_file(at).expect("deleted");
        pair.settle();
        assert_eq!(pair.phone.read(at), None, "{at}");
    }
    let pair = agreed();
    forget_the_marks(&pair.desk);
    pair.sync(&pair.desk);
    gone(&pair.desk, "ai/playbooks");
    pair.settle();
    assert!(pair.phone.read("ai/playbooks/a.json").is_some());
}

/// The mark is a folder's on this device: it never travels.
#[test]
fn a_mark_never_travels() {
    let pair = agreed();
    let mark = pair.desk.read("ai/playbooks/.agreed").expect("marked");
    assert_ne!(pair.phone.read("ai/playbooks/.agreed").expect("marked"), mark);
    let sent = pair.everything();
    for word in [mark.as_str(), ".agreed", "folders.json"] {
        assert!(!sent.windows(word.len()).any(|at| at == word.as_bytes()), "{word}");
    }
}

/// Written to between any two of its writes, a sync leaves nothing that a folder that is gone would be deleted by.
#[test]
fn a_mark_that_was_not_written_down_is_no_folders() {
    let pair = agreed();
    // The folder has the new mark, and what is written down the old one: ended in between.
    pair.desk.write("ai/playbooks/.agreed", "another");
    pair.desk.root.remove_file("ai/playbooks/a.json").expect("deleted");
    pair.settle();
    assert!(pair.phone.read("ai/playbooks/a.json").is_some(), "brought back, and not deleted");
    pair.desk.root.remove_file("ai/playbooks/a.json").expect("deleted");
    pair.settle();
    assert_eq!(pair.phone.read("ai/playbooks/a.json"), None, "and from then on a deletion is one");
}
