//! What stands between Ai's writing of a guide and the guide: the person's rules, asked of every way to write; titles that are taken; a list of
//! chapters that is too long or names one twice. And what an undo of the cover puts back. Each was a small mistake that nothing noticed.

use std::cell::RefCell;

use neue_core::ai::lint::claim::Claim;
use neue_core::ai::report::book::book_review;
use neue_core::ai::report::book::book_writer::{Context, Written};
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::guide_pages;
use neue_core::ai::report::book::reader_guide_tool::{self, Proofs};
use neue_core::json::{self, Element};

/// One rule: nobody says "lantern first". What it was asked is kept.
struct Rule(RefCell<Vec<Claim>>);

impl Rule {
    fn new() -> Self {
        Rule(RefCell::default())
    }

    fn run(&self, book: &GuideBook, input: &str) -> Written {
        let Ok(Element::Object(input)) = json::parse(input) else { panic!("no object: {input}") };
        let rule = |claim: &Claim| {
            self.0.borrow_mut().push(claim.clone());
            let broken = claim.texts.iter().any(|text| text.contains("lantern first"));
            if broken { vec!["the rule says: never the lantern first.".to_string()] } else { Vec::new() }
        };
        let known = |name: &str| name.starts_with("Made-up").then(|| name.to_string());
        let ctx = Context {
            known: &known,
            deck: None,
            now: 7,
            deck_print: "p",
            notes_hash: "n",
            extra: None,
            stats: &|_| None,
            app_version: "2.0.0",
            review_deck: None,
            sided: None,
            ruled: Some(&rule),
        };
        reader_guide_tool::run(book, &input, &ctx, &Proofs::default()).expect("an answer")
    }

    fn asked(&self) -> Vec<String> {
        self.0.take().into_iter().flat_map(|claim| claim.texts).collect()
    }
}

fn long(first: &str) -> String {
    format!("{first}, and then lead with whatever they have not seen yet, for they will have to answer it.")
}

fn text(id: &str, words: &str) -> String {
    format!(r#"{{"type":"text","id":"{id}","text":"{words}"}}"#)
}

fn chapter(title: &str, blocks: &str) -> String {
    format!(
        r#"{{"id":"tide","title":"{title}","summary":"How it is held.","sections":[{{"id":"s","title":"How","blocks":[{blocks}]}}]}}"#
    )
}

/// Two written chapters, the first of a part, and one only planned.
fn book() -> GuideBook {
    let one = |id: &str, title: &str, part: &str, first: &str| {
        format!(
            r#"{{"id":"{id}","title":"{title}","part":"{part}","summary":"How it is held.","sections":[{{"id":"{id}-s","title":"How","blocks":[{}]}}]}}"#,
            text(&format!("{id}-b"), &long(first))
        )
    };
    let text = format!(
        r#"{{"title":"Lamps","subtitle":"Of the harbour","bigIdea":"Hold the light.","chapters":[{},{},{{"id":"late","title":"Later"}}]}}"#,
        one("tide", "The tide", "First", "Hold the bell"),
        one("ebb", "The ebb", "Second", "Throw the kiln")
    );
    guide_book::read(Some(&text)).expect("a guide")
}

fn base(book: &GuideBook) -> String {
    guide_pages::stamp(&book.chapters[0]).expect("a stamp")
}

/// The rest of a call, with these words in it.
type Way<'a> = Box<dyn Fn(&str) -> String + 'a>;

/// Every way to write, with what a rule forbids in its new words: refused by the rule's own words, and nothing written. The same way with other
/// words goes in.
#[test]
fn every_way_to_write_asks_the_persons_rules() {
    let (book, rule) = (book(), Rule::new());
    let base = base(&book);
    let whole = |words: &str| chapter("The tide", &text("tide-b", &long(words)));
    let ways: [(&str, Way<'_>); 6] = [
        ("write_chapter", Box::new(|w| format!(r#","base":"{base}","chapter":{}"#, whole(w)))),
        (
            "revise_prose",
            Box::new(|w| {
                let same = whole(w).replace(r#""id":"s""#, r#""id":"tide-s""#);
                format!(r#","base":"{base}","chapter":{same}"#)
            }),
        ),
        (
            "replace_block",
            Box::new(|w| format!(r#","id":"tide","block":"tide-b","with":{}"#, text("tide-b", &long(w)))),
        ),
        (
            "add_section",
            Box::new(|w| {
                format!(r#","id":"tide","base":"{base}","section":{{"title":"Why","blocks":[{}]}}"#, text("", &long(w)))
            }),
        ),
        ("set_outline", Box::new(|w| format!(r#","chapters":[{{"title":"The tide"}},{{"title":"Of {w}"}}]"#))),
        ("set_front", Box::new(|w| format!(r#","big_idea":"Light {w}.""#))),
    ];
    for (action, rest) in &ways {
        let call = |words: &str| format!(r#"{{"action":"{action}"{}}}"#, rest(words));
        rule.asked();
        let no = rule.run(&book, &call("the lantern first"));
        assert!(
            !no.ok && no.book == book && no.message.contains("never the lantern first."),
            "{action}: {}",
            no.message
        );
        let yes = rule.run(&book, &call("the heron"));
        assert!(yes.ok && yes.book != book, "{action}: {}", yes.message);
        // What stood is not asked of again: a rule made since would stand in the way of every other change.
        let asked = rule.asked();
        assert!(!asked.iter().any(|text| text.contains("Throw the kiln") || text == "How"), "{action}: {asked:?}");
    }
}

/// A rule is asked only of what everything else lets through: Ai is told of one thing at a time it can mend, and the rule is not counted as broken
/// by words that were never going in. A note beside a card is asked as said of that card.
#[test]
fn a_rule_is_asked_last_and_of_the_card_its_words_are_about() {
    let (book, rule) = (book(), Rule::new());
    let bad = format!(r#"{{"action":"write_chapter","chapter":{}}}"#, chapter("New", "").replace("tide", "new"));
    let no = rule.run(&book, &bad);
    assert!(!no.ok && rule.asked().is_empty(), "{}", no.message);
    let roles = r#"{"action":"set_front","roles":[{"name":"Starters","cards":[{"card":"Made-up Lantern","copies":3,"note":"Light the lantern first."}]}]}"#;
    let no = rule.run(&book, roles);
    assert!(!no.ok, "{}", no.message);
    let about: Vec<Vec<String>> = rule.0.take().into_iter().map(|claim| claim.cards).collect();
    assert!(about.contains(&vec!["Made-up Lantern".to_string()]), "{about:?}");
}

/// A chapter is found by its title and its id, so no other may take either; its own it keeps, in other capitals too.
#[test]
fn a_title_or_an_id_of_another_chapter_is_not_taken() {
    let (book, rule) = (book(), Rule::new());
    let base = base(&book);
    let titled = |action: &str, title: &str| {
        let blocks = text("tide-b", &long("Hold the bell"));
        let chapter = chapter(title, &blocks).replace(r#""id":"s""#, r#""id":"tide-s""#);
        rule.run(&book, &format!(r#"{{"action":"{action}","base":"{base}","chapter":{chapter}}}"#))
    };
    for action in ["write_chapter", "revise_prose"] {
        let no = titled(action, " the EBB ");
        assert!(!no.ok && no.message.contains("another chapter is titled \"The ebb\"."), "{action}: {}", no.message);
        let no = titled(action, "Late");
        assert!(!no.ok && no.message.contains("\"Late\" is the id of another chapter, \"Later\"."), "{}", no.message);
        let yes = titled(action, " THE tide ");
        let first = &yes.book.chapters[0];
        assert!(yes.ok && first.title == "THE tide" && (&*first.id, &*first.part) == ("tide", "First"), "{first:?}");
    }
}

#[test]
fn an_outline_is_neither_too_long_nor_names_a_chapter_twice() {
    let (book, rule) = (book(), Rule::new());
    let outline = |titles: &[String]| {
        let all: Vec<String> = titles.iter().map(|t| format!(r#"{{"title":"{t}"}}"#)).collect();
        rule.run(&book, &format!(r#"{{"action":"set_outline","chapters":[{}]}}"#, all.join(",")))
    };
    let many = |n: usize| (0..n).map(|n| format!("Chapter {n}")).collect::<Vec<_>>();
    assert!(outline(&many(500)).ok);
    let no = outline(&many(501));
    assert!(!no.ok && no.book == book && no.message.contains("at most 500"), "{}", no.message);
    // Found by its title, and by its id under another: both are the one chapter, which would stand there twice with the same blocks.
    for twice in [
        r#"[{"title":"The tide"},{"title":"The Tide "}]"#,
        r#"[{"title":"The tide"},{"id":"tide","title":"High water"}]"#,
    ] {
        let wrote = rule.run(&book, &format!(r#"{{"action":"set_outline","chapters":{twice}}}"#));
        assert!(!wrote.ok && wrote.book == book, "{twice}: {}", wrote.message);
        assert!(wrote.message.contains("two of these are the one chapter \"The tide\" [tide]"), "{}", wrote.message);
    }
}

/// The cover is put back whole: its title, its subtitle and its idea.
#[test]
fn an_undo_of_the_cover_puts_back_all_of_it() {
    let was = guide_book::write(&book()).expect("written");
    let now =
        GuideBook { title: "Other".into(), subtitle: "Of the sea".into(), big_idea: "Let it go.".into(), ..book() };
    let now = guide_book::write(&now).expect("written");
    let change = book_review::changes(Some(&was), Some(&now)).expect("changes").remove(0);
    let back = book_review::revert(Some(&was), Some(&now), &change.entry, change.added).expect("back");
    let back = guide_book::read(back.as_deref()).expect("a guide");
    assert_eq!((&*back.title, &*back.subtitle, &*back.big_idea), ("Lamps", "Of the harbour", "Hold the light."));
}

/// Whether somebody went on with a part of the guide since the review: with that part, and not with another.
#[test]
fn what_was_gone_on_with_since_is_told_by_its_own_part() {
    let was = book();
    let mut after = was.clone();
    (after.title, after.chapters[0].title) = ("Other".into(), "High water".into());
    let mut chapter = after.clone();
    chapter.chapters[0].summary = "Held by hand.".into();
    let cover = GuideBook { subtitle: "By hand".into(), ..after.clone() };
    let text = |book: &GuideBook| guide_book::write(book).expect("written");
    let (was, after) = (text(&was), text(&after));
    let changes = book_review::changes(Some(&was), Some(&after)).expect("changes");
    assert_eq!(changes.len(), 2);
    for (now, its) in [(text(&cover), None), (text(&chapter), Some("tide"))] {
        for change in &changes {
            let texts = [Some(&*was), Some(&*after), Some(&*now)];
            let gone_on = book_review::gone_on(texts, (&change.entry, change.added)).expect("told");
            assert_eq!(gone_on, change.chapter.as_deref() == its, "{change:?}");
        }
        let none = book_review::gone_on([Some(&*was), Some(&*after), Some(&*now)], ("No such entry", true));
        assert!(!none.expect("told"));
    }
}
