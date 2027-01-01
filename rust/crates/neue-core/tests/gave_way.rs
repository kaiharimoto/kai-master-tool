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
