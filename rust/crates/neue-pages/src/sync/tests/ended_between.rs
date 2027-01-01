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
