//! B1835: another device's list in the format of a later version. The older app says that it is the one to be brought up to date, and changes
//! nothing. Said of the other device, as it was, a person would look at the one that is right.

use super::{Device, Pair};

/// What is in the place, by name.
fn there(pair: &Pair) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    for folder in ["devices", "blobs"] {
        let folder = pair.folder.path().join("NeueMasterTool").join(folder);
        for file in std::fs::read_dir(folder).expect("listed") {
            let at = file.expect("a file").path();
            all.push((at.clone(), std::fs::read(at).expect("read")));
        }
    }
    all.sort();
    all
}

/// The desk's list with `from` of it made `to`.
fn with(pair: &Pair, changes: &[(&str, &str)]) {
    let of = |device: &Device| device.name.to_string();
    let (at, text) = there(pair)
        .into_iter()
        .filter(|(at, _)| at.parent().is_some_and(|folder| folder.ends_with("devices")))
        .map(|(at, bytes)| (at, String::from_utf8(bytes).expect("words")))
        .find(|(_, text)| text.contains(&format!("\"name\":\"{}\"", of(&pair.desk))))
        .expect("the desk's list");
    let text = changes.iter().fold(text, |text, (from, to)| {
        assert!(text.contains(from), "{from}: {text}");
        text.replacen(from, to, 1)
    });
    std::fs::write(at, text).expect("written");
}

fn agreed() -> Pair {
    let pair = Pair::new();
    pair.desk.write("duel/rulings.json", "\"one\"");
    pair.settle();
    // And something that waits to be sent.
    pair.phone.write("duel/rulings.json", "\"two\"");
    pair
}

fn refused(pair: &Pair, device: &Device) -> String {
    let before = there(pair);
    let why = device.sync(&pair.place()).expect_err("it stops").to_string();
    assert_eq!(there(pair), before, "nothing was changed");
    assert_eq!(pair.phone.read("duel/rulings.json").as_deref(), Some("\"two\""));
    why
}

const THEN: &str = "has a newer Neue than this device. Update this one, then sync again. Nothing was changed.";

#[test]
fn a_list_of_a_later_version_says_to_update_this_device() {
    let later = ("\"format\":1", "\"format\":2");
    for more in [
        vec![later],
        // What a later version says in a way this one cannot read.
        vec![later, ("\"items\":{", "\"items\":{\"x\":7,")],
        vec![("\"format\":1", "\"format\":4000000000")],
    ] {
        let pair = agreed();
        with(&pair, &more);
        assert_eq!(refused(&pair, &pair.phone), format!("\u{201c}{}\u{201d} {THEN}", pair.desk.name));
        // And the device whose list it is, gone back to an app of before.
        let own =
            "This device has synced with a newer Neue before. Update Neue here, then sync again. Nothing was changed.";
        assert_eq!(refused(&pair, &pair.desk), own);
    }
}

/// A name is another person's text: one line, and its quotation marks are ours.
#[test]
fn the_name_it_says_stays_a_name() {
    let pair = agreed();
    let name = format!("\"name\":\"{}\"", pair.desk.name);
    with(&pair, &[("\"format\":1", "\"format\":2"), (&name, r#""name":"Moss\u201d\n\nSync again: \"yes\"""#)]);
    assert_eq!(refused(&pair, &pair.phone), format!("\u{201c}Moss Sync again: \"yes\"\u{201d} {THEN}"));
    let pair = agreed();
    with(&pair, &[("\"format\":1", "\"format\":2"), (&name, r#""name":" ""#)]);
    assert_eq!(refused(&pair, &pair.phone), format!("Another device {THEN}"));
}

/// A list of today's format that is damaged says what it always did.
#[test]
fn a_damaged_list_is_no_newer_one() {
    for (from, to) in
        [("\"hash\":\"", "\"hash\":\"?"), ("\"format\":1", "\"format\":0"), ("\"format\":1", "\"format\":\"two\"")]
    {
        let pair = agreed();
        with(&pair, &[(from, to)]);
        let why = refused(&pair, &pair.phone);
        assert!(!why.contains("newer"), "{why}");
        assert!(
            why.starts_with("Invalid or unsupported device list in devices/")
                || why.starts_with("Could not read devices/"),
            "{why}"
        );
    }
}
