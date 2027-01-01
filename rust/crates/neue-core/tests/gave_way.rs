//! What gives way where two devices changed one field of a document is found, whichever stood, and every field that travels is known as worth a
//! word or not.

use neue_core::json::{self, Element, Object};
use neue_core::kotlinx;
use neue_core::stored::generated::PrepDoc;
use neue_core::sync::gave_way;
use neue_core::sync::json_merge::{DEPTH, three_way};
use neue_core::sync::synced_prefs::SYNCED;

fn read(text: &str) -> Object {
    match json::parse_strict(text) {
        Ok(Element::Object(of)) => of,
        other => panic!("{text}: {other:?}"),
    }
}

/// What gave way of two edits of `base`: its name, and whether it was this device's own, where the later is `mine` or not.
fn gone(base: &str, mine: &str, theirs: &str) -> [Vec<(String, bool)>; 2] {
    let (base, mine, theirs) = (read(base), read(mine), read(theirs));
    [true, false].map(|newer| {
        let made = three_way(Some(&base), &mine, &theirs, newer, DEPTH);
        gave_way::found(&base, &mine, &theirs, &made).into_iter().map(|one| (one.name, one.mine)).collect()
    })
}

#[test]
fn a_card_added_to_one_list_on_each_device_is_found() {
    let list = |ids: &str| format!(r#"{{"cardLists":[{{"id":"l","name":"Lanterns","ids":[{ids}]}}]}}"#);
    let gone_from = |mine: bool| vec![("Lanterns".to_string(), mine)];
    assert_eq!(gone(&list("1"), &list("1,2"), &list("1,3")), [gone_from(false), gone_from(true)]);
    // The same done on both, and one side's alone, are nothing to tell.
    assert_eq!(gone(&list("1"), &list("1,2"), &list("1,2")), [vec![], vec![]]);
    assert_eq!(gone(&list("1"), &list("1,2"), &list("1")), [vec![], vec![]]);
    let base = read(&list("1"));
    let (mine, theirs) = (read(&list("1,2")), read(&list("1,3")));
    let made = three_way(Some(&base), &mine, &theirs, false, DEPTH);
    let kept = &gave_way::found(&base, &mine, &theirs, &made)[0];
    assert_eq!(json::to_text(&kept.value), r#"{"id":"l","name":"Lanterns","ids":[1,2]}"#, "the whole of it");
    // Joined of both, nothing gave way.
    assert!(gave_way::found(&base, &mine, &theirs, &read(&list("1,2,3"))).is_empty());
}

#[test]
fn an_event_gives_way_in_a_field_both_changed_and_in_no_other() {
    let event = |name: &str, notes: &str| format!(r#"{{"events":[{{"id":"e","name":"{name}","notes":"{notes}"}}]}}"#);
    assert_eq!(gone(&event("Lake", ""), &event("Lake Cup", ""), &event("Lake", "bring ink")), [vec![], vec![]]);
    let [mine_stands, theirs_stand] = gone(&event("Lake", ""), &event("Lake", "ink"), &event("Lake", "paper"));
    assert_eq!((mine_stands, theirs_stand), (vec![("Lake".into(), false)], vec![("Lake".into(), true)]));
    // Made on both by one id, with nothing agreed before.
    assert_eq!(gone("{}", &event("Lake", "ink"), &event("Lake", "paper")).map(|all| all.len()), [1, 1]);
}

#[test]
fn a_look_gives_way_as_one_thing_and_a_quiet_setting_says_nothing() {
    let look = |tint: &str, speed: &str| format!(r#"{{"material":{{"tint":{tint},"speed":{speed}}},"foil":"{tint}"}}"#);
    assert_eq!(gone(&look("0", "1"), &look("1", "1"), &look("2", "1")).map(|all| all.len()), [1, 1]);
    assert_eq!(gone(&look("0", "1"), &look("0", "2"), &look("0", "3")).map(|all| all.len()), [1, 1]);
    assert_eq!(gone(r#"{"foil":"a"}"#, r#"{"foil":"b"}"#, r#"{"foil":"c"}"#), [vec![], vec![]]);
}

/// A field that is new and travels has to be put in one list or the other.
#[test]
fn every_field_that_travels_is_worth_a_word_or_is_not() {
    let config = kotlinx::Config { encode_defaults: true, explicit_nulls: true, ..kotlinx::Config::DEFAULT };
    let prep = kotlinx::encode(&kotlinx::constant::<PrepDoc>("{}"), &config).expect("words");
    let mut travels: Vec<String> = SYNCED.iter().map(ToString::to_string).collect();
    travels.extend(read(&prep).keys().map(String::from));
    let mut known: Vec<String> = gave_way::WORTH.iter().chain(gave_way::QUIET).map(ToString::to_string).collect();
    travels.sort();
    known.sort();
    assert_eq!(travels, known);
}

/// The cards that tell two lists apart, for whoever says what was on the one not in use.
#[test]
fn a_list_says_which_cards_were_on_it() {
    let list = |ids: &str| read(&format!(r#"{{"cardLists":[{{"id":"l","name":"Lanterns","ids":[{ids}]}}]}}"#));
    let (base, mine, theirs) = (list("1,2"), list("1,3,4"), list("1,2,5"));
    let made = three_way(Some(&base), &mine, &theirs, false, DEPTH);
    let one = &gave_way::found(&base, &mine, &theirs, &made)[0];
    assert_eq!((one.also.as_slice(), one.without.as_slice()), ([3, 4].as_slice(), [2].as_slice()));
}

/// At a first meeting what this device had set is found, and neither what every device begins with nor what the app writes.
#[test]
fn what_was_set_before_the_first_meeting_is_found() {
    let fresh = read(
        r#"{"theme":"auto","foil":"holo","activeList":null,"cardLists":[],"ai":{"name":"Ai","effort":""},"covers":{}}"#,
    );
    let met = |mine: &str, theirs: &str| {
        let (mine, theirs) = (read(mine), read(theirs));
        gave_way::at_first(&fresh, &mine, &three_way(None, &mine, &theirs, false, DEPTH))
    };
    assert_eq!(met(r#"{"theme":"dark","foil":"holo"}"#, r#"{"theme":"auto","foil":"none"}"#), ["theme"]);
    assert!(met(r#"{"theme":"dark"}"#, r#"{"theme":"dark"}"#).is_empty(), "the same on both");
    assert!(met(r#"{"activeList":"a"}"#, r#"{"activeList":"b"}"#).is_empty(), "the app's own");
    assert_eq!(met(r#"{"ai":{"name":"Nova","effort":""}}"#, r#"{"ai":{"name":"Ai","effort":"high"}}"#), ["ai"]);
    assert!(met(r#"{"ai":{"name":"Ai","effort":""}}"#, r#"{"ai":{"name":"Nova","effort":"high"}}"#).is_empty());
    let names = |one: &str, other: &str| {
        met(&format!(r#"{{"duel":{{"names":["{one}","{other}"]}}}}"#), r#"{"duel":{"names":["Rowan","You"]}}"#)
    };
    assert!(names("Player 1", "Player 2").is_empty(), "the first new duel's");
    assert_eq!(names("Player 1", "Ash"), ["duel"]);
    assert!(met(r#"{"ai":{"persona":"chessy"}}"#, r#"{"ai":{"persona":"ai"}}"#).is_empty());
    let list = |id: &str, ids: &str| format!(r#"{{"cardLists":[{{"id":"{id}","name":"Lanterns","ids":[{ids}]}}]}}"#);
    assert!(met(&list("a", "1"), &list("b", "2")).is_empty(), "both lists are there");
    assert_eq!(met(&list("a", "1"), &list("a", "2")), ["cardLists"]);
    // What the app writes is among what travels.
    let known =
        |field: &&&str| gave_way::WORTH.iter().chain(gave_way::QUIET).any(|one| field.split('.').next() == Some(one));
    assert!(gave_way::THE_APPS.iter().all(|field| known(&field)));
}
