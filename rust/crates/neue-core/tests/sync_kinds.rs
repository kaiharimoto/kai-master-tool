//! A file that came by sync is what its name says, or is surely not, or may be a later version's.

use neue_core::sync::kinds;

#[test]
fn a_file_is_of_the_kind_its_name_says() {
    let kinds = [
        ("decks/a.json", r#"{"name":"Moss","main":[900000001],"extra":[],"side":[],"notes":""}"#),
        ("webs/w1.json", r#"{"id":"w1","name":"Spring","notes":"","entries":[]}"#),
        ("prefs/neue.json", r#"{"theme":"dark","cardLists":[]}"#),
        ("prefs/prep.json", r#"{"events":[],"games":[]}"#),
        ("prefs/format.json", r#"{"format":"tcg"}"#),
    ];
    for (path, own) in kinds {
        for (_, words) in kinds {
            assert_eq!(kinds::is(path, words.as_bytes()) == Some(true), own == words, "{path}: {words}");
        }
        // What is nothing known may be a later version's: it is for the caller to see whether it is another file's.
        for strange in ["", "[]", "{\"name\"", "calm"] {
            assert_eq!(kinds::is(path, strange.as_bytes()), None, "{path}: {strange:?}");
        }
    }
    // With a name and no cards it would be read as an empty deck, and a web under another's name as that one.
    assert_eq!(kinds::is("decks/a.json", kinds[1].1.as_bytes()), Some(false));
    assert_eq!(kinds::is("webs/w2.json", kinds[1].1.as_bytes()), Some(false));
    // A later version's, which this one cannot read.
    assert_eq!(kinds::is("decks/a.json", br#"{"name":"Moss","main":[{"id":900000001}],"new":1}"#), Some(true));
    assert_eq!(kinds::is("decks/a.json", br#"{"name":["no","longer","a","word"]}"#), None);
    assert_eq!(kinds::is("webs/w1.json", br#"{"id":"w1","entries":"another shape"}"#), Some(true));
    assert_eq!(kinds::is("prefs/prep.json", b"{}"), Some(true));
    // Of another kind of file nothing is asked.
    assert_eq!((kinds::is("world/w/files/a.js", b""), kinds::is("ai/SOUL.md", b"calm")), (Some(true), Some(true)));
}

#[test]
fn two_decks_are_of_one_kind_and_two_settings_are_not() {
    assert!(!kinds::apart("decks/a.json", "decks/b.json") && !kinds::apart("prefs/prep.json", "prefs/prep.json"));
    assert!(kinds::apart("decks/a.json", "webs/a.json") && kinds::apart("prefs/prep.json", "prefs/neue.json"));
}
