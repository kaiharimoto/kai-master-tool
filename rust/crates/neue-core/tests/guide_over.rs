//! A guide written over one that a newer app wrote in: what this app does not know of it is still there (`guide_over`).

use neue_core::ai::report::book::book_review;
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::guide_over::write_over;
use neue_core::json::{self, Element};

const NEWER: &str = r#"{
    "title": "Lanterns", "newRoot": {"a": [1, 2]}, "emptyRoot": "",
    "chapters": [
        {"id": "one", "title": "One", "summary": "", "newOfChapter": "kept", "sections": [
            {"id": "s", "title": "S", "newOfSection": 7, "blocks": [
                {"type": "text", "id": "b1", "text": "First.", "newOfBlock": "mine"},
                {"type": "text", "id": "b2", "text": "Second.", "newOfBlock": "its"}]}]},
        {"title": "No id", "newOfChapter": "by its title", "sections": [{"title": "T", "blocks": [{"type": "text", "text": "Third."}]}]}]
}"#;

fn read(text: &str) -> GuideBook {
    guide_book::read(Some(text)).expect("a guide").with_ids()
}

/// What stands at `path` in a guide's file, a place in a list by its number; nothing where there is none.
fn at(text: &str, path: &str) -> String {
    let mut here = json::parse(text).expect("json");
    for step in path.split('/') {
        let next = match &here {
            Element::Array(all) => step.parse::<usize>().ok().and_then(|i| all.get(i)).cloned(),
            Element::Object(own) => own.get(step).cloned(),
            _ => None,
        };
        let Some(next) = next else { return String::new() };
        here = next;
    }
    here.content().map_or_else(|| json::to_text(&here), ToString::to_string)
}

#[test]
fn what_a_newer_app_wrote_is_there_after_ai_has_written() {
    let mut book = read(NEWER);
    book.title = "A better name".into();
    // A chapter put in above, the others the other way round, and the words of one block written anew.
    book.chapters.reverse();
    book.chapters.insert(0, read(r#"{"title":"","chapters":[{"id":"new","title":"New"}]}"#).chapters.remove(0));
    let words = r#"{"title":"","chapters":[{"title":"x","sections":[{"title":"x","blocks":[{"type":"text","id":"b2","text":"Other."}]}]}]}"#;
    let blocks = &mut book.chapters[2].sections[0].blocks.0;
    blocks[1] = read(words).chapters[0].sections[0].blocks.0[0].clone();
    blocks.reverse();
    let after = write_over(Some(NEWER), &book).expect("written");
    assert_eq!(read(&after), book, "as it was to be written");
    let now = |path: &str| at(&after, path);
    assert_eq!(
        (now("title"), now("newRoot/a/1"), now("emptyRoot")),
        ("A better name".into(), "2".into(), String::new())
    );
    assert_eq!([0, 1, 2].map(|i| now(&format!("chapters/{i}/newOfChapter"))), ["", "by its title", "kept"]);
    assert_eq!(now("chapters/2/sections/0/newOfSection"), "7");
    // The block whose words were written anew is a new one; the other kept what was its own, wherever it stands now.
    let blocks =
        [0, 1].map(|i| ["text", "newOfBlock"].map(|key| now(&format!("chapters/2/sections/0/blocks/{i}/{key}"))));
    assert_eq!(blocks, [["Other.", ""], ["First.", "mine"]]);
}

#[test]
fn a_guide_this_app_knows_all_of_is_written_as_ever() {
    let book = read(r#"{"title":"T","subtitle":"","chapters":[{"id":"a","title":"A","summary":"","sections":[]}]}"#);
    let plain = guide_book::write(&book).expect("written");
    let bare = r#"{"title":"T","subtitle":"","home":{},"roles":[]}"#;
    for was in [None, Some(""), Some("{broken"), Some("[]"), Some(plain.as_str()), Some(bare)] {
        assert_eq!(write_over(was, &book).expect("written"), plain, "{was:?}");
    }
}

/// One entry of a review put back leaves the rest of the file as it stands, known or not.
#[test]
fn an_undo_keeps_it_too() {
    let mut book = read(NEWER);
    book.chapters[0].title = "Another name".into();
    let now = write_over(Some(NEWER), &book).expect("written");
    let change = book_review::changes(Some(NEWER), Some(&now)).expect("changes").remove(0);
    let back =
        book_review::revert(Some(NEWER), Some(&now), &change.entry, change.added).expect("back").expect("a file");
    assert_eq!(
        ["chapters/0/title", "newRoot/a/1", "chapters/0/newOfChapter"].map(|p| at(&back, p)),
        ["One", "2", "kept"]
    );
}

/// What is put back comes with what a newer app wrote in it, which the version Ai left has no more.
#[test]
fn what_an_undo_puts_back_is_whole() {
    let back = |change: &dyn Fn(&mut GuideBook)| {
        let mut book = read(NEWER);
        change(&mut book);
        let now = write_over(Some(NEWER), &book).expect("written");
        let changes = book_review::changes(Some(NEWER), Some(&now)).expect("changes");
        let of = changes.iter().find(|c| c.chapter.as_deref() == Some("one")).expect("the chapter's");
        book_review::revert(Some(NEWER), Some(&now), &of.entry, of.added).expect("back").expect("a file")
    };
    let out = back(&|book| drop(book.chapters.remove(0)));
    assert_eq!(["title", "newOfChapter"].map(|p| at(&out, &format!("chapters/0/{p}"))), ["One", "kept"]);
    let words = r#"{"title":"","chapters":[{"title":"x","sections":[{"title":"x","blocks":[{"type":"text","id":"b2","text":"Other."}]}]}]}"#;
    let anew = back(&|book| {
        book.chapters[0].sections[0].blocks.0[1] = read(words).chapters[0].sections[0].blocks.0[0].clone();
    });
    let block = |p: &str| at(&anew, &format!("chapters/0/sections/0/blocks/1/{p}"));
    assert_eq!(["text", "newOfBlock"].map(block), ["Second.", "its"]);
}

/// So does a chapter of a book from before ids, which is known by its title.
#[test]
fn what_an_undo_puts_back_in_an_old_book_is_whole() {
    let old = NEWER.replace(r#""id": "one", "#, "").replace(r#""id": "s", "#, "");
    let mut book = guide_book::read(Some(&old)).expect("a guide");
    book.chapters.remove(1);
    let now = write_over(Some(&old), &book).expect("written");
    let of = book_review::changes(Some(&old), Some(&now)).expect("changes").remove(0);
    let back = book_review::revert(Some(&old), Some(&now), &of.entry, of.added).expect("back").expect("a file");
    assert_eq!(
        ["0/newOfChapter", "0/sections/0/newOfSection", "1/title", "1/newOfChapter"]
            .map(|p| at(&back, &format!("chapters/{p}"))),
        ["kept", "7", "No id", "by its title"]
    );
}
