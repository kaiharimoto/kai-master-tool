//! A device that opens with one of its stores gone or older (`docs/rust/BUGS.md`, B183's kin): nothing is deleted on the others, and
//! nothing they wrote since is undone. What the person deletes is deleted, a whole folder of it too.

use super::*;

/// One file of each kind that lies in a folder of the data folder.
const FILES: [&str; 15] = [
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
    "ai/rules/a.json",
];

/// The folder a file's whole store lies in.
fn store_of(at: &str) -> &str {
    let mut parts = at.match_indices('/').map(|(i, _)| i);
    let first = parts.next().expect("a folder");
    let two = at.starts_with("ai/") || at.starts_with("duel/");
    &at[..parts.next().filter(|_| two).unwrap_or(first)]
}

/// What stands at `at`, saying `word`: a document that reads, where one that does not would wait.
fn made(at: &str, word: &str) -> String {
    match at {
        "ai/playbooks/a.json" => {
            format!(r#"{{"deckId":"a","entries":[{{"id":"p-1","kind":"PRINCIPLE","title":"{word}"}}]}}"#)
        }
        "ai/evidence/a.json" => format!(r#"[{{"entry":"{word}"}}]"#),
        // As the app writes one: what is newer says when.
        "ai/rules/a.json" => {
            let when = if word == "up" { 1 } else { 2 };
            format!(r#"{{"reminders":{{"r-1":{{"words":"{word}","when":{when}}}}},"rules":{{}}}}"#)
        }
        _ => format!(r#"{{"made":"{word}"}}"#),
    }
}

/// Two devices that agree on every one of [`FILES`], and on another beside each.
fn agreed() -> Pair {
    let pair = Pair::new();
    for at in FILES {
        pair.desk.write(at, &made(at, "up"));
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

/// B1100. They counted as none, and a store that was gone at that same start, made anew and empty by the app, passed for one emptied by
/// hand.
#[test]
fn marks_that_do_not_read_delete_nothing_there() {
    let damaged = ["", "{\"ai\":\"", "\0\0\0", "[]"];
    let mut deleted = Vec::new();
    for (i, at) in FILES.into_iter().enumerate() {
        for made_again in [false, true] {
            let pair = agreed();
            pair.desk.write("sync/folders.json", damaged[i % damaged.len()]);
            gone(&pair.desk, store_of(at));
            if made_again {
                pair.desk.root.create_dir(store_of(at)).expect("made");
            }
            pair.settle();
            if FILES.into_iter().any(|at| pair.phone.read(at).is_none() || pair.desk.read(at).is_none()) {
                deleted.push((at, made_again));
            }
            // They are written down again, and what is deleted by hand from then on is deleted.
            pair.desk.root.remove_file(at).expect("deleted");
            pair.settle();
            assert_eq!((pair.desk.read(at), pair.phone.read(at)), (None, None), "{at}");
        }
    }
    assert!(deleted.is_empty(), "{deleted:?}");
}

/// The marks alone damaged, and every folder as it was: what was changed and deleted since on either device goes as it does with whole ones.
#[test]
fn damaged_marks_alone_change_nothing() {
    let went = |damaged: bool, at: &'static str| {
        ["", "since here", "since there"].map(|word| {
            let pair = agreed();
            if damaged {
                pair.desk.write("sync/folders.json", "\0\0\0");
            }
            let (deleted, kept) = FILES.into_iter().partition::<Vec<_>, _>(|file| *file == at);
            match word {
                "" => pair.desk.root.remove_file(deleted[0]).expect("deleted here"),
                "since here" => pair.desk.write(at, &made(at, word)),
                _ => pair.phone.write(at, &made(at, word)),
            }
            // Beside it, another is deleted there.
            pair.phone.root.remove_file(kept[0]).expect("deleted there");
            pair.settle();
            [&pair.desk, &pair.phone].map(|device| FILES.map(|at| device.read(at)))
        })
    };
    for at in FILES {
        let whole = went(false, at);
        assert_eq!(went(true, at), whole, "{at}");
        assert!(
            whole[1].iter().flatten().any(|text| text.as_ref().is_some_and(|text| text.contains("since here"))),
            "{at}"
        );
    }
}

/// Held for a moment, the sync does not begin, and what the person emptied meanwhile is told on once they read again.
#[test]
fn marks_that_are_held_stop_the_sync_and_an_emptied_folder_is_still_told_on() {
    let pair = agreed();
    let was = pair.desk.read("sync/folders.json").expect("agreed");
    // What cannot be read is a folder here: a test holds no file as another program does.
    pair.desk.root.remove_file("sync/folders.json").expect("away");
    pair.desk.root.create_dir("sync/folders.json").expect("in its place");
    pair.desk.root.remove_file("ai/playbooks/a.json").expect("emptied");
    let Err(SyncError::Said(why)) = pair.desk.sync(&pair.place()) else { panic!("it does not begin") };
    assert_eq!(why, super::super::stores::HELD);
    pair.sync(&pair.phone);
    assert!(pair.phone.read("ai/playbooks/a.json").is_some());
    gone(&pair.desk, "sync/folders.json");
    pair.desk.write("sync/folders.json", &was);
    pair.settle();
    for at in FILES {
        assert_eq!(pair.phone.read(at).is_some(), at != "ai/playbooks/a.json", "{at}");
    }
}

/// Whatever a sync goes by is held for a moment: it ends there with nothing written, and an edit made here before it is told on once that
/// reads again (B1417).
#[test]
fn what_a_sync_goes_by_held_stops_it_and_an_edit_here_is_still_told_on() {
    let at = "duel/replays/r1.json";
    let mark = format!("{}/{}", store_of(at), neue_profile::STORE_MARK);
    let own = ["state.json", "place.txt", "library.txt", "aside.txt", "lists.txt", "seen.json"]
        .map(|name| format!("sync/{name}"));
    for held in own.iter().chain([&mark]) {
        let pair = agreed();
        if pair.desk.read(held).is_none() {
            pair.desk.write(held, "");
        }
        pair.desk.write(at, &made(at, "edited"));
        pair.desk.root.refuse(held, u32::MAX);
        let was = |file: &str| std::fs::read(pair.desk.root.file_path(file).expect("its place")).ok();
        let before = [held, "sync/state.json", "sync/library.txt", "sync/folders.json"].map(was);
        let ended = pair.desk.sync(&pair.place());
        assert!(
            matches!(&ended, Err(SyncError::Said(why)) if why == super::super::stores::HELD),
            "{held}: {}",
            ended.map_or_else(|why| why.to_string(), |_| "it went on".to_string())
        );
        assert!([held, "sync/state.json", "sync/library.txt", "sync/folders.json"].map(was) == before, "{held}");
        pair.desk.root.refuse(held, 0);
        pair.settle();
        for device in [&pair.desk, &pair.phone] {
            assert_eq!(device.read(at), Some(made(at, "edited")), "{held}: {}", device.name);
        }
    }
}

/// The same held at any later look a sync takes at it, to its very end: whatever it had done by then, what is edited, deleted and put
/// back here after it is told on.
#[test]
fn what_a_sync_goes_by_held_as_it_ends_loses_nothing_after_it() {
    let (mine, came, went) = ("duel/replays/r1.json", "ai/decks/a.md", "duel/combos/a.json");
    let mark = format!("{}/{}", store_of(mine), neue_profile::STORE_MARK);
    let sync = ["state.json", "place.txt", "library.txt", "taken.jsonl", "lists.txt", "folders.json"];
    let own = sync.iter().map(|name| format!("sync/{name}")).chain([mark]);
    for held in own {
        let mut ended = 0;
        for looks in 0..12 {
            let pair = agreed();
            pair.desk.write(mine, &made(mine, "one"));
            pair.phone.write(came, "- one there");
            pair.phone.root.remove_file(went).expect("deleted there");
            pair.sync(&pair.phone);
            pair.desk.root.refuse_after(&held, looks, u32::MAX);
            ended += usize::from(pair.desk.sync(&pair.place()).is_err());
            pair.desk.root.refuse(&held, 0);
            pair.desk.write(mine, &made(mine, "two"));
            pair.desk.write(came, "- two here");
            pair.desk.root.remove_file("ai/playbooks/a.json").expect("deleted");
            pair.desk.write(went, &made(went, "back"));
            pair.settle();
            for device in [&pair.desk, &pair.phone] {
                let at = format!("{held} after {looks}: {}", device.name);
                assert_eq!(device.read(mine), Some(made(mine, "two")), "{at}");
                assert!(device.read(came).is_some_and(|text| text.contains("two here")), "{at}");
                assert_eq!(device.read("ai/playbooks/a.json"), None, "{at}");
                assert_eq!(device.read(went), Some(made(went, "back")), "{at}");
            }
        }
        assert!(ended > 0 || held.ends_with("lists.txt") || held.ends_with("taken.jsonl"), "{held}: never held");
    }
}

/// A place of which nothing can be said for a moment, as Windows refuses a path, is not one with nothing in it: what a sync goes by there
/// stops it, and is never let go of (B1417).
#[test]
fn a_place_nothing_can_be_said_of_is_not_an_empty_one() {
    use super::super::{items, memory, shelf::Shelf, stores::Stores};
    let pair = agreed();
    let root = &pair.desk.root;
    pair.desk.write("sync/shelf.json", "{}");
    let agreed = memory::on_disk(root).expect("a state").items;
    let app = pair.desk.app.borrow();
    let library = app.library.as_deref().expect("a library");
    let mut empty = Vec::new();
    let mut holds = |place: &str, asks: &dyn Fn() -> bool| {
        assert!(asks(), "{place}: as it is");
        root.refuse_place(place, true);
        let went = asks();
        root.refuse_place(place, false);
        if went {
            empty.push(place.to_string());
        }
    };
    holds("sync/shelf.json", &|| Shelf::read(root).is_ok());
    holds("backups/unread", &|| memory::aside(root).is_ok());
    for folder in ["ai", "duel", "duel/replays", "present"] {
        holds(folder, &|| Stores::begin(root, &agreed).is_ok());
    }
    root.refuse_place("duel/replays/r1.json", true);
    if !items::is_here(root, library, "duel/replays/r1.json") {
        empty.push("duel/replays/r1.json".to_string());
    }
    assert!(empty.is_empty(), "taken for places with nothing in them: {empty:?}");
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
        pair.phone.write(at, &made(at, "since there"));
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
        let _ = device.root.remove_file(&format!("{}/{}", store_of(at), neue_profile::STORE_MARK));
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

/// Every file of `pair`'s desk edited, and both synced: whether each edit is on both.
fn edits_stay(pair: &Pair, when: &str) {
    for at in FILES {
        pair.desk.write(at, &made(at, "since here"));
    }
    pair.settle();
    for device in [&pair.desk, &pair.phone] {
        let gone: Vec<&str> =
            FILES.into_iter().filter(|at| !device.read(at).is_some_and(|text| text.contains("since"))).collect();
        assert!(gone.is_empty(), "{when}, {}: {gone:?}", device.name);
    }
}

/// While a folder is marked anew it is known by both marks: ended anywhere in between, what is edited since is not given up for what the
/// place has. The next sync leaves it one.
#[test]
fn ended_while_the_folders_are_marked_an_edit_stays() {
    for marked in [false, true] {
        let pair = agreed();
        let was = pair.desk.read("sync/folders.json").expect("agreed");
        let mut both = sync::decode::<neue_core::kotlinx::Map<String, String>>(&was).expect("marks");
        for (folder, mark) in &mut both.0 {
            if marked {
                pair.desk.write(&format!("{folder}/.agreed"), "next");
            }
            *mark = format!("{mark} next");
        }
        pair.desk.write("sync/folders.json", &sync::encode(&both).expect("written"));
        edits_stay(&pair, if marked { "marked" } else { "not marked yet" });
        let now = pair.desk.read("sync/folders.json").expect("agreed");
        let now = sync::decode::<neue_core::kotlinx::Map<String, String>>(&now).expect("marks");
        assert!(now.0.iter().all(|(_, mark)| !mark.contains(' ') && mark != "next"), "{now:?}");
    }
}

/// A folder no mark can be put in (a full disk) keeps the one it has; one that has none is as one from before the marks.
#[test]
fn a_folder_that_cannot_be_marked_keeps_what_is_edited_in_it() {
    for before in [true, false] {
        let pair = agreed();
        if !before {
            forget_the_marks(&pair.desk);
        }
        let root = &pair.desk.root;
        let items = memory::on_disk(root).expect("agreed").items;
        let stores = super::super::stores::Stores::begin(root, &items).expect("begun");
        // Each has something new, and none can be marked.
        stores.write(root, &neue_core::kotlinx::Map(Vec::new()), &items, false, |_, _, _| false).expect("written");
        edits_stay(&pair, if before { "marked before" } else { "never marked" });
        gone(&pair.desk, "ai/playbooks");
        pair.settle();
        assert!(pair.phone.read("ai/playbooks/a.json").is_some(), "and it is known when it is gone");
    }
}

/// The library's mark the same: ended before it has the new one, what was agreed holds.
#[test]
fn ended_before_the_library_is_marked_an_edit_stays() {
    let pair = agreed();
    pair.desk.deck("a", "Moss", &[1]);
    pair.desk.unmarkable.set(true);
    assert!(pair.desk.sync(&pair.place()).is_err());
    assert_eq!(pair.desk.read("sync/library.txt").expect("marks").lines().count(), 2);
    pair.desk.unmarkable.set(false);
    edits_stay(&pair, "the library");
    assert_eq!(pair.desk.read("sync/library.txt").expect("a mark").lines().count(), 1);
    pair.desk.lose_the_library();
    pair.settle();
    assert_eq!(pair.phone.decks(), ["Moss"], "and a library that is gone deletes nothing");
}

/// Ended before the library was marked, and nothing new since: it is marked all the same, so that a copy of it put back later is known for
/// an older one.
#[test]
fn a_quiet_sync_finishes_the_librarys_mark() {
    let pair = agreed();
    let library = pair.desk.dir.path().join("data").join(neue_store::FILE);
    let kept = std::fs::read(&library).expect("a copy of it");
    pair.desk.deck("a", "Moss", &[1]);
    pair.desk.unmarkable.set(true);
    assert!(pair.desk.sync(&pair.place()).is_err());
    pair.desk.unmarkable.set(false);
    pair.settle();
    assert_eq!(pair.desk.read("sync/library.txt").expect("a mark").lines().count(), 1);
    pair.desk.app.borrow_mut().library = None;
    std::fs::write(&library, kept).expect("put back");
    pair.desk.restart();
    pair.settle();
    assert_eq!((pair.phone.decks(), pair.desk.decks()), (vec!["Moss".into()], vec!["Moss".into()]));
}

/// Ended with the library marked and no folder yet, which its two marks tell: a quiet sync marks every folder, so that a copy put back
/// later is known for an older one.
#[test]
fn a_quiet_sync_marks_the_folders_an_ended_one_did_not() {
    let pair = agreed();
    let marks = pair.desk.read("sync/library.txt").expect("a mark");
    pair.desk.write("sync/library.txt", &format!("before\n{marks}"));
    let was: Vec<Option<String>> =
        FILES.iter().map(|at| pair.desk.read(&format!("{}/.agreed", store_of(at)))).collect();
    pair.sync(&pair.desk);
    assert_eq!(pair.desk.read("sync/library.txt").expect("a mark").lines().count(), 1);
    for (at, was) in FILES.iter().zip(was) {
        assert_ne!(pair.desk.read(&format!("{}/.agreed", store_of(at))), was, "{at}");
    }
    edits_stay(&pair, "marked again");
}

/// A library that is another by the end of a sync is not known by either mark.
#[test]
fn a_library_lost_before_it_is_marked_is_met_afresh() {
    let pair = agreed();
    pair.desk.deck("a", "Moss", &[1]);
    pair.desk.unmarkable.set(true);
    assert!(pair.desk.sync(&pair.place()).is_err());
    pair.desk.unmarkable.set(false);
    pair.desk.lose_the_library();
    pair.settle();
    assert_eq!((pair.phone.decks(), pair.desk.decks()), (vec!["Moss".into()], vec!["Moss".into()]));
}

/// The day the marks come, with the whole of Ai's folder gone: Forget everything never took that one away.
#[test]
fn the_whole_of_ais_folder_gone_before_there_were_marks_deletes_nothing() {
    let pair = agreed();
    forget_the_marks(&pair.desk);
    gone(&pair.desk, "ai");
    pair.settle();
    for at in FILES.into_iter().filter(|at| at.starts_with("ai/")) {
        assert!(pair.phone.read(at).is_some() && pair.desk.read(at).is_some(), "{at}");
    }
}
