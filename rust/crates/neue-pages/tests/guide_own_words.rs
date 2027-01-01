//! What becomes of a person's own words in a guide when it is updated: the press alone, and each way Ai writes on it.

use neue_pages_common as common;

use std::fs;

use common::mapper::asked;
use common::window::Window;
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::own_words;
use neue_pages::reader::editing::{self, Place};
use neue_pages::reader::page;
use neue_pages::shell::PageId;

/// A paragraph the length Ai's own have to be.
fn long(first: &str) -> String {
    format!("{first}, and let them spend what they have before the first lamp of the turn is shown to them.")
}

fn text(id: &str, words: &str) -> String {
    format!(r#"{{"type":"text","id":"{id}","text":"{words}"}}"#)
}

fn chapter(heading: &str, blocks: &[String]) -> String {
    format!(
        r#"{{"id":"lamps","title":"The lamps","summary":"How they are lit.","sections":[{{"id":"s","title":"{heading}","blocks":[{}]}}]}}"#,
        blocks.join(",")
    )
}

struct Guide {
    w: Window,
    deck: String,
}

impl Guide {
    /// A chapter as Ai wrote it, and then the person's hand in the reader: one paragraph changed, one gone on with, the heading another.
    fn changed_by_hand() -> Self {
        let mut w = Window::desk(PageId::Builder);
        let deck = w.kept()[0].entry.id.clone();
        assert!(!asked(&mut w, "open_deck", &format!(r#"{{"deck_id":"{deck}"}}"#)).0);
        let mut guide = Guide { w, deck };
        let blocks = ["One lamp", "Two lamps", "Three lamps"].map(long);
        let blocks: Vec<String> = blocks.iter().enumerate().map(|(i, t)| text(&format!("b{}", i + 1), t)).collect();
        let (refused, said) =
            guide.calls(&format!(r#"{{"action":"write_chapter","chapter":{}}}"#, chapter("How", &blocks)));
        assert!(!refused, "{said}");
        guide.types("b1", "text", "My own way: no lamp at all.");
        guide.types("b2", "text", &format!("{}\n\nMine: I light the third first.", long("Two lamps")));
        guide.types("", "title", "My heading");
        assert_eq!(guide.mine(), [true; 3]);
        guide
    }

    fn calls(&mut self, input: &str) -> (bool, String) {
        asked(&mut self.w, "reader_guide", input)
    }

    fn file(&self) -> String {
        let path = format!("data/ai/{}", guide_book::path(&self.deck));
        fs::read_to_string(self.w.dir.path().join(path)).expect("the guide")
    }

    fn book(&self) -> GuideBook {
        guide_book::read(Some(&self.file())).expect("a guide")
    }

    /// As the reader's own dialog saves it.
    fn types(&mut self, block: &str, part: &str, words: &str) {
        let place = Place { chapter: "lamps".into(), section: "s".into(), block: block.into(), ..Place::default() };
        let edit = editing::edit_at(&self.book(), &place).expect("words to write in");
        editing::save_text(&self.w.hands.app, &self.deck, &edit, &vec![(part.into(), words.into())]).expect("saved");
    }

    /// Whether the changed paragraph, the added words and the heading are still there.
    fn mine(&self) -> [bool; 3] {
        let file = self.file();
        ["My own way", "Mine: I light", "My heading"].map(|own| file.contains(own))
    }

    fn base(&mut self) -> String {
        let (_, read) = self.calls(r#"{"action":"read_chapter","id":"lamps"}"#);
        read.split(r#""base":""#).nth(1).and_then(|rest| rest.split('"').next()).expect("its base").to_string()
    }
}

/// What the person saves in the reader is noted as theirs, and not what they left as it was.
#[test]
fn what_is_saved_in_the_reader_is_noted_as_the_persons() {
    let g = Guide::changed_by_hand();
    let own = fs::read_to_string(g.w.dir.path().join(format!("data/ai/{}", own_words::path(&g.deck)))).expect("noted");
    let own = own_words::read(Some(&own)).expect("reads").standing(&g.book());
    let said: Vec<(String, usize)> = own.iter().map(|w| (w.spot.key(), w.texts.len())).collect();
    assert_eq!(said, [("section:s".to_string(), 1), ("block:b1".to_string(), 1), ("block:b2".to_string(), 1)]);
}

/// *Update* asks, and writes nothing: not when it is pressed, and not when it goes on to Ai.
#[test]
fn update_changes_nothing_by_itself() {
    let mut g = Guide::changed_by_hand();
    let before = g.file();
    page::open(&mut g.w.hands.app, None);
    g.w.settled();
    for press in [page::UPDATE, "review:write"] {
        g.w.click(press);
        g.w.settled();
        assert_eq!(g.file(), before, "{press}");
    }
}

/// What holds the person's words whoever asks: a chapter without them and an outline without their chapter take nothing out.
#[test]
fn a_persons_words_are_never_left_out_unsaid() {
    let mut g = Guide::changed_by_hand();
    let base = g.base();
    let without = chapter("My heading", &[text("b3", &long("Three lamps"))]);
    let (refused, said) = g.calls(&format!(r#"{{"action":"write_chapter","base":"{base}","chapter":{without}}}"#));
    assert!(refused && said.contains("My own way") && g.mine() == [true; 3], "{said}");
    let (refused, said) = g.calls(r#"{"action":"set_outline","chapters":[{"title":"Another","summary":"Soon."}]}"#);
    assert!(!refused && g.mine() == [true; 3], "{said}");
}

/// Ai's own writing over them keeps what they were beside the guide, and they come back whole: words, what was added, and the heading.
#[test]
fn a_persons_words_written_over_can_be_had_again() {
    let blocks = |words: [&str; 3]| -> Vec<String> {
        words.iter().enumerate().map(|(i, t)| text(&format!("b{}", i + 1), &long(t))).collect()
    };
    let anew = chapter("How they burn", &blocks(["First lamp", "Second lamp", "Third lamp"]));
    for action in ["write_chapter", "revise_prose"] {
        let mut g = Guide::changed_by_hand();
        let base = g.base();
        let (_, said) = g.calls(&format!(r#"{{"action":"{action}","base":"{base}","chapter":{anew}}}"#));
        let now = g.base();
        let (refused, back) =
            g.calls(&format!(r#"{{"action":"restore_chapter","id":"lamps","version":1,"base":"{now}"}}"#));
        assert!(!refused && g.mine() == [true; 3], "{action}: {said}\n{back}");
    }
}
