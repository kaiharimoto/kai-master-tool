//! What was cleared on one device is cleared on the other, and what an older app never knew stays (`docs/rust/BUGS.md`, B1088).
//! Rust's own: `synced_prefs::applied` is Kotlin's still, which keeps its own where nothing came.

use neue_core::stored::documents;
use neue_core::sync::synced_prefs;

const CHOSEN: &str = r#"{"look":"material","defaultDeckId":"d","activeList":"l","poolList":"p"}"#;

fn after(came: &str) -> [Option<String>; 4] {
    let here = documents::neue_ui(Some(CHOSEN)).value;
    let next = synced_prefs::taken(&here, came.as_bytes()).expect("read");
    [next.look, next.default_deck_id, next.active_list, next.pool_list]
}

fn some(words: [&str; 4]) -> [Option<String>; 4] {
    words.map(|word| (!word.is_empty()).then(|| word.to_string()))
}

#[test]
fn a_setting_cleared_is_cleared_there() {
    let nothing_chosen = synced_prefs::extract(&documents::neue_ui(None).value).expect("written");
    assert_eq!(after(&nothing_chosen), some(["", "", "", "p"]), "the last is this device's own");
    assert_eq!(after(r#"{"logo":"ai"}"#), some(["", "d", "l", "p"]));
    assert_eq!(after(r#"{"logo":"ai","look":"later"}"#), some(["later", "d", "l", "p"]));
    assert_eq!(after(r#"{"cardLists":[],"activeList":"other"}"#), some(["material", "", "other", "p"]));
}

#[test]
fn what_its_sender_never_knew_stays() {
    let all = some(["material", "d", "l", "p"]);
    for came in [r#"{"theme":"INK"}"#, r#"{"material":{}}"#, "{}", "no document", r#"{"logo":7,"cardLists":"none"}"#] {
        assert_eq!(after(came), all, "{came}");
    }
}

/// Each that may be empty is held to one that never is, so an empty one is always told.
#[test]
fn each_that_may_be_empty_stands_beside_one_that_is_always_written() {
    let written = synced_prefs::extract(&documents::neue_ui(None).value).expect("written");
    let written = neue_core::json::parse_strict(&written).expect("json").as_object().expect("settings").clone();
    let missing: Vec<&str> = synced_prefs::SYNCED.iter().copied().filter(|key| written.get(key).is_none()).collect();
    let mut told: Vec<&str> = synced_prefs::MAY_BE_EMPTY.iter().map(|(key, _)| *key).collect();
    told.sort_unstable();
    let mut missing = missing;
    missing.sort_unstable();
    assert_eq!(missing, told);
    assert!(synced_prefs::MAY_BE_EMPTY.iter().all(|(_, beside)| written.get(beside).is_some()));
}
