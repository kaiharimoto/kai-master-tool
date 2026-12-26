//! `reader_guide`'s outline as it carries what a guide says again (`said_again.rs`), through the tool Ai calls. Kotlin has no such
//! part.

use neue_pages_common as common;

use common::mapper::{DECK, WRITTEN, asked, over};
use neue_pages::builder::Form;
use neue_pages::shell::PageId;

const SAID: &str = "Keep the lantern in hand until the kettle has resolved, or the whole line folds.";

#[test]
fn the_outline_names_what_two_chapters_both_say_and_nothing_else_does() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &WRITTEN);
    let file = w.dir.path().join("data/ai/guides").join(format!("{DECK}.book.json"));
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
    let book = |other: &str| {
        let chapter = |id: &str, title: &str, words: &str| {
            format!(
                r#"{{"id":"{id}","title":"{title}","sections":[{{"id":"{id}s","title":"S","blocks":[{{"type":"text","id":"{id}b","text":"{words}"}}]}}]}}"#
            )
        };
        let text = format!(
            r#"{{"title":"A guide","chapters":[{},{}]}}"#,
            chapter("c1", "The plan", SAID),
            chapter("c2", "Siding", other)
        );
        std::fs::write(&file, text).expect("written");
    };
    book(SAID);
    let (refused, said) = asked(&mut w, "reader_guide", r#"{"action":"outline"}"#);
    assert!(!refused && said.contains("Said in two places (found by code"), "{said}");
    assert!(said.contains(&format!("- \u{201c}Siding\u{201d} says \u{201c}{SAID}")), "{said}");
    for i in [r#"{"action":"outline","for":"names"}"#, r#"{"action":"read_chapter","id":"c2"}"#] {
        let (refused, said) = asked(&mut w, "reader_guide", i);
        assert!(!refused && !said.contains("Said in two places"), "{i}: {said}");
    }
    book("Take the snare out going second, for they have seen it and will play around it.");
    assert!(!asked(&mut w, "reader_guide", r#"{"action":"outline"}"#).1.contains("Said in two places"));
}
