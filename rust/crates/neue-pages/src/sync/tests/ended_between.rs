//! The app ended by force after a file had come and before it was written down that it had: what is on the disk then is the file as it
//! was sent, with the time it came. It is no edit of that device's.

use std::cell::Cell;

use super::{Meanwhile, NOW, Pair};

const FILES: [&str; 4] =
    ["ai/crewhistory/ended-0123456789ab-700.jsonl", "duel/rulings.json", "world/w/files/a.js", "custom-art/1/own.png"];

fn later(by: i64) {
    NOW.with(|now| now.set(now.get() + by));
}

/// The desk makes "two" of `at`, sends it, and makes "three" of it. The phone is ended as it takes "two", with `left` in its place.
fn ended(at: &str, left: &str) -> Pair {
    let pair = Pair::new();
    pair.desk.write(at, "\"one\"");
    pair.settle();
    later(60_000);
    pair.desk.write(at, "\"two\"");
    pair.sync(&pair.desk);
    later(60_000);
    pair.desk.write(at, "\"three\"");
    later(60_000);
    let place = pair.place();
    let happens: Box<dyn FnOnce()> = Box::new(|| pair.phone.write(at, left));
    let ends = Meanwhile { place: &place, happens: Cell::new(Some(happens)) };
    // What was written there meanwhile ends this sync, with no word that anything came.
    assert!(pair.phone.sync(&ends).is_err(), "{at}");
    drop(ends);
    pair.phone.restart();
    later(60_000);
    pair
}

fn both(pair: &Pair, at: &str) -> [Option<String>; 2] {
    [pair.desk.read(at), pair.phone.read(at)]
}

/// An edit made where the file came from, before it came here and sent after, is not put aside for the older version that came.
#[test]
fn what_came_is_not_an_edit_of_this_device() {
    for at in FILES {
        let pair = ended(at, "\"two\"");
        pair.sync(&pair.desk);
        assert_eq!(pair.sync(&pair.phone).aside, Vec::<String>::new(), "{at}");
        pair.settle();
        assert_eq!(both(&pair, at), [Some("\"three\"".to_string()), Some("\"three\"".to_string())], "{at}");
    }
}

/// What did not come is not taken for agreed: an edit made here since is one, and the newer stands.
#[test]
fn what_did_not_come_is_asked_again() {
    for at in FILES {
        let pair = ended(at, "\"mine\"");
        pair.settle();
        assert_eq!(both(&pair, at), [Some("\"mine\"".to_string()), Some("\"mine\"".to_string())], "{at}");
    }
}

/// The line of what is coming cut off in the middle, by a power cut: it says nothing, and the newer edit is put aside as it was before.
#[test]
fn half_a_line_of_what_was_coming_says_nothing() {
    let at = FILES[1];
    for part in 1..4 {
        let pair = ended(at, "\"two\"");
        let whole = pair.phone.read("sync/taken.jsonl").expect("what was coming");
        pair.phone.root.write("sync/taken.jsonl", &whole.as_bytes()[..whole.len() * part / 4]).expect("cut");
        pair.sync(&pair.desk);
        assert_eq!(pair.sync(&pair.phone).aside, [at], "{part}");
        pair.settle();
        assert_eq!(both(&pair, at), [Some("\"two\"".to_string()), Some("\"two\"".to_string())], "{part}");
    }
}

/// A guide's text taken as a sync ended, here for a file that had not come to the place yet: the next text of the same writer's stands, and
/// neither is kept aside as if two had written.
#[test]
fn a_guide_that_came_as_a_sync_ended_is_not_an_edit_of_this_device() {
    let at = "ai/guides/a.book.json";
    let text = |words: &str| {
        format!(r#"{{"title":"Moss","chapters":[{{"id":"c","title":"One","summary":"{words}","sections":[]}}]}}"#)
    };
    let pair = Pair::new();
    pair.desk.write(at, &text("one"));
    pair.desk.write("world/w/files/a.js", "\"one\"");
    pair.settle();
    later(60_000);
    pair.desk.write(at, &text("two"));
    pair.desk.write("world/w/files/a.js", "\"two\"");
    pair.sync(&pair.desk);
    later(60_000);
    pair.desk.write(at, &text("three"));
    later(60_000);
    let late = pair.folder.path().join("NeueMasterTool/blobs").join(neue_core::sync::sha256::hex(b"\"two\""));
    std::fs::remove_file(&late).expect("not there yet");
    assert!(pair.phone.sync(&pair.place()).is_err());
    assert_eq!(pair.phone.read(at), Some(text("two")), "it came before the sync ended");
    later(60_000);
    std::fs::write(&late, "\"two\"").expect("it comes");
    pair.sync(&pair.desk);
    assert_eq!(pair.sync(&pair.phone).conflicts, 0);
    pair.settle();
    let said = |device: &super::Device| device.read(at).expect("a guide");
    for device in [&pair.desk, &pair.phone] {
        assert!(said(device).contains("three"), "{}: {}", device.name, said(device));
    }
}

/// The app ended by force in several syncs, one after the other, each with something newer about to come: whichever of them had come is
/// known for what it is.
#[test]
fn several_forced_ends_in_a_row_make_no_edit_of_this_device() {
    for at in FILES {
        for (ends, came) in [(2, 1), (2, 2), (3, 1), (3, 2), (3, 3)] {
            let pair = Pair::new();
            pair.desk.write(at, "\"v0\"");
            pair.settle();
            for n in 1..=ends {
                later(60_000);
                pair.desk.write(at, &format!("\"v{n}\""));
                pair.sync(&pair.desk);
                later(60_000);
                let (place, text) = (pair.place(), format!("\"v{n}\""));
                if n <= came {
                    // What is written there as it comes is what stands there as the app ends.
                    let happens: Box<dyn FnOnce()> = Box::new(|| pair.phone.write(at, &text));
                    let ends = Meanwhile { place: &place, happens: Cell::new(Some(happens)) };
                    assert!(pair.phone.sync(&ends).is_err(), "{at}");
                } else {
                    // Said to come, and not there to be read.
                    let blob = neue_core::sync::sha256::hex(text.as_bytes());
                    let blob = pair.folder.path().join("NeueMasterTool/blobs").join(blob);
                    std::fs::remove_file(&blob).expect("it was sent");
                    assert!(pair.phone.sync(&place).is_err(), "{at}");
                    std::fs::write(&blob, &text).expect("it comes");
                }
                assert_eq!(pair.phone.read(at), Some(format!("\"v{}\"", n.min(came))), "{at}");
                pair.phone.restart();
            }
            later(60_000);
            pair.desk.write(at, "\"last\"");
            pair.sync(&pair.desk);
            later(60_000);
            assert_eq!(pair.sync(&pair.phone).aside, Vec::<String>::new(), "{at}: {came} of {ends} came");
            pair.settle();
            assert_eq!(
                both(&pair, at),
                [Some("\"last\"".to_string()), Some("\"last\"".to_string())],
                "{at}: {came} of {ends}"
            );
        }
    }
}

/// What did not come, with what was here as it was: it is no edit of this device's either, and what was sent comes.
#[test]
fn what_did_not_come_over_what_stands_still_comes() {
    for at in FILES {
        for after in 0..40 {
            let pair = Pair::new();
            pair.desk.write(at, "\"one\"");
            pair.settle();
            later(60_000);
            pair.desk.write(at, "\"two\"");
            pair.sync(&pair.desk);
            later(60_000);
            let place = pair.place();
            let ended = pair.phone.sync(&super::Fails { place: &place, left: Cell::new(after), after: false }).is_err();
            pair.phone.restart();
            later(60_000);
            pair.settle();
            assert_eq!(both(&pair, at), [Some("\"two\"".to_string()), Some("\"two\"".to_string())], "{at} {after}");
            if !ended {
                break;
            }
        }
    }
}

/// A file came as a sync ended, and was deleted where it came from. The next sync ends by force between the word of that deletion here and
/// the deed: the one after it deletes the file, and takes it for no edit of this device's.
#[test]
fn what_came_unsaid_and_is_to_be_deleted_is_no_edit_of_this_device() {
    for at in FILES {
        let pair = Pair::new();
        pair.desk.write(at, "\"one\"");
        pair.desk.write("ai/decks/other.md", "- Moss");
        pair.settle();
        later(60_000);
        pair.desk.write(at, "\"two\"");
        pair.sync(&pair.desk);
        later(60_000);
        let place = pair.place();
        let happens: Box<dyn FnOnce()> = Box::new(|| pair.phone.write(at, "\"two\""));
        let ends = Meanwhile { place: &place, happens: Cell::new(Some(happens)) };
        assert!(pair.phone.sync(&ends).is_err(), "{at}");
        drop(ends);
        pair.phone.restart();
        later(60_000);
        std::fs::remove_file(pair.desk.dir.path().join("data").join(at)).expect("deleted");
        pair.sync(&pair.desk);
        later(60_000);
        // Said as the sync that deletes says it, and not done.
        let phone = &pair.phone;
        let kept = super::memory::on_disk(&phone.root).expect("a state");
        let over = (phone.read("sync/library.txt").expect("a mark"), kept.last_sync);
        // By the name it has in the store.
        let two = neue_core::sync::sha256::hex(b"\"two\"");
        let (path, item) = phone.here().into_iter().find(|(_, item)| item.hash == two).expect("it came");
        let was = neue_core::sync::taken::Was::of(&item);
        let gone =
            super::Version { at: super::now() - 90_000, device: "desk".into(), deleted: true, ..Default::default() };
        super::memory::deletes(&phone.root, &over, (&path, &gone), Some(was)).expect("written");
        pair.phone.restart();
        later(60_000);
        pair.settle();
        assert_eq!(both(&pair, at), [None, None], "{at}");
    }
}
