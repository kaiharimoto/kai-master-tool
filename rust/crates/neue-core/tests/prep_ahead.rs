//! The decks of the events that lie ahead (`prep::ahead`): which, and in which order.

use neue_core::kotlinx::{self, Config, Typed};
use neue_core::prep::ahead;
use neue_core::stored::generated::{PrepDoc, WebLibrary};

fn stored<T: Typed>(text: &str) -> T {
    kotlinx::decode(text, &Config { ignore_unknown_keys: true, ..Config::DEFAULT }).expect("it reads")
}

#[test]
fn the_nearest_event_s_decks_come_first_the_person_s_own_before_its_field_and_each_once() {
    let webs: WebLibrary = stored(
        r#"{"webs":[{"id":"w","name":"W","entries":[{"deckId":"a"},{"deckId":"mine"},{"deckId":"b"}]},
            {"id":"v","name":"V","entries":[{"deckId":"c"},{"deckId":"a"}]}]}"#,
    );
    let doc = |events: &str| -> PrepDoc { stored(&format!(r#"{{"events":[{events}]}}"#)) };
    let far = r#"{"id":"1","name":"Far","date":"2027-05-01","deckId":"other","webId":"v"}"#;
    let near = r#"{"id":"2","name":"Near","date":"2027-01-09","deckId":"mine","webId":"w"}"#;
    let over = r#"{"id":"3","name":"Over","date":"2027-01-08","deckId":"old","webId":"w"}"#;
    let dateless = r#"{"id":"4","name":"Some day","date":"","deckId":"old"}"#;
    let on = |doc: &PrepDoc, today: &str| ahead::decks(doc, &webs, today);
    let all = doc(&[far, near, over, dateless].join(","));
    assert_eq!(on(&all, "2027-01-09"), ["mine", "a", "b", "other", "c"], "its own day is still ahead");
    assert_eq!(on(&all, "2027-01-10"), ["other", "c", "a"]);
    assert!(on(&all, "2027-06-01").is_empty());
    // A field that is no more, and an event with no deck yet.
    let bare = doc(r#"{"id":"5","name":"Bare","date":"2027-02-01","webId":"gone"}"#);
    assert!(on(&bare, "2027-01-01").is_empty());
}
