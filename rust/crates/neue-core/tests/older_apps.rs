//! What a new field has to be, so that an app that does not know it takes it from nobody. The Kotlin app stays on some devices for
//! good, and sends a document back with only the fields it knows. A field that this app always writes, and that is not in what
//! came, is then known to be one the sender never knew (`neue-pages`' `sync/items.rs`). These hold each new field to that.

use std::collections::{BTreeMap, BTreeSet};

use neue_core::deck::deck_groups_codec;
use neue_core::json::{Object, parse_strict, to_text};
use neue_core::kotlin;
use neue_core::stored::documents;
use neue_core::sync::{synced_deck, synced_prefs};

/// Each class of `stored/generated.rs`, with its fields' names in the document and their types.
fn classes() -> BTreeMap<String, Vec<(String, String)>> {
    let mut out: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut of = String::new();
    for line in include_str!("../src/stored/generated.rs").lines().map(kotlin::trim) {
        if let Some(name) = line.strip_prefix("pub struct ") {
            of = kotlin::trim(name.trim_end_matches('{')).to_string();
            out.entry(of.clone()).or_default();
        } else if let Some((name, field)) = line.split_once(" => pub ") {
            let kind = field.split_once(": ").expect("a type").1;
            let kind = kind.split(" = ").next().expect("a type").trim_end_matches(',');
            let fields = out.get_mut(&of).expect("within a class");
            fields.push((name.trim_matches('"').to_string(), kind.to_string()));
        }
    }
    out
}

/// The classes in a type's name, and those within them.
fn within(classes: &BTreeMap<String, Vec<(String, String)>>, roots: &[&str]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut next: Vec<String> = roots.iter().map(ToString::to_string).collect();
    while let Some(name) = next.pop() {
        let Some(fields) = classes.get(&name).filter(|_| out.insert(name.clone())) else { continue };
        let words = fields.iter().flat_map(|(_, kind)| kind.split(|c: char| !c.is_alphanumeric()));
        next.extend(words.map(str::to_string));
    }
    out.retain(|name| classes.contains_key(name));
    out
}

/// An empty field is not written in the settings, nor in a web. A new one that may be empty would be taken for one that was cleared,
/// and lost beside an older app. Every one there is, that app knows.
#[test]
fn no_new_field_of_the_settings_or_a_web_may_be_empty() {
    let classes = classes();
    let mut found = Vec::new();
    for name in within(&classes, &["NeuePreferences", "DeckWeb"]) {
        let empty = classes[&name].iter().filter(|(_, kind)| kind.starts_with("Option<"));
        found.extend(empty.map(|(field, _)| format!("{name}.{field}")));
    }
    let known = [
        "AiConnection.baseUrl",
        "AiConnection.program",
        "AiConnection.window",
        "AiPrefs.active",
        "DuelPrefs.deckId",
        "DuelPrefs.opponentDeckId",
        "MapperTrainPrefs.plan",
        "MapperTrainPrefs.probe",
        "NeuePreferences.activeList",
        "NeuePreferences.defaultDeckId",
        "NeuePreferences.look",
        "NeuePreferences.orientation",
        "NeuePreferences.poolList",
        "NeuePreferences.textScale",
        "NeuePreferences.window",
        "PresentPrefs.open",
        "RecordPrefs.camera",
        "RecordPrefs.microphone",
        "SyncPrefs.folder",
        "WebEntry.share",
        "WebEntry.shareSource",
        "WorldPrefs.open",
    ];
    found.sort();
    assert_eq!(
        found, known,
        "give a new one a value that means nothing chosen (\"\", 0, \"none\") in place of an Option"
    );
}

/// One thing of a list is known again by its id, and by nothing else.
#[test]
fn every_thing_of_a_list_has_an_id() {
    let classes = classes();
    for name in within(&classes, &["NeuePreferences", "DeckWeb", "PrepDoc"]) {
        for (field, kind) in &classes[&name] {
            let of = kind.strip_prefix("Vec<").and_then(|kind| kind.strip_suffix('>'));
            let Some(fields) = of.and_then(|of| classes.get(of)) else { continue };
            let id = fields.iter().any(|(name, kind)| ["id", "deckId"].contains(&name.as_str()) && kind == "String");
            assert!(id, "{name}.{field}: a thing of it has no id, so a new field of it is lost beside an older app");
        }
    }
}

fn keys(text: &str) -> Vec<String> {
    let of = parse_strict(text).expect("json").as_object().expect("a document").clone();
    let mut keys: Vec<String> = of.keys().map(str::to_string).collect();
    keys.sort();
    keys
}

/// A deck and the builder's two choices are not filled in: a new thing of a deck goes under a key of its own in its payload, which
/// every version hands on as it is, and a new choice goes into the settings.
#[test]
fn a_deck_and_the_two_choices_have_no_new_field() {
    let deck = r#"{"name":"Moss","main":[1],"extra":[2],"side":[3],"notes":"n","extended":{"a":1}}"#;
    let text = synced_deck::read(deck.as_bytes()).expect("a deck").text().expect("written");
    assert_eq!(text, deck, "a new field of a deck belongs in its payload");
    let format = synced_prefs::extract_format(&documents::classic_ui(None).value).expect("written");
    assert_eq!(keys(&format), ["format", "searchEffects"], "a new choice belongs in the settings");
}

/// The groups are written whole by whoever changes them, so what an older app does not know in them is lost: a new thing of theirs
/// goes under a key of its own beside them, as the sets did.
#[test]
fn the_groups_of_a_deck_have_no_new_field() {
    let sets = r#"{"active":"s1","sets":[{"id":"s1","name":"Roles"},{"id":"s2","name":"Combo","defs":[],"cards":{}}]}"#;
    let groups = r#"{"defs":[{"id":"g1","name":"Reeds","color":3,"order":0}],"cards":{"900000001":"g1"},"lens":"ROLES","fitted":[900000001],"goals":[{"id":"q1","name":"Opens","hand":5,"asks":{"g1":"AT_LEAST_1"},"condition":"x"}]}"#;
    let payload = format!(r#"{{"other":{{"kept":true}},"groups":{groups},"groupSets":{sets}}}"#);
    let of: Object = parse_strict(&payload).expect("json").as_object().expect("a payload").clone();
    let written = deck_groups_codec::write(Some(&of), &deck_groups_codec::read(Some(&of))).expect("a payload");
    let said = |of: &Object, key: &str| of.get(key).map(to_text);
    for key in ["other", "groups", "groupSets"] {
        assert_eq!(
            said(&written, key),
            said(&of, key),
            "{key}: a new thing of a deck has a key of its own in the payload"
        );
    }
}
